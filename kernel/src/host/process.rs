//! Child processes with piped stdio. Local processes are spawned with argv (no shell). Remote
//! processes run over the SSH master of the grant's machine via the audited quoting adapter; a
//! dead SSH master is an error — there is never a local fallback.
use crate::grants::Target;
use crate::host::ssh::SshMaster;
use crate::host::stdio::{ProcHandle, Spawned};
use crate::host::streams::ByteStream;
use crate::quoting;
use crate::util::{HResult, HostError};
use parking_lot::{Condvar, Mutex};
use serde_json::{json, Value};
use std::io::{Read, Write};
#[cfg(not(unix))]
use std::process::Stdio;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct ExitInfo {
    pub code: Option<i32>,
    pub signal: Option<i32>,
}

impl ExitInfo {
    pub fn to_json(&self) -> Value { json!({"code": self.code, "signal": self.signal}) }
}

pub struct ProcessRes {
    pub pid: u32,
    pub machine_id: String,
    pub description: String,
    pub child: Mutex<Option<ProcHandle>>,
    pub stdin: Mutex<Option<Box<dyn Write + Send>>>,
    pub stdout: Arc<ByteStream>,
    pub stderr: Arc<ByteStream>,
    pub exit: Mutex<Option<ExitInfo>>,
    pub exit_cv: Condvar,
}

/// A process held by the daemon on the target machine.
#[derive(Clone, Debug)]
pub struct Persist { pub bin: String, pub dir: String, pub key: String }

pub struct SpawnSpec {
    pub target: Target,
    pub ssh: Option<Arc<SshMaster>>,
    pub cloud: Option<Arc<crate::host::cloud::Connection>>,
    pub executable: String,
    pub args: Vec<String>,
    pub cwd: String,
    pub env: Vec<(String, String)>,
    /// Variables removed from the inherited environment (e.g. to keep an API key away from an agent).
    pub env_remove: Vec<String>,
    pub login_shell: bool,
    /// Windows, local `cmd.exe` only: append the arguments unquoted (`/d /s /c "<command>"`), as
    /// cmd's own parser expects; MSVC-style quoting would hand it `\"` sequences it does not know.
    pub verbatim_args: bool,
    /// Run under the daemon on the target machine: (daemon binary, scoped key). The process then
    /// survives this connection; spawning the same key again reattaches.
    pub persist: Option<Persist>,
    /// Local only: memory limit for the process (Unix: per process, inherited by children;
    /// Windows: the whole process tree, through a job object).
    pub memory_limit_mb: Option<u64>,
}

/// Put `pid` (and everything it starts afterwards) in a job whose processes together may use at
/// most `mb` MiB. The job handle is closed again: the limit stays while the job has processes.
#[cfg(windows)]
fn limit_tree_memory(pid: u32, mb: u64) -> std::io::Result<()> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::JobObjects::*;
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_SET_QUOTA, PROCESS_TERMINATE};
    unsafe {
        let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if job.is_null() {
            return Err(std::io::Error::last_os_error());
        }
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_JOB_MEMORY;
        limits.JobMemoryLimit = (mb as usize).saturating_mul(1 << 20);
        let set = SetInformationJobObject(job, JobObjectExtendedLimitInformation, &limits as *const _ as *const _,
            std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32);
        let process = OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE, 0, pid);
        let result = if set == 0 || process.is_null() {
            Err(std::io::Error::last_os_error())
        } else if AssignProcessToJobObject(job, process) == 0 {
            Err(std::io::Error::last_os_error())
        } else {
            Ok(())
        };
        if !process.is_null() { CloseHandle(process); }
        CloseHandle(job);
        result
    }
}

/// Linux: a whole-tree memory limit through a transient systemd user scope (cgroup v2), when the
/// user's systemd manager can create one; otherwise `RLIMIT_AS` per process (see `spawn`).
#[cfg(target_os = "linux")]
pub mod cgroup {
    use std::sync::OnceLock;
    use std::time::Duration;

