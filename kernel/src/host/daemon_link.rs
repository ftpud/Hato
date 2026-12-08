//! Desktop side of the remote runtime: install/start `hato daemon` on a machine and talk to it.
//!
//! The kernel only moves bytes and starts the daemon; which terminals or processes persist, and
//! which plugins run remotely, is decided by modules (`persist` keys, `daemon.request`).
use super::ssh::SshMaster;
use crate::quoting::{ps_quote, sh_quote, windows_native_path, RemoteShell};
use crate::util::{sha256_hex, HResult, HostError};
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::Write;
use std::path::PathBuf;
use crate::host::stdio::{ProcHandle, Spawned};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub struct DaemonInfo {
    /// Absolute path of the daemon binary on that machine.
    pub bin: String,
    /// Daemon home on that machine (`--dir`).
    pub dir: String,
    pub machine_id: String,
    pub status: Value,
}

#[derive(Default)]
pub struct DaemonTable {
    by_machine: Mutex<HashMap<String, DaemonInfo>>,
    /// Open `daemon ctl --stream` channels by machine id.
    links: Mutex<HashMap<String, Arc<CtlLink>>>,
    /// `machine\0binary` pairs whose daemon binary predates `ctl-stream`.
    no_stream: Mutex<std::collections::HashSet<String>>,
    /// SSH/WSL machines: the connection (its `connected_at`) under which the daemon was last
    /// installed and started. While that connection lives, `ensure_ssh` only checks the daemon
    /// still answers instead of repeating install and start-up (two commands, SFTP round trips
    /// and hashing the binary: about a second per call).
    ensured: Mutex<HashMap<String, Instant>>,
    /// Serializes `ensure_ssh` per machine, so concurrent callers share one install/start.
    ensuring: Mutex<HashMap<String, Arc<Mutex<()>>>>,
}

impl DaemonTable {
    pub fn get(&self, machine_id: &str) -> Option<DaemonInfo> { self.by_machine.lock().get(machine_id).cloned() }
    fn put(&self, i: DaemonInfo) {
        let mut by_machine = self.by_machine.lock();
        // A changed binary or home needs a fresh channel; an unchanged one keeps the open link.
        if by_machine.get(&i.machine_id).is_none_or(|old| old.bin != i.bin || old.dir != i.dir) {
            self.links.lock().remove(&i.machine_id);
        }
        by_machine.insert(i.machine_id.clone(), i);
    }
    pub fn forget(&self, machine_id: &str) {
        self.links.lock().remove(machine_id);
        self.by_machine.lock().remove(machine_id);
        self.ensured.lock().remove(machine_id);
    }
}

/// A long-lived `hato daemon ctl --stream` channel. Starting a channel per request costs a process
/// launch locally (a `wsl.exe` on Windows, often hundreds of ms) plus one on the machine.
struct CtlLink {
    child: Mutex<ProcHandle>,
    stdin: Mutex<Box<dyn Write + Send>>,
    pending: Arc<Mutex<HashMap<u64, crossbeam_channel::Sender<Value>>>>,
    next_id: AtomicU64,
    dead: Arc<AtomicBool>,
}

impl CtlLink {
    /// Start the channel and wait for its `ready` line. A daemon binary without `ctl-stream` exits
    /// with a usage error instead, which fails here (`EUNSUPPORTED`).
    fn start(mut p: Spawned) -> HResult<CtlLink> {
        let (stdin, stdout) = (p.stdin.take().unwrap(), p.stdout.take().unwrap());
        if let Some(mut e) = p.stderr.take() {
            std::thread::spawn(move || { let _ = std::io::copy(&mut e, &mut std::io::sink()); });
        }
        let child = p.handle;
        let pending: Arc<Mutex<HashMap<u64, crossbeam_channel::Sender<Value>>>> = Default::default();
        let dead = Arc::new(AtomicBool::new(false));
        let (p, d) = (pending.clone(), dead.clone());
        let (ready_tx, ready_rx) = crossbeam_channel::bounded::<()>(1);
        let reader = std::thread::Builder::new().name("daemon-ctl".into()).spawn(move || {
            use std::io::BufRead;
            for line in std::io::BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                let Ok(v) = serde_json::from_str::<Value>(line.trim()) else { continue };
                if v["ready"] == true {
                    let _ = ready_tx.try_send(());
                } else if let Some(tx) = v["id"].as_u64().and_then(|id| p.lock().remove(&id)) {
                    let _ = tx.send(v);
                }
            }
            d.store(true, Ordering::SeqCst);
            p.lock().clear(); // waiting callers see the channel close
        });
        let link = CtlLink { child: Mutex::new(child), stdin: Mutex::new(stdin), pending, next_id: AtomicU64::new(1), dead };
        reader.map_err(HostError::io)?;
        // Generous: on Windows a WSL channel includes starting `wsl.exe`.
        match ready_rx.recv_timeout(Duration::from_secs(30)) {
            Ok(()) => Ok(link),
            Err(_) => Err(HostError::new("EUNSUPPORTED", "the daemon binary has no ctl-stream (rebuild it)")), // `link` drops: killed
        }
    }

    fn is_alive(&self) -> bool { !self.dead.load(Ordering::SeqCst) && matches!(self.child.lock().try_wait(), Ok(None)) }

    /// `Ok(None)`: the request was never sent, so it is safe to retry another way.
    fn call(&self, req: &Value, timeout: Duration) -> HResult<Option<Value>> {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = crossbeam_channel::bounded(1);
        self.pending.lock().insert(id, tx);
        let line = format!("{}\n", json!({"id": id, "req": req}));
        let sent = {
            let mut w = self.stdin.lock();
            w.write_all(line.as_bytes()).and_then(|_| w.flush())
        };
        if sent.is_err() {
            self.pending.lock().remove(&id);
            self.dead.store(true, Ordering::SeqCst);
            return Ok(None);
        }
        match rx.recv_timeout(timeout) {
            Ok(v) => Ok(Some(v)),
            Err(crossbeam_channel::RecvTimeoutError::Timeout) => {
                self.pending.lock().remove(&id);
                Err(HostError::new("ETIMEDOUT", "daemon request timed out"))
            }
            Err(crossbeam_channel::RecvTimeoutError::Disconnected) => Err(HostError::new("EDAEMON", "the daemon control channel closed during the request")),
        }
    }
}

