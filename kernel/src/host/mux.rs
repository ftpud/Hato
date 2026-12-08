//! Many programs over one byte stream, for machines where starting a channel is expensive.
//!
//! Every `wsl.exe` launch costs a second or more and WSL largely serialises them, so the desktop
//! starts one, running `hato daemon mux` in the distribution, and runs each command as a
//! connection on its stdio. A connection speaks the daemon's `exec` protocol (request line, reply
//! line, frames; see `Conn::open_daemon`), but programs are children of the mux process rather than
//! the daemon: same environment as a direct launch, and they end with the desktop.
use crate::daemon::{read_frame, write_frame};
use crate::host::stdio::{ProcHandle, Spawned};
use crate::util::{HResult, HostError};
use parking_lot::Mutex;
use std::collections::HashMap;
#[cfg(unix)]
use std::io::Read;
use std::io::{self, Write};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;

const M_READY: u8 = 32;
const M_OPEN: u8 = 33;
const M_DATA: u8 = 34;
const M_CLOSE: u8 = 35;

fn frame(t: u8, id: u32, data: &[u8]) -> Vec<u8> {
    let mut payload = Vec::with_capacity(4 + data.len());
    payload.extend_from_slice(&id.to_be_bytes());
    payload.extend_from_slice(data);
    let mut v = Vec::with_capacity(5 + payload.len());
    let _ = write_frame(&mut v, t, &payload); // writing to a Vec cannot fail
    v
}

fn split_id(data: &[u8]) -> Option<(u32, &[u8])> {
    let (id, rest) = data.split_first_chunk::<4>()?;
    Some((u32::from_be_bytes(*id), rest))
}

// ------------------------------------------------------------------------------- desktop side

type Incoming = Arc<Mutex<HashMap<u32, mpsc::UnboundedSender<Vec<u8>>>>>;

pub struct MuxLink {
    child: Mutex<ProcHandle>,
    out: crossbeam_channel::Sender<Vec<u8>>,
    conns: Incoming,
    next: AtomicU32,
    dead: Arc<AtomicBool>,
}

/// Sending half of one connection. `close` (or the peer closing) ends the receiving half.
pub struct MuxWriter {
    id: u32,
    out: crossbeam_channel::Sender<Vec<u8>>,
    conns: Incoming,
}

impl MuxWriter {
    /// Never blocks; `false` once the link is gone.
    pub fn send(&self, data: &[u8]) -> bool {
        self.conns.lock().contains_key(&self.id) && data.chunks(1 << 20).all(|c| self.out.send(frame(M_DATA, self.id, c)).is_ok())
    }
    pub fn close(&self) {
        if self.conns.lock().remove(&self.id).is_some() {
            let _ = self.out.send(frame(M_CLOSE, self.id, &[]));
        }
    }
}

impl Drop for MuxWriter {
    fn drop(&mut self) { self.close(); }
}

impl MuxLink {
    /// Wait for the far side to announce itself. One without `daemon mux` exits instead (`EUNSUPPORTED`).
    pub fn start(mut p: Spawned, timeout: Duration) -> HResult<MuxLink> {
        let (Some(mut stdin), Some(mut stdout)) = (p.stdin.take(), p.stdout.take()) else { return Err(HostError::invalid("mux needs pipes")) };
        if let Some(mut e) = p.stderr.take() {
            std::thread::spawn(move || { let _ = io::copy(&mut e, &mut io::sink()); });
        }
        let conns: Incoming = Default::default();
        let dead = Arc::new(AtomicBool::new(false));
        let (out, out_rx) = crossbeam_channel::unbounded::<Vec<u8>>();
        let (ready_tx, ready_rx) = crossbeam_channel::bounded::<()>(1);
        let link = MuxLink { child: Mutex::new(p.handle), out, conns: conns.clone(), next: AtomicU32::new(1), dead: dead.clone() };
        let writer_dead = dead.clone();
        std::thread::Builder::new().name("mux-write".into()).spawn(move || {
            for f in out_rx {
                if stdin.write_all(&f).and_then(|_| stdin.flush()).is_err() {
                    writer_dead.store(true, Ordering::SeqCst);
                    break;
                }
            }
        }).map_err(HostError::io)?;
        std::thread::Builder::new().name("mux-read".into()).spawn(move || {
            while let Ok(Some((t, data))) = read_frame(&mut stdout) {
                if t == M_READY {
                    let _ = ready_tx.try_send(());
                    continue;
                }
                let Some((id, rest)) = split_id(&data) else { continue };
                match t {
                    M_DATA => { if let Some(tx) = conns.lock().get(&id) { let _ = tx.send(rest.to_vec()); } }
                    M_CLOSE => { conns.lock().remove(&id); }
                    _ => {}
                }
            }
            // Every connection sees its stream end.
            dead.store(true, Ordering::SeqCst);
            conns.lock().clear();
        }).map_err(HostError::io)?;
        match ready_rx.recv_timeout(timeout) {
            Ok(()) => Ok(link),
            Err(_) => Err(HostError::new("EUNSUPPORTED", "the Hato binary on the machine did not start its command channel")), // dropped: killed
        }
    }