    /// `systemd-run --user --scope` works here (checked once with a 64 MiB scope around `true`).
    pub fn available() -> bool {
        static AVAILABLE: OnceLock<bool> = OnceLock::new();
        *AVAILABLE.get_or_init(|| {
            if std::env::var_os("HATO_NO_CGROUP_LIMITS").is_some() {
                return false;
            }
            let controllers = std::fs::read_to_string("/sys/fs/cgroup/cgroup.controllers").unwrap_or_default();
            if !controllers.split_whitespace().any(|c| c == "memory") {
                return false;
            }
            let Ok(mut child) = std::process::Command::new("systemd-run").args(prefix_args(64)).arg("true")
                .stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn() else { return false };
            let deadline = std::time::Instant::now() + Duration::from_secs(10);
            loop {
                match child.try_wait() {
                    Ok(Some(status)) => return status.success(),
                    Ok(None) if std::time::Instant::now() < deadline => std::thread::sleep(Duration::from_millis(20)),
                    _ => { let _ = child.kill(); return false; }
                }
            }
        })
    }

    /// Whether `program` (a path, or a name on PATH) is an existing file: a wrapped program that is
    /// missing must still fail with ENOENT, not as a failed `systemd-run`.
    pub fn program_exists(program: &str) -> bool {
        if program.contains('/') {
            return std::path::Path::new(program).is_file();
        }
        std::env::var_os("PATH").is_some_and(|paths| std::env::split_paths(&paths).any(|dir| dir.join(program).is_file()))
    }

    /// Arguments before the program: the scope execs it in place (same pid and process group).
    pub fn prefix_args(mb: u64) -> Vec<String> {
        ["--user", "--scope", "--quiet", "--collect", "-p"].iter().map(|s| s.to_string())
            .chain([format!("MemoryMax={mb}M"), "-p".into(), "MemorySwapMax=0".into(), "--".into()])
            .collect()
    }
}

/// How `processMemoryMb` is enforced here: `tree` (Windows job, Linux cgroup), `process`
/// (`RLIMIT_AS` per process) or `none` (macOS).
pub fn memory_limit_scope() -> &'static str {
    if cfg!(windows) { return "tree"; }
    #[cfg(target_os = "linux")]
    if cgroup::available() { return "tree"; }
    if cfg!(target_os = "macos") { "none" } else { "process" }
}

/// macOS accepts no address-space, data or RSS limit below what a process has already reserved
/// (hundreds of GB on arm64), so a memory limit cannot be applied there.
#[cfg(target_os = "macos")]
fn memory_limit_unsupported() -> HostError {
    HostError::new("EPOLICY", "this machine's policy sets a process memory limit, which macOS cannot enforce; \
        remove the memory limit in the machine settings to run plugin processes here")
}