impl Drop for CtlLink {
    fn drop(&mut self) {
        self.child.lock().kill();
    }
}

/// `uname -sm` → (std::env::consts::OS, ARCH) naming. MSYS/Git Bash on Windows reports
/// `MINGW64_NT-10.0-19045 x86_64` (or `MSYS_NT-…`, `CYGWIN_NT-…`).
pub fn platform(uname: &str) -> Option<(&'static str, &'static str)> {
    let mut it = uname.split_whitespace();
    let os = match it.next()? {
        "Darwin" => "macos", "Linux" => "linux", "FreeBSD" => "freebsd",
        s if ["MINGW", "MSYS_NT", "CYGWIN_NT"].iter().any(|p| s.starts_with(p)) => "windows",
        _ => return None,
    };
    let arch = match it.next()? { "arm64" | "aarch64" => "aarch64", "x86_64" | "amd64" => "x86_64", _ => return None };
    Some((os, arch))
}

/// Windows OpenSSH reports homes as `/C:/Users/me` (SFTP) or `C:/Users/me`.
pub fn is_windows_home(home: &str) -> bool {
    let h = home.strip_prefix('/').unwrap_or(home).as_bytes();
    h.len() >= 3 && h[0].is_ascii_alphabetic() && h[1] == b':' && (h[2] == b'/' || h[2] == b'\\')
}

/// `%PROCESSOR_ARCHITECTURE%` → ARCH naming (unknown values are reported as-is by callers' errors).
pub fn windows_arch(value: &str) -> &'static str {
    match value.to_ascii_uppercase().as_str() { "ARM64" => "aarch64", "X86" => "x86", _ => "x86_64" }
}

/// Local daemon binary for a target platform: this executable when the platforms match, else a
/// cross-built binary (see tools/build-hatod.sh).
pub fn binary_for(data_dir: &std::path::Path, repo_root: &std::path::Path, os: &str, arch: &str) -> HResult<PathBuf> {
    if os == std::env::consts::OS && arch == std::env::consts::ARCH {
        return std::env::current_exe().map_err(HostError::io);
    }
    let name = if os == "windows" { "hato.exe" } else { "hato" };
    let mut candidates = vec![data_dir.join("daemon").join(format!("{os}-{arch}")).join(name)];
    if os == "linux" {
        for libc in ["musl", "gnu"] {
            candidates.push(repo_root.join("target").join(format!("{arch}-unknown-linux-{libc}")).join("release").join("hato"));
        }
    }
    let triple = if os == "windows" { format!("{arch}-pc-windows-gnu") } else { format!("{arch}-unknown-linux-musl") };
    if os == "windows" {
        candidates.push(repo_root.join("target").join(&triple).join("release").join(name));
    }
    candidates.iter().find(|p| p.is_file()).cloned().ok_or_else(|| HostError::new("ENOTSUP", format!(
        "no hato daemon build for {os}-{arch}; build one with `tools/build-hatod.sh {triple}` or place it at {}",
        candidates[0].display())))
}

/// Installation and start-up run on SSH sessions: they cannot depend on the daemon they set up.
fn run_ssh(master: &SshMaster, remote: &str, stdin: Option<&[u8]>, timeout: Duration) -> HResult<(i32, String, String)> {
    master.exec_direct(remote)?.collect(stdin, timeout)
}