    pub fn is_alive(&self) -> bool { !self.dead.load(Ordering::SeqCst) && matches!(self.child.lock().try_wait(), Ok(None)) }

    pub fn open(&self) -> HResult<(mpsc::UnboundedReceiver<Vec<u8>>, MuxWriter)> {
        let id = self.next.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = mpsc::unbounded_channel();
        self.conns.lock().insert(id, tx);
        let writer = MuxWriter { id, out: self.out.clone(), conns: self.conns.clone() };
        // Checked after inserting: the reader marks itself dead before clearing the table.
        if self.dead.load(Ordering::SeqCst) || self.out.send(frame(M_OPEN, id, &[])).is_err() {
            return Err(HostError::new("ENOTCONN", "the machine's command channel closed"));
        }
        Ok((rx, writer))
    }

    /// Run `request` (the daemon's `exec` request) as a program with pipes.
    pub fn exec(&self, request: &serde_json::Value) -> HResult<Spawned> {
        let (rd, wr) = self.open()?;
        crate::host::sshc::daemon_program(rd.into(), wr.into(), request, false)
    }
}

impl Drop for MuxLink {
    fn drop(&mut self) { self.child.lock().kill(); }
}

// ------------------------------------------------------------------------------- machine side

/// Serve connections on `input`/`output` until `input` ends, handing each to `handle` on its own thread.
#[cfg(unix)]
pub fn serve(mut input: Box<dyn Read + Send>, output: Box<dyn Write + Send>, handle: fn(std::os::unix::net::UnixStream)) -> io::Result<()> {
    use std::net::Shutdown;
    use std::os::unix::net::UnixStream;
    type Queues = Arc<Mutex<HashMap<u32, std::sync::mpsc::Sender<Vec<u8>>>>>;
    let out = Arc::new(Mutex::new(output));
    write_frame(&mut *out.lock(), M_READY, &[])?;
    let conns: Queues = Default::default();
    while let Some((t, data)) = read_frame(&mut input)? {
        let Some((id, rest)) = split_id(&data) else { continue };
        match t {
            M_OPEN => {
                let opened = UnixStream::pair().and_then(|(near, far)| Ok((near.try_clone()?, near, far)));
                let Ok((mut reader, mut writer, far)) = opened else {
                    out.lock().write_all(&frame(M_CLOSE, id, &[]))?;
                    out.lock().flush()?;
                    continue;
                };
                // A queue per connection: a program that does not read its stdin must not stall the others.
                let (tx, rx) = std::sync::mpsc::channel::<Vec<u8>>();
                conns.lock().insert(id, tx);
                std::thread::spawn(move || {
                    for d in rx {
                        if writer.write_all(&d).is_err() { break; }
                    }
                    let _ = writer.shutdown(Shutdown::Both);
                });
                std::thread::spawn(move || handle(far));
                let (out, conns) = (out.clone(), conns.clone());
                std::thread::spawn(move || {
                    let mut buf = vec![0u8; 64 * 1024];
                    let send = |f: Vec<u8>| { let mut w = out.lock(); w.write_all(&f).and_then(|_| w.flush()) };
                    loop {
                        match reader.read(&mut buf) {
                            Ok(0) => break,
                            Ok(n) => if send(frame(M_DATA, id, &buf[..n])).is_err() { break },
                            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                            Err(_) => break,
                        }
                    }
                    if conns.lock().remove(&id).is_some() {
                        let _ = send(frame(M_CLOSE, id, &[]));
                    }
                });
            }
            M_DATA => { if let Some(tx) = conns.lock().get(&id) { let _ = tx.send(rest.to_vec()); } }
            M_CLOSE => { conns.lock().remove(&id); }
            _ => {}
        }
    }
    // The desktop is gone: its programs get HUP, and KILL two seconds later (`server::hang_up`).
    let running = !conns.lock().is_empty();
    conns.lock().clear();
    if running {
        std::thread::sleep(Duration::from_millis(2500));
    }
    Ok(())
}