pub fn spawn(spec: SpawnSpec) -> HResult<Arc<ProcessRes>> {
    // A process the limit cannot be applied to does not run.
    #[cfg(target_os = "macos")]
    if spec.memory_limit_mb.is_some() && spec.target == Target::Local && spec.persist.is_none() {
        return Err(memory_limit_unsupported());
    }
    // Linux: a cgroup scope limits the whole tree; RLIMIT_AS is the fallback.
    #[cfg(target_os = "linux")]
    let cgroup_mb = spec.memory_limit_mb.filter(|_| spec.target == Target::Local && spec.persist.is_none()
        && cgroup::available() && cgroup::program_exists(&spec.executable));
    #[cfg(not(target_os = "linux"))]
    let cgroup_mb: Option<u64> = None;
    let local = |#[allow(unused_mut)] mut c: std::process::Command| -> HResult<Spawned> {
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            c.process_group(0);
            if let Some(mb) = spec.memory_limit_mb.filter(|_| cgroup_mb.is_none()) {
                let bytes = (mb as libc::rlim_t).saturating_mul(1 << 20);
                // SAFETY: only async-signal-safe setrlimit between fork and exec.
                unsafe {
                    c.pre_exec(move || {
                        let l = libc::rlimit { rlim_cur: bytes, rlim_max: bytes };
                        if libc::setrlimit(libc::RLIMIT_AS, &l) != 0 { return Err(std::io::Error::last_os_error()); }
                        Ok(())
                    });
                }
            }
        }
        #[allow(unused_mut)]
        let mut spawned = Spawned::spawn(c, &spec.executable)?;
        #[cfg(windows)]
        if let Some(mb) = spec.memory_limit_mb {
            // A process the limit cannot be applied to does not run.
            if let Err(e) = limit_tree_memory(spawned.handle.id(), mb) {
                spawned.handle.kill();
                return Err(HostError::new("EPOLICY", format!("cannot apply the memory limit: {e}")));
            }
        }
        Ok(spawned)
    };
    let mut p = match &spec.target {
        Target::Local if spec.persist.is_some() => {
            let p = spec.persist.clone().unwrap();
            let mut c = crate::util::command(&p.bin);
            c.args(["daemon", "proc-attach", "--dir", &p.dir, "--key", &p.key, "--cwd", &spec.cwd]);
            if cfg!(windows) {
                // No POSIX shell on Windows: the daemon starts the program from its parts.
                let env: serde_json::Map<String, serde_json::Value> = spec.env.iter().map(|(k, v)| (k.clone(), v.clone().into())).collect();
                let command = serde_json::json!({"program": spec.executable, "args": spec.args, "env": env, "envRemove": spec.env_remove, "verbatim": spec.verbatim_args});
                c.args(["--spec", &command.to_string()]);
            } else {
                let sh = quoting::remote_command(&spec.cwd, &spec.executable, &spec.args, &spec.env, &spec.env_remove, spec.login_shell)
                    .map_err(HostError::invalid)?;
                c.args(["--sh", &sh]);
            }
            local(c)?
        }
        Target::Local => {
            let mut c = match cgroup_mb {
                #[cfg(target_os = "linux")]
                Some(mb) => {
                    let mut c = crate::util::command("systemd-run");
                    c.args(cgroup::prefix_args(mb)).arg(&spec.executable);
                    c
                }
                _ => crate::util::command(&spec.executable),
            };
            if spec.verbatim_args {
                #[cfg(windows)]
                {
                    use std::os::windows::process::CommandExt;
                    c.raw_arg(spec.args.join(" "));
                }
                // Never start a program with its arguments silently dropped.
                #[cfg(not(windows))]
                return Err(HostError::invalid("verbatimArgs is Windows-only"));
            } else {
                c.args(&spec.args);
            }
            c.current_dir(&spec.cwd);
            for (k, v) in &spec.env {
                c.env(k, v);
            }
            for k in &spec.env_remove {
                c.env_remove(k);
            }
            local(c)?
        }
        Target::Ssh { .. } => {
            let ssh = spec.ssh.as_ref().ok_or_else(|| HostError::new("ENOTCONN", "SSH connection unavailable"))?;
            ssh.ensure_alive()?;
            let mut remote = quoting::remote_command_on(ssh.remote_shell(), &spec.cwd, &spec.executable, &spec.args, &spec.env, &spec.env_remove, spec.login_shell)
                .map_err(HostError::invalid)?;
            if let Some(p) = &spec.persist {
                remote = format!("{} daemon proc-attach --dir {} --key {} --cwd {} --sh {}", quoting::sh_quote(&p.bin), quoting::sh_quote(&p.dir), quoting::sh_quote(&p.key), quoting::sh_quote(&spec.cwd), quoting::sh_quote(&remote));
            }
            ssh.exec(&remote)?
        }
        Target::Cloud { .. } => {
            let connection = spec.cloud.as_ref().ok_or_else(|| HostError::new("ECLOUD", "Cloud connection unavailable"))?;
            let command = quoting::remote_command(&spec.cwd, &spec.executable, &spec.args, &spec.env, &spec.env_remove, spec.login_shell)
                .map_err(HostError::invalid)?;
            crate::host::cloud::CloudChild::spawn(connection, command)?
        }
    };
    let pid = p.handle.id();
    let stdout = ByteStream::new(format!("{}:stdout", spec.executable), false);
    let stderr = ByteStream::new(format!("{}:stderr", spec.executable), true);
    let mut out = p.stdout.take().unwrap();
    let mut err = p.stderr.take().unwrap();
    let res = Arc::new(ProcessRes {
        pid,
        machine_id: spec.target.machine_id(),
        description: format!("{} {}", spec.executable, spec.args.join(" ")),
        child: Mutex::new(Some(p.handle)),
        stdin: Mutex::new(p.stdin.take()),
        stdout: stdout.clone(),
        stderr: stderr.clone(),
        exit: Mutex::new(None),
        exit_cv: Condvar::new(),
    });
    std::thread::spawn(move || pump(&mut out, &stdout));
    std::thread::spawn(move || pump(&mut err, &stderr));
    let r2 = res.clone();
    // Short programs are noticed at once; long ones are polled lazily.
    let mut nap = Duration::from_millis(2);
    std::thread::spawn(move || loop {
        let st = {
            let mut c = r2.child.lock();
            match c.as_mut() {
                Some(ch) => ch.try_wait(),
                None => return,
            }
        };
        match st {
            Ok(Some(exit)) => {
                *r2.exit.lock() = Some(exit);
                r2.exit_cv.notify_all();
                return;
            }
            Ok(None) => {
                std::thread::sleep(nap);
                nap = (nap * 2).min(Duration::from_millis(50));
            }
            Err(_) => {
                *r2.exit.lock() = Some(ExitInfo { code: None, signal: None });
                r2.exit_cv.notify_all();
                return;
            }
        }
    });
    Ok(res)
}