/// Upload the matching daemon binary if the machine lacks it. Returns (binary, daemon home).
fn install(master: &Arc<SshMaster>, data_dir: &std::path::Path, repo_root: &std::path::Path, daemon_home: Option<&str>) -> HResult<(String, String)> {
    let (os, arch) = master.platform()?;
    let windows = os == "windows";
    if windows && arch != "x86_64" {
        return Err(HostError::new("ENOTSUP", format!("Windows hosts on {arch} are not supported (x64 only); open the project in WSL or from a Linux or macOS host")));
    }
    let local = binary_for(data_dir, repo_root, os, arch)?;
    let (size, digest) = binary_digest(&local)?;
    let tag = format!("{}-{}", crate::daemon::VERSION, &digest[..12]);
    let sftp = master.sftp()?;
    let dir = remote_daemon_dir(master, &sftp, daemon_home)?;
    let bin = format!("{dir}/bin/hato-{tag}{}", if windows { ".exe" } else { "" });
    let present = sftp.stat(&bin).map(|a| a.size == Some(size)).unwrap_or(false);
    if !present && windows {
        // PowerShell copies stdin to a temporary file, then moves it into place. The folder is under
        // %LOCALAPPDATA%, which only this user (and administrators) can write.
        let bytes = std::fs::read(&local).map_err(HostError::io)?;
        let tmp = format!("{bin}.part-{}", crate::util::random_hex(4));
        let (code, _, err) = run_ssh(master, &crate::quoting::windows_script(&windows_upload_script(&dir, &tmp, &bin)), Some(&bytes), Duration::from_secs(1800))?;
        if code != 0 {
            return Err(HostError::new("EREMOTE", format!("uploading the daemon failed: {}", err.trim())));
        }
    } else if !present {
        let bytes = std::fs::read(&local).map_err(HostError::io)?;
        // One streamed channel (much faster than SFTP round trips for a large binary).
        let tmp = format!("{bin}.part-{}", crate::util::random_hex(4));
        let script = format!("umask 077 && mkdir -p {dir} && cat > {tmp} && chmod 700 {tmp} && mv -f {tmp} {bin}",
            dir = sh_quote(&format!("{dir}/bin")), tmp = sh_quote(&tmp), bin = sh_quote(&bin));
        let (code, _, err) = run_ssh(master, &script, Some(&bytes), Duration::from_secs(1800))?;
        if code != 0 {
            return Err(HostError::new("EREMOTE", format!("uploading the daemon failed: {}", err.trim())));
        }
    }
    Ok((bin, dir))
}

/// The daemon home on an SSH machine. `HATO_REMOTE_DAEMON_DIR` (absolute, or relative to the
/// remote home) relocates the default `~/.hato`.
fn remote_daemon_dir(master: &SshMaster, sftp: &super::sftp::Sftp, daemon_home: Option<&str>) -> HResult<String> {
    if let Some(dir) = daemon_home {
        return crate::grants::normalize_posix(dir).filter(|path| path != "/" && !path.chars().any(char::is_control))
            .ok_or_else(|| HostError::invalid("Invalid remote daemon home"));
    }
    if is_windows_host(master) {
        return windows_daemon_dir(master);
    }
    let home = sftp.realpath(".")?;
    Ok(match std::env::var("HATO_REMOTE_DAEMON_DIR") {
        Ok(d) if d.starts_with('/') => d,
        Ok(d) if !d.is_empty() => format!("{home}/{d}"),
        _ => format!("{home}/.hato"),
    })
}

/// Whether a daemon was installed on this SSH/WSL machine before (any version): its home holds
/// daemon binaries. Also the home's path, for telling the user where it goes.
pub fn ssh_daemon_installed(master: &SshMaster) -> HResult<(bool, String)> {
    let sftp = master.sftp()?;
    let dir = remote_daemon_dir(master, &sftp, None)?;
    Ok((sftp.stat(&format!("{dir}/bin")).is_ok(), dir))
}

fn is_windows_host(master: &SshMaster) -> bool {
    !master.is_wsl() && master.platform().is_ok_and(|(os, _)| os == "windows")
}

/// `/C:/x` (SFTP) or `C:/x` as Windows programs take it: `C:\x`.
fn windows_path(path: &str) -> String { windows_native_path(path).replace('/', "\\") }

/// Create `<dir>/bin`, copy stdin to `tmp`, then move it to `bin` (all PowerShell-quoted).
fn windows_upload_script(dir: &str, tmp: &str, bin: &str) -> String {
    format!("$d={};New-Item -ItemType Directory -Force -Path $d|Out-Null;$t={};$i=[Console]::OpenStandardInput();$o=[IO.File]::Create($t);try{{$i.CopyTo($o)}}finally{{$o.Close()}};Move-Item -Force -LiteralPath $t -Destination {}",
        ps_quote(&windows_path(&format!("{dir}/bin"))), ps_quote(&windows_path(tmp)), ps_quote(&windows_path(bin)))
}