/// `hato daemon mux`: command connections on this process's stdio.
#[cfg(unix)]
pub fn serve_stdio() -> anyhow::Result<()> {
    serve(Box::new(io::stdin()), Box::new(io::stdout()), crate::daemon::server::exec_connection)?;
    Ok(())
}

#[cfg(not(unix))]
pub fn serve_stdio() -> anyhow::Result<()> { anyhow::bail!("mux runs on Unix machines") }

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use serde_json::json;
    use std::os::unix::net::UnixStream;
    use std::process::{Command, Stdio};

    /// A link to an in-process `serve`; dropping the returned socket ends it like a dead `wsl.exe`.
    fn link() -> (MuxLink, UnixStream) {
        let (near, far) = UnixStream::pair().unwrap();
        let far_out = far.try_clone().unwrap();
        std::thread::spawn(move || { let _ = serve(Box::new(far), Box::new(far_out), crate::daemon::server::exec_connection); });
        let child = Command::new("sleep").arg("600").stdin(Stdio::null()).spawn().unwrap();
        let p = Spawned { handle: ProcHandle::Local(child), stdin: Some(Box::new(near.try_clone().unwrap())), stdout: Some(Box::new(near.try_clone().unwrap())), stderr: None };
        (MuxLink::start(p, Duration::from_secs(5)).unwrap(), near)
    }
    fn sh(l: &MuxLink, sh: &str) -> Spawned { l.exec(&json!({"op": "exec", "args": {"sh": sh}})).unwrap() }

    #[test]
    fn runs_programs_concurrently_with_output_status_and_stdin() {
        let (l, _s) = link();
        let slow = sh(&l, "sleep 1; echo slow");
        let started = std::time::Instant::now();
        assert_eq!(sh(&l, "echo out; echo err >&2; exit 3").collect(None, Duration::from_secs(5)).unwrap(), (3, "out\n".into(), "err\n".into()));
        assert!(started.elapsed() < Duration::from_millis(800), "not queued behind the slow one");
        let big = vec![b'x'; 3 << 20];
        let (code, out, _) = sh(&l, "cat").collect(Some(&big), Duration::from_secs(20)).unwrap();
        assert_eq!((code, out.len()), (0, big.len()));
        assert_eq!(slow.collect(None, Duration::from_secs(5)).unwrap().1, "slow\n");
    }

    #[test]
    fn a_program_ignoring_its_stdin_does_not_stall_others() {
        let (l, _s) = link();
        let mut stuck = sh(&l, "sleep 30");
        stuck.stdin.as_mut().unwrap().write_all(&vec![0u8; 4 << 20]).unwrap();
        assert_eq!(sh(&l, "echo ok").collect(None, Duration::from_secs(5)).unwrap().1, "ok\n");
        stuck.handle.kill();
        assert!(stuck.handle.wait(Some(Duration::from_secs(5))).is_some());
    }

    #[test]
    fn a_lost_link_ends_its_programs() {
        let (l, s) = link();
        let dir = tempfile_path();
        let mut p = sh(&l, &format!("trap 'echo hup > {dir}; exit' HUP; while :; do sleep 0.1; done"));
        std::thread::sleep(Duration::from_millis(300));
        s.shutdown(std::net::Shutdown::Both).unwrap();
        assert_eq!(p.handle.wait(Some(Duration::from_secs(5))).unwrap().code, None);
        std::thread::sleep(Duration::from_millis(700));
        assert_eq!(std::fs::read_to_string(&dir).unwrap(), "hup\n");
        let _ = std::fs::remove_file(&dir);
        assert!(!l.is_alive());
        assert!(l.open().is_err());
    }
    fn tempfile_path() -> String { std::env::temp_dir().join(format!("hato-mux-{}", crate::util::random_hex(6))).to_string_lossy().into_owned() }

    #[test]
    fn programs_run_in_their_own_session() {
        // Otherwise an interactive shell is stopped as a background job of the channel's terminal.
        let (l, _s) = link();
        let (_, out, _) = sh(&l, "ps -o pid=,sid= -p $$").collect(None, Duration::from_secs(5)).unwrap();
        let ids: Vec<&str> = out.split_whitespace().collect();
        assert_eq!(ids[0], ids[1], "{out}");
    }

    #[test]
    fn a_binary_without_mux_is_unsupported() {
        let mut c = Command::new("sh");
        c.args(["-c", "echo usage >&2; exit 2"]);
        let p = Spawned::spawn(c, "sh").unwrap();
        assert_eq!(MuxLink::start(p, Duration::from_secs(5)).err().unwrap().code, "EUNSUPPORTED");
    }
}