fn pump(r: &mut dyn Read, s: &Arc<ByteStream>) {
    let mut buf = vec![0u8; 32 * 1024];
    loop {
        match r.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => s.push(&buf[..n]),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => {
                s.finish(Some(e.to_string()));
                return;
            }
        }
    }
    s.finish(None);
}

impl ProcessRes {
    pub fn write(&self, data: &[u8]) -> HResult<()> {
        let mut g = self.stdin.lock();
        let w = g.as_mut().ok_or_else(|| HostError::new("EPIPE", "stdin closed"))?;
        w.write_all(data).and_then(|_| w.flush()).map_err(|e| HostError::new("EPIPE", e.to_string()))
    }
    pub fn close_stdin(&self) { self.stdin.lock().take(); }
    pub fn terminate(&self, signal: Option<&str>) -> HResult<()> {
        let cloud = match self.child.lock().as_ref() {
            Some(ProcHandle::Cloud(c)) => Some(c.clone()),
            _ => None,
        };
        if let Some(child) = cloud {
            if self.exit.lock().is_none() { child.terminate(signal.unwrap_or("TERM")); }
            return Ok(());
        }
        // A program on an SSH channel: signal it, then close the channel (as ending the old
        // per-process `ssh` client did), which also detaches a daemon-held process.
        let channel = match self.child.lock().as_ref() {
            Some(ProcHandle::Channel(c)) => Some(c.clone()),
            _ => None,
        };
        if let Some(c) = channel {
            if self.exit.lock().is_none() {
                c.terminate(signal.unwrap_or("TERM"));
            }
            return Ok(());
        }
        #[cfg(unix)]
        {
            let sig = match signal.unwrap_or("TERM") {
                "KILL" | "SIGKILL" => libc::SIGKILL,
                "INT" | "SIGINT" => libc::SIGINT,
                "HUP" | "SIGHUP" => libc::SIGHUP,
                _ => libc::SIGTERM,
            };
            if self.exit.lock().is_none() {
                unsafe {
                    libc::kill(-(self.pid as i32), sig);
                    libc::kill(self.pid as i32, sig);
                }
            }
            Ok(())
        }
        #[cfg(not(unix))]
        {
            // No signals here: every request ends the process and its children.
            let _ = signal;
            if self.exit.lock().is_none() {
                let tree = crate::util::command(crate::util::system32("taskkill.exe")).args(["/T", "/F", "/PID", &self.pid.to_string()])
                    .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
                if !matches!(tree, Ok(s) if s.success()) {
                    if let Some(c) = self.child.lock().as_mut() {
                        let _ = c.kill();
                    }
                }
            }
            Ok(())
        }
    }
    pub fn wait(&self, timeout: Option<Duration>) -> Option<ExitInfo> {
        let deadline = timeout.map(|t| Instant::now() + t);
        let mut g = self.exit.lock();
        loop {
            if let Some(e) = g.clone() {
                return Some(e);
            }
            match deadline {
                Some(d) => {
                    if Instant::now() >= d {
                        return None;
                    }
                    self.exit_cv.wait_until(&mut g, d);
                }
                None => self.exit_cv.wait(&mut g),
            }
        }
    }
    pub fn info(&self) -> Value {
        let (out_total, out_buf, _) = self.stdout.stats();
        json!({"pid": self.pid, "machineId": self.machine_id, "description": self.description,
               "exit": self.exit.lock().as_ref().map(|e| e.to_json()), "stdoutBytes": out_total, "stdoutBuffered": out_buf})
    }
}