/// `%LOCALAPPDATA%/Hato/daemon` on a Windows OpenSSH host, with forward slashes.
fn windows_daemon_dir(master: &SshMaster) -> HResult<String> {
    let (code, out, err) = run_ssh(master, &crate::quoting::windows_script("[Console]::Out.Write($env:LOCALAPPDATA)"), None, Duration::from_secs(30))?;
    windows_daemon_dir_from(&out).filter(|_| code == 0)
        .ok_or_else(|| HostError::new("EREMOTE", format!("could not find %LOCALAPPDATA% on the Windows host: {}", err.trim())))
}

fn windows_daemon_dir_from(local_app_data: &str) -> Option<String> {
    let local = local_app_data.trim().replace('\\', "/");
    (is_windows_home(&local) && !local.chars().any(char::is_control)).then(|| format!("{}/Hato/daemon", local.trim_end_matches('/')))
}

/// `<bin> <args…>` as a command line for the machine's shell: POSIX, or PowerShell on a Windows
/// OpenSSH host (run in the daemon home).
fn daemon_command(master: &SshMaster, bin: &str, dir: &str, args: &[&str]) -> String {
    daemon_command_on(if is_windows_host(master) { RemoteShell::Windows } else { RemoteShell::Posix }, bin, dir, args)
}

fn daemon_command_on(shell: RemoteShell, bin: &str, dir: &str, args: &[&str]) -> String {
    match shell {
        RemoteShell::Windows => {
            let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
            // Fails only for NUL bytes or bad environment names; neither occurs in daemon paths.
            crate::quoting::remote_command_on(shell, dir, &windows_path(bin), &args, &[], &[], false).unwrap_or_default()
        }
        RemoteShell::Posix => std::iter::once(bin).chain(args.iter().copied()).map(sh_quote).collect::<Vec<_>>().join(" "),
    }
}

/// Whether two paths of one daemon binary name the same file (Windows reports `C:\x`, SFTP `/C:/x`).
fn same_binary(a: &str, b: &str) -> bool {
    let norm = |p: &str| windows_native_path(&p.replace('\\', "/")).to_ascii_lowercase();
    a == b || (is_windows_home(a) && is_windows_home(b) && norm(a) == norm(b))
}

/// Size and SHA-256 of a local daemon binary, remembered while its size and mtime are unchanged
/// (reading and hashing the ~13 MB file on every ensure cost tens of milliseconds, more with an
/// antivirus scanning each read).
fn binary_digest(path: &std::path::Path) -> HResult<(u64, String)> {
    static CACHE: std::sync::OnceLock<Mutex<HashMap<PathBuf, (u64, std::time::SystemTime, String)>>> = std::sync::OnceLock::new();
    let meta = std::fs::metadata(path).map_err(HostError::io)?;
    let (size, modified) = (meta.len(), meta.modified().map_err(HostError::io)?);
    let cache = CACHE.get_or_init(Default::default);
    if let Some((s, m, d)) = cache.lock().get(path) {
        if *s == size && *m == modified {
            return Ok((size, d.clone()));
        }
    }
    let bytes = std::fs::read(path).map_err(HostError::io)?;
    let digest = sha256_hex(&bytes);
    cache.lock().insert(path.to_path_buf(), (bytes.len() as u64, modified, digest.clone()));
    Ok((bytes.len() as u64, digest))
}

/// The daemon ensured earlier on this same connection, if it still answers over the control
/// channel. `None` means install/start again: a new connection, a lost command route, or no reply.
fn ensured_ssh(table: &DaemonTable, master: &Arc<SshMaster>) -> Option<DaemonInfo> {
    let machine = master.profile.machine_id();
    let connection = (*master.connected_at.lock())?;
    if table.ensured.lock().get(&machine) != Some(&connection) || master.daemon_route_lost() {
        return None;
    }
    let info = table.get(&machine)?;
    // Each control request connects to the daemon socket, so an answer proves the daemon runs.
    let alive = ctl_link(table, &info, Some(master))
        .and_then(|l| l.call(&json!({"op": "hello", "args": {}}), Duration::from_secs(10)))
        .is_ok_and(|v| v.is_some_and(|v| v["ok"] == true));
    if !alive {
        table.links.lock().remove(&machine);
        table.ensured.lock().remove(&machine);
        return None;
    }
    Some(info)
}

/// Install (if needed) and start the daemon on an SSH machine. Repeated calls on the same
/// connection only check that the daemon still answers.
pub fn ensure_ssh(table: &DaemonTable, master: &Arc<SshMaster>, data_dir: &std::path::Path, repo_root: &std::path::Path) -> HResult<DaemonInfo> {
    master.ensure_alive()?;
    let machine = master.profile.machine_id();
    let lock = table.ensuring.lock().entry(machine.clone()).or_default().clone();
    let _ensuring = lock.lock();
    if let Some(info) = ensured_ssh(table, master) {
        return Ok(info);
    }
    let connection = *master.connected_at.lock();
    let info = start_ssh(table, master, data_dir, repo_root)?;
    if let Some(connection) = connection {
        table.ensured.lock().insert(machine, connection);
    }
    Ok(info)
}

fn start_ssh(table: &DaemonTable, master: &Arc<SshMaster>, data_dir: &std::path::Path, repo_root: &std::path::Path) -> HResult<DaemonInfo> {
    let (bin, dir) = install(master, data_dir, repo_root, None)?;
    let (code, out, err) = run_ssh(master, &daemon_command(master, &bin, &dir, &["daemon", "ensure", "--dir", &dir]), None, Duration::from_secs(60))?;
    if code != 0 {
        return Err(HostError::new("EREMOTE", format!("starting the daemon failed: {}", err.trim())));
    }
    let status: Value = serde_json::from_str(out.trim()).map_err(|e| HostError::new("EREMOTE", format!("bad daemon status: {e}: {}", out.trim())))?;
    Ok(remember_ssh(table, master, bin, dir, status))
}

fn remember_ssh(table: &DaemonTable, master: &SshMaster, bin: String, dir: String, status: Value) -> DaemonInfo {
    // A daemon offering `exec` takes over commands and terminals (forwarded channels to its
    // socket instead of SSH sessions). Older or stale daemons keep the session path.
    let routes = status["features"].as_array().is_some_and(|f| f.iter().any(|x| x == "exec") && f.iter().any(|x| x == "pty.exec"));
    master.set_daemon_route(status["socket"].as_str().filter(|s| routes && s.starts_with('/')).map(str::to_owned));
    master.set_mux_binary(&bin);
    let info = DaemonInfo { bin, dir, machine_id: master.profile.machine_id(), status };
    table.put(info.clone());
    info
}

pub struct CloudUpgrade<'a> {
    pub relay: &'a str,
    pub host_id: &'a str,
    pub fingerprint: &'a str,
    pub home: &'a str,
}

pub fn force_upgrade_ssh(
    table: &DaemonTable, master: &Arc<SshMaster>, data_dir: &std::path::Path, repo_root: &std::path::Path,
    cloud: Option<CloudUpgrade<'_>>,
) -> HResult<DaemonInfo> {
    master.ensure_alive()?;
    let (bin, dir) = install(master, data_dir, repo_root, cloud.as_ref().map(|c| c.home))?;
    let bin = master.sftp()?.realpath(&bin)?;
    let executable = sh_quote(&bin);
    let (code, out, _) = run_ssh(master, &daemon_command(master, &bin, &dir, &["daemon", "features"]), None, Duration::from_secs(30))?;
    let features: Value = serde_json::from_str(out.trim()).unwrap_or(Value::Null);
    if code != 0 || features["abi"] != crate::daemon::ABI || features["version"] != crate::daemon::VERSION
        || !crate::daemon::FEATURES.iter().all(|name| features["features"].as_array().is_some_and(|items| items.iter().any(|f| f == *name))) {
        return Err(HostError::new("ENOTSUP", "The selected daemon binary is outdated. Build or install the current daemon for that host."));
    }
    let directory = sh_quote(&dir);
    let command = match cloud {
        Some(c) => format!("{executable} cloud upgrade --dir {directory} --relay {} --host-id {} --fingerprint {}",
            sh_quote(c.relay), sh_quote(c.host_id), sh_quote(c.fingerprint)),
        None => daemon_command(master, &bin, &dir, &["daemon", "ensure", "--force", "--dir", &dir]),
    };
    let (code, out, err) = run_ssh(master, &command, None, Duration::from_secs(120))?;
    if code != 0 {
        return Err(HostError::new("EREMOTE", format!("Daemon upgrade failed: {}", err.trim())));
    }
    let status = out.lines().filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .find(|status| status["exe"].as_str().is_some_and(|exe| same_binary(exe, &bin)) && status["pid"].is_u64())
        .ok_or_else(|| HostError::new("EREMOTE", "Could not verify the new daemon after upgrade"))?;
    Ok(remember_ssh(table, master, bin, dir, status))
}

pub fn cloud_enrol(master: &SshMaster, info: &DaemonInfo, server: &str, name: &str, claim: &str) -> HResult<Value> {
    if claim.len() != 43 || !claim.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_') {
        return Err(HostError::invalid("Invalid Cloud enrolment claim"));
    }
    let command = format!("{} cloud enroll --dir {} --server {} --name {} --claim -",
        sh_quote(&info.bin), sh_quote(&info.dir), sh_quote(server), sh_quote(name));
    let (code, out, err) = run_ssh(master, &command, Some(claim.as_bytes()), Duration::from_secs(30))?;
    if code != 0 { return Err(HostError::new("ECLOUD", format!("Could not enrol host: {}", err.trim()))); }
    let id = out.lines().find_map(|line| line.strip_prefix("Enrolled host "))
        .ok_or_else(|| HostError::new("ECLOUD", "Host enrolment returned no host ID"))?;
    Ok(json!({ "hostId": id }))
}