/// Run to completion collecting output (bounded), with a timeout. Used for short commands such as git.
pub fn run_collect(p: &Arc<ProcessRes>, stdin: Option<&[u8]>, timeout: Duration, limit: usize) -> HResult<Value> {
    if let Some(data) = stdin {
        if matches!(p.child.lock().as_ref(), Some(ProcHandle::Cloud(_))) {
            p.write(data)?;
        } else {
            let _ = p.write(data);
        }
    }
    p.close_stdin();
    let started = Instant::now();
    let mut out = Vec::new();
    let mut err = Vec::new();
    let mut truncated = false;
    let drain = |stream: &ByteStream, output: &mut Vec<u8>, truncated: &mut bool| {
        let chunk = stream.take_all();
        let keep = chunk.len().min(limit.saturating_sub(output.len()));
        *truncated |= keep < chunk.len();
        output.extend_from_slice(&chunk[..keep]);
    };
    // Drain while the child runs: waiting for exit first deadlocks when stdout fills
    // its bounded stream buffer (for example, an esbuild bundle with image assets).
    let exit = loop {
        drain(&p.stdout, &mut out, &mut truncated);
        drain(&p.stderr, &mut err, &mut truncated);
        if let Some(exit) = p.exit.lock().clone() { break exit; }
        let remaining = timeout.saturating_sub(started.elapsed());
        if remaining.is_zero() {
            let _ = p.terminate(Some("KILL"));
            return Err(HostError::new("ETIMEDOUT", format!("command timed out after {}ms: {}", timeout.as_millis(), p.description)));
        }
        let _ = p.wait(Some(remaining.min(Duration::from_millis(5))));
    };
    // Pipe readers may still have bytes after the exit notification.
    let t0 = Instant::now();
    loop {
        drain(&p.stdout, &mut out, &mut truncated);
        drain(&p.stderr, &mut err, &mut truncated);
        if (p.stdout.is_eof() && p.stderr.is_eof()) || t0.elapsed() >= Duration::from_millis(1500) { break; }
        std::thread::sleep(Duration::from_millis(5));
    }
    if exit.code.is_none() && exit.signal.is_none() && matches!(p.child.lock().as_ref(), Some(ProcHandle::Cloud(_))) {
        return Err(HostError::new("ECLOUD", "Cloud process disconnected before its exit status. The command may have run."));
    }
    Ok(json!({
        "code": exit.code, "signal": exit.signal,
        "stdout": String::from_utf8_lossy(&out), "stderr": String::from_utf8_lossy(&err), "truncated": truncated,
    }))
}


#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn command(script: &str) -> Arc<ProcessRes> {
        spawn(SpawnSpec { target: Target::Local, ssh: None, cloud: None, executable: "/bin/sh".into(),
            args: vec!["-c".into(), script.into()], cwd: "/tmp".into(), env: vec![],
            env_remove: vec![], login_shell: false, verbatim_args: false, persist: None, memory_limit_mb: None }).unwrap()
    }

    #[test]
    fn collect_drains_output_larger_than_stream_capacity() {
        let p = command("head -c 6291456 /dev/zero; printf done >&2");
        let r = run_collect(&p, None, Duration::from_secs(10), 8 * 1024 * 1024).unwrap();
        assert_eq!(r["code"], 0);
        assert_eq!(r["stdout"].as_str().unwrap().len(), 6 * 1024 * 1024);
        assert_eq!(r["stderr"], "done");
        assert_eq!(r["truncated"], false);
    }

    #[test]
    fn collect_keeps_draining_after_output_limit() {
        let p = command("head -c 6291456 /dev/zero; printf done >&2");
        let r = run_collect(&p, None, Duration::from_secs(10), 1024).unwrap();
        assert_eq!(r["code"], 0);
        assert_eq!(r["stdout"].as_str().unwrap().len(), 1024);
        assert_eq!(r["stderr"], "done");
        assert_eq!(r["truncated"], true);
    }

    #[test]
    fn collect_still_times_out_a_running_child() {
        let p = command("exec sleep 10");
        let e = run_collect(&p, None, Duration::from_millis(25), 1024).unwrap_err();
        assert!(e.to_string().contains("ETIMEDOUT"));
    }
}

#[cfg(test)]
mod memory_limit_tests {
    use super::*;