pub fn cloud_supervise(master: &SshMaster, info: &DaemonInfo) -> HResult<()> {
    let require = if info.status["stale"] == true { " --require-systemd" } else { "" };
    let command = format!("{} cloud supervise --dir {}{require}", sh_quote(&info.bin), sh_quote(&info.dir));
    let (code, _, err) = run_ssh(master, &command, None, Duration::from_secs(60))?;
    if code != 0 { return Err(HostError::new("ECLOUD", format!("Could not supervise connector: {}", err.trim()))); }
    Ok(())
}

/// Reverse loopback forward: remote 127.0.0.1:<allocated> reaches local 127.0.0.1:<local_port>.
/// WSL shares no loopback with Windows, so its leg goes through a relay process in Linux.
pub fn forward_reverse(master: &Arc<SshMaster>, local_port: u16, data_dir: &std::path::Path, repo_root: &std::path::Path) -> HResult<u16> {
    if master.is_wsl() {
        let (bin, _) = install(master, data_dir, repo_root, None)?;
        return master.relay_from_wsl(local_port, &bin);
    }
    // SSH: the built-in client connects forwarded channels to this machine's loopback directly.
    master.forward_reverse(local_port)
}

/// The binary the local daemon runs from: this executable on Unix.
#[cfg(not(windows))]
fn local_daemon_binary(_home: &std::path::Path) -> HResult<PathBuf> { std::env::current_exe().map_err(HostError::io) }

/// Windows keeps a running executable locked: a daemon started from this binary would block
/// rebuilding or updating it for as long as it holds terminals. It runs from a copy named by
/// content (`<home>/bin/hato-<version>-<sha>.exe`) instead; copies no daemon uses are removed.
#[cfg(windows)]
fn local_daemon_binary(home: &std::path::Path) -> HResult<PathBuf> {
    let exe = std::env::current_exe().map_err(HostError::io)?;
    let (size, digest) = binary_digest(&exe)?;
    let dir = home.join("bin");
    std::fs::create_dir_all(&dir).map_err(HostError::io)?;
    let name = format!("hato-{}-{}.exe", crate::daemon::VERSION, &digest[..12]);
    let target = dir.join(&name);
    if std::fs::metadata(&target).map(|m| m.len()).ok() != Some(size) {
        let tmp = dir.join(format!("{name}.part-{}", crate::util::random_hex(4)));
        std::fs::copy(&exe, &tmp).and_then(|_| std::fs::rename(&tmp, &target)).inspect_err(|_| { let _ = std::fs::remove_file(&tmp); }).map_err(HostError::io)?;
    }
    for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
        let other = entry.file_name().to_string_lossy().into_owned();
        if other != name && other.starts_with("hato-") {
            let _ = std::fs::remove_file(entry.path()); // fails while a daemon still runs it
        }
    }
    Ok(target)
}

/// Start the daemon on this machine (terminals/processes then survive app restarts).
pub fn ensure_local(table: &DaemonTable) -> HResult<DaemonInfo> { start_local(table, false) }

/// Replace this machine's daemon with the current build, even while it holds terminals or
/// processes (they stop). `ensure` alone keeps a busy daemon running its old build.
pub fn force_upgrade_local(table: &DaemonTable) -> HResult<DaemonInfo> {
    table.links.lock().remove("local");
    start_local(table, true)
}

fn start_local(table: &DaemonTable, force: bool) -> HResult<DaemonInfo> {
    let home = crate::daemon::home_dir(None);
    let exe = local_daemon_binary(&home)?;
    let dir = home.to_string_lossy().into_owned();
    let mut cmd = crate::util::command(&exe);
    cmd.args(["daemon", "ensure", "--dir", &dir]);
    if force {
        cmd.arg("--force");
    }
    let out = cmd.stdin(Stdio::null()).output().map_err(HostError::io)?;
    if !out.status.success() {
        return Err(HostError::new("EDAEMON", String::from_utf8_lossy(&out.stderr).trim().to_string()));
    }
    let status: Value = serde_json::from_slice(&out.stdout).map_err(|e| HostError::new("EDAEMON", e.to_string()))?;
    let info = DaemonInfo { bin: exe.to_string_lossy().into_owned(), dir, machine_id: "local".into(), status };
    table.put(info.clone());
    Ok(info)
}

const REQUEST_TIMEOUT: Duration = Duration::from_secs(600);

fn ctl_link(table: &DaemonTable, info: &DaemonInfo, master: Option<&Arc<SshMaster>>) -> HResult<Arc<CtlLink>> {
    let mut links = table.links.lock();
    if let Some(l) = links.get(&info.machine_id).filter(|l| l.is_alive()) {
        return Ok(l.clone());
    }
    let binary = format!("{}\0{}", info.machine_id, info.bin);
    if table.no_stream.lock().contains(&binary) {
        return Err(HostError::new("EUNSUPPORTED", "the daemon binary has no ctl-stream"));
    }
    let proc = match master {
        Some(m) => m.exec(&daemon_command(m, &info.bin, &info.dir, &["daemon", "ctl-stream", "--dir", &info.dir]))?,
        None => {
            let mut c = crate::util::command(&info.bin);
            c.args(["daemon", "ctl-stream", "--dir", &info.dir]);
            Spawned::spawn(c, "daemon ctl")?
        }
    };
    let l = Arc::new(CtlLink::start(proc).inspect_err(|e| {
        if e.code == "EUNSUPPORTED" {
            table.no_stream.lock().insert(binary);
        }
    })?);
    links.insert(info.machine_id.clone(), l.clone());
    Ok(l)
}

/// One control request to the daemon. Returns the daemon's `value` or its error.
pub fn request(table: &DaemonTable, info: &DaemonInfo, master: Option<&Arc<SshMaster>>, req: &Value) -> HResult<Value> {
    match ctl_link(table, info, master).and_then(|l| l.call(req, REQUEST_TIMEOUT)) {
        Ok(Some(v)) => reply_value(&v),
        // Sent, but failed or timed out: it may have run, so it is not repeated.
        Err(e) if e.code == "ETIMEDOUT" || e.code == "EDAEMON" => Err(e),
        // No channel (older daemon binary, or it could not start), or it was gone before sending:
        // one standalone round trip.
        _ => {
            table.links.lock().remove(&info.machine_id);
            request_once(info, master, req)
        }
    }
}

pub(super) fn reply_value(v: &Value) -> HResult<Value> {
    if v["ok"] == true {
        Ok(v["value"].clone())
    } else {
        Err(HostError::new("EDAEMON", v["error"]["message"].as_str().unwrap_or("daemon request failed").to_string()))
    }
}

/// One control request over its own `hato daemon ctl` channel.
fn request_once(info: &DaemonInfo, master: Option<&Arc<SshMaster>>, req: &Value) -> HResult<Value> {
    let input = req.to_string().into_bytes();
    let (code, out, err) = match master {
        Some(m) => run_ssh(m, &daemon_command(m, &info.bin, &info.dir, &["daemon", "ctl", "--dir", &info.dir]), Some(&input), Duration::from_secs(600))?,
        None => {
            let mut child = crate::util::command(&info.bin).args(["daemon", "ctl", "--dir", &info.dir]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped())
                .spawn().map_err(HostError::io)?;
            if let Some(mut w) = child.stdin.take() {
                let _ = w.write_all(&input);
            }
            let o = child.wait_with_output().map_err(HostError::io)?;
            (o.status.code().unwrap_or(-1), String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned())
        }
    };
    if code != 0 {
        return Err(HostError::new("EDAEMON", format!("daemon ctl failed: {}", err.trim())));
    }
    let v: Value = serde_json::from_str(out.trim()).map_err(|e| HostError::new("EDAEMON", format!("bad reply: {e}")))?;
    if v["ok"] == true {
        Ok(v["value"].clone())
    } else {
        Err(HostError::new("EDAEMON", v["error"]["message"].as_str().unwrap_or("daemon request failed").to_string()))
    }
}

/// Daemon resource keys are namespaced by the owning module so plugins cannot reattach to each
/// other's terminals or processes.
pub fn scoped_key(owner: &str, key: &str) -> HResult<String> {
    if key.is_empty() || key.len() > 150 || !key.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_./:@".contains(&b)) {
        return Err(HostError::invalid("persist.key may contain letters, digits and -_./:@ (max 150)"));
    }
    Ok(format!("{owner}/{key}"))
}

/// Allowed `daemon.request` operations (module-facing; attach/bridge go through PTY/process).
pub fn allowed_op(op: &str) -> bool {
    matches!(op,
        "hello" | "status" | "resources.list" | "pty.read" | "pty.write" | "pty.kill" |
        "proc.kill" | "proc.closeStdin" | "plugins.list" | "plugins.push" |
        "plugins.enable" | "plugins.disable" | "modules.call" | "policy.get" | "policy.set" |
        "cloud.browser.pending" | "cloud.browser.approve" | "cloud.browser.list" |
        "cloud.browser.revoke" | "cloud.browser.audit" | "cloud.browser.setting"
    )
}