    #[cfg(not(target_os = "macos"))]
    fn limited(script: &str, mb: u64) -> Arc<ProcessRes> {
        let (executable, args, cwd) = if cfg!(windows) {
            ("cmd.exe".to_string(), vec!["/d".to_string(), "/c".to_string(), script.to_string()], std::env::temp_dir().to_string_lossy().into_owned())
        } else {
            ("/bin/sh".to_string(), vec!["-c".to_string(), script.to_string()], "/tmp".to_string())
        };
        spawn(SpawnSpec { target: Target::Local, ssh: None, cloud: None, executable, args, cwd, env: vec![],
            env_remove: vec![], login_shell: false, verbatim_args: false, persist: None, memory_limit_mb: Some(mb) }).unwrap()
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn a_memory_limited_process_still_runs() {
        let r = run_collect(&limited("echo ok", 512), None, Duration::from_secs(20), 4096).unwrap();
        assert_eq!(r["code"], 0);
        assert_eq!(r["stdout"].as_str().unwrap().trim(), "ok");
    }

    /// The limit really binds: PowerShell cannot allocate 1 GiB under a 300 MiB job limit.
    #[cfg(windows)]
    #[test]
    fn allocation_past_the_limit_fails() {
        let run = |mb: u64| {
            let p = spawn(SpawnSpec { target: Target::Local, ssh: None, cloud: None, executable: "powershell.exe".into(),
                args: vec!["-NoProfile".into(), "-Command".into(), "$ErrorActionPreference = 'Stop'; $a = New-Object byte[] 1073741824; $a[0] = 1; exit 0".into()],
                cwd: std::env::temp_dir().to_string_lossy().into_owned(), env: vec![], env_remove: vec![], login_shell: false,
                verbatim_args: false, persist: None, memory_limit_mb: Some(mb) }).unwrap();
            run_collect(&p, None, Duration::from_secs(60), 65536).unwrap()
        };
        let limited = run(300);
        assert_ne!(limited["code"], 0, "{limited}");
        let roomy = run(4096);
        assert_eq!(roomy["code"], 0, "{roomy}");
    }

    /// The limit really binds: under 64 MiB, 512 MiB is never held. RLIMIT_AS makes the shell fail;
    /// a cgroup scope has the OOM killer end the allocating child, and the shell may carry on.
    #[cfg(all(unix, not(target_os = "macos")))]
    #[test]
    fn allocation_past_the_limit_fails() {
        let r = run_collect(&limited("head -c 536870912 /dev/zero | { v=$(cat); echo ${#v}; }", 64), None, Duration::from_secs(30), 4096).unwrap();
        assert!(r["code"] != 0 || r["stdout"].as_str().unwrap_or("").trim() != "536870912", "{r}");
    }

    /// Linux with a systemd user manager: the program runs in its own scope whose memory.max is the
    /// limit (covering its children), and a missing program still fails to start.
    #[cfg(target_os = "linux")]
    #[test]
    fn linux_limits_the_whole_tree_through_a_cgroup_scope() {
        if !cgroup::available() {
            eprintln!("no systemd user scope here: RLIMIT_AS fallback (covered by allocation_past_the_limit_fails)");
            assert_eq!(memory_limit_scope(), "process");
            return;
        }
        assert_eq!(memory_limit_scope(), "tree");
        let r = run_collect(&limited("cat /sys/fs/cgroup$(cut -d: -f3 /proc/self/cgroup)/memory.max; sh -c 'cut -d: -f3 /proc/self/cgroup'", 96), None, Duration::from_secs(30), 4096).unwrap();
        let out = r["stdout"].as_str().unwrap();
        let mut lines = out.lines();
        assert_eq!(lines.next(), Some((96u64 << 20).to_string().as_str()), "{r}");
        assert!(lines.next().is_some_and(|cgroup| cgroup.ends_with(".scope")), "a child stays in the scope: {r}");
        let missing = spawn(SpawnSpec { target: Target::Local, ssh: None, cloud: None, executable: "/nonexistent/program".into(), args: vec![],
            cwd: "/tmp".into(), env: vec![], env_remove: vec![], login_shell: false, verbatim_args: false, persist: None, memory_limit_mb: Some(96) });
        assert!(missing.is_err());
    }

    /// macOS cannot limit memory: a limited process is refused with a reason, never started unlimited.
    #[cfg(target_os = "macos")]
    #[test]
    fn macos_refuses_a_memory_limit_it_cannot_enforce() {
        let spec = SpawnSpec { target: Target::Local, ssh: None, cloud: None, executable: "/bin/sh".into(),
            args: vec!["-c".into(), "echo ok".into()], cwd: "/tmp".into(), env: vec![], env_remove: vec![], login_shell: false,
            verbatim_args: false, persist: None, memory_limit_mb: Some(512) };
        let e = spawn(spec).err().expect("refused");
        assert_eq!(e.code, "EPOLICY");
    }
}