pub fn status_json(i: &DaemonInfo) -> Value { json!({"machineId": i.machine_id, "bin": i.bin, "dir": i.dir, "status": i.status}) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn platforms_and_keys() {
        assert_eq!(platform("Linux x86_64"), Some(("linux", "x86_64")));
        assert_eq!(platform("Darwin arm64\n"), Some(("macos", "aarch64")));
        assert_eq!(platform("Plan9 mips"), None);
        assert_eq!(platform("MINGW64_NT-10.0-19045 x86_64"), Some(("windows", "x86_64")));
        assert!(is_windows_home("/C:/Users/me") && is_windows_home("d:\\x") && !is_windows_home("/home/me") && !is_windows_home("/c"));
        assert_eq!(windows_arch("AMD64"), "x86_64");
        assert_eq!(windows_daemon_dir_from("C:\\Users\\me\\AppData\\Local\r\n").as_deref(), Some("C:/Users/me/AppData/Local/Hato/daemon"));
        assert_eq!(windows_daemon_dir_from(""), None);
        assert_eq!(windows_daemon_dir_from("/home/me"), None);
        assert!(same_binary("C:\\Users\\Me\\hato-1.exe", "/C:/Users/me/hato-1.exe") && !same_binary("C:/a.exe", "C:/b.exe"));
        assert_eq!(daemon_command_on(RemoteShell::Posix, "/h/.hato/bin/hato-1", "/h/.hato", &["daemon", "ensure", "--dir", "/h/my dir"]),
            "/h/.hato/bin/hato-1 daemon ensure --dir '/h/my dir'");
        let windows = daemon_command_on(RemoteShell::Windows, "C:/Users/me/AppData/Local/Hato/daemon/bin/hato-1.exe", "C:/Users/me/AppData/Local/Hato/daemon", &["daemon", "ctl", "--dir", "C:/Users/me/AppData/Local/Hato/daemon"]);
        assert!(windows.starts_with("powershell.exe -NoLogo -NoProfile -NonInteractive -EncodedCommand "), "{windows}");
        let script = windows_upload_script("C:/U/Hato/daemon", "C:/U/Hato/daemon/bin/hato-1.exe.part-ab", "C:/U/Hato/daemon/bin/hato-1.exe");
        assert!(script.contains("$d='C:\\U\\Hato\\daemon\\bin'") && script.contains("-Destination 'C:\\U\\Hato\\daemon\\bin\\hato-1.exe'"), "{script}");
        assert_eq!(windows_arch("arm64"), "aarch64");
        assert_eq!(scoped_key("terminals", "ws:1/main").unwrap(), "terminals/ws:1/main");
        assert!(scoped_key("terminals", "a b").is_err());
        assert!(allowed_op("plugins.push") && !allowed_op("shutdown") && !allowed_op("pty.attach"));
    }

    /// A stand-in daemon binary: `ctl-stream` answers "stream" (unless `old`), `ctl` answers "once".
    #[cfg(unix)]
    fn fake_daemon(dir: &std::path::Path, old: bool) -> String {
        use std::os::unix::fs::PermissionsExt;
        let stream = r#"echo '{"ready":true}'; while read l; do id=$(echo "$l" | sed 's/.*"id":\([0-9]*\).*/\1/'); echo "{\"id\":$id,\"ok\":true,\"value\":\"stream\"}"; done"#;
        let script = format!("#!/bin/sh\ncase \"$2\" in\n  ctl) cat >/dev/null; echo '{{\"ok\":true,\"value\":\"once\"}}' ;;\n  ctl-stream) {} ;;\n  *) echo usage >&2; exit 2 ;;\nesac\n",
            if old { "echo usage >&2; exit 2" } else { stream });
        let p = dir.join(if old { "old" } else { "new" });
        std::fs::write(&p, script).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        p.to_string_lossy().into_owned()
    }

    #[cfg(unix)]
    #[test]
    fn requests_share_one_ctl_channel_and_fall_back_for_old_binaries() {
        let dir = std::env::temp_dir().join(format!("hato-ctl-{}", crate::util::random_hex(4)));
        std::fs::create_dir_all(&dir).unwrap();
        let table = DaemonTable::default();
        let info = |bin: String, m: &str| DaemonInfo { bin, dir: "/nonexistent".into(), machine_id: m.into(), status: Value::Null };

        let new = info(fake_daemon(&dir, false), "local");
        assert_eq!(request(&table, &new, None, &json!({"op": "hello"})).unwrap(), "stream");
        let pid = table.links.lock()["local"].child.lock().id();
        assert_eq!(request(&table, &new, None, &json!({"op": "hello"})).unwrap(), "stream");
        assert_eq!(table.links.lock()["local"].child.lock().id(), pid, "the channel is reused");

        let old = info(fake_daemon(&dir, true), "other");
        assert_eq!(request(&table, &old, None, &json!({"op": "hello"})).unwrap(), "once");
        assert_eq!(request(&table, &old, None, &json!({"op": "hello"})).unwrap(), "once");
        assert_eq!(table.no_stream.lock().len(), 1, "an old binary is only probed once");

        table.forget("local");
        assert!(table.links.lock().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn binary_digest_follows_file_changes() {
        let dir = std::env::temp_dir().join(format!("hato-digest-{}", crate::util::random_hex(4)));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("hato");
        std::fs::write(&path, b"one").unwrap();
        let (size, first) = binary_digest(&path).unwrap();
        assert_eq!((size, first.as_str()), (3, sha256_hex(b"one").as_str()));
        assert_eq!(binary_digest(&path).unwrap().1, first);
        std::fs::write(&path, b"longer").unwrap();
        assert_eq!(binary_digest(&path).unwrap(), (6, sha256_hex(b"longer")));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
