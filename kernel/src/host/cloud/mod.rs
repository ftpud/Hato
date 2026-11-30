//! Kernel-owned, multiplexed transport to a same-user daemon socket.
pub mod account;
#[cfg(unix)]
mod activity;
pub(crate) mod browser;
mod channel;
mod enrol;
mod noise;
mod program;
mod process;
pub(crate) mod restricted;
pub use process::CloudChild;
#[cfg(unix)]
mod supervise;
mod wire;

use anyhow::{anyhow, bail, Context, Result};
use base64::Engine;
pub use channel::Channel;
use channel::Tunnel;
use futures::{SinkExt, StreamExt};
use noise::Keys;
use crate::util::{HResult, HostError};
use parking_lot::Mutex;
pub use program::Program;
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tokio::net::TcpStream;
use tokio::sync::{mpsc, oneshot, Semaphore};
use tokio::task::JoinHandle;
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::{
    client::IntoClientRequest, http, protocol::WebSocketConfig, Bytes, Message,
};
use tokio_tungstenite::{
    connect_async_tls_with_config, Connector, MaybeTlsStream, WebSocketStream,
};
use wire::{Frame, CLOSE, CREDIT, DATA, MAX_CHANNELS, MAX_DATA, MAX_MESSAGE, OPEN, WINDOW};

const DEADLINE: Duration = Duration::from_secs(10);
const HEARTBEAT_TIMEOUT: Duration = Duration::from_secs(60);
/// How long a Cloud-confirmed desktop key is trusted without asking again.
const TRUST_TTL: Duration = Duration::from_secs(60);
/// Opens may wait this long in the desktop's queue for a free channel slot plus the handshake.
const OPEN_DEADLINE: Duration = Duration::from_secs(60);

#[derive(Clone, Copy)]
#[repr(u8)]
pub enum Kind {
    Control = 1,
    Exec = 2,
    Pty = 3,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ConfigFile {
    relay: String,
    host_id: String,
    token: String,
    private_key: String,
    peer_key: Option<String>,
    peer_fingerprint: Option<String>,
    server: Option<String>,
    public_key: Option<String>,
    relay_ca_der: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BrowserAuthorization {
    Approved,
    Revoked,
    Unknown,
}

pub struct Config {
    relay: String,
    host_id: String,
    token: String,
    keys: Keys,
    server: Option<String>,
    tls: Option<Arc<rustls::ClientConfig>>,
    /// Daemon home used for host-side browser authorization. Client connections leave this unset.
    host_home: Option<PathBuf>,
    /// Desktop keys the Cloud recently confirmed for this host's owner. Revocation is enforced at
    /// the relay (revoked devices can't connect and their live channels are closed), so a short
    /// cache only avoids one HTTP round trip per channel during bursts.
    trusted: Mutex<HashMap<Vec<u8>, std::time::Instant>>,
}

fn runtime() -> &'static tokio::runtime::Runtime {
    static RUNTIME: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .thread_name("hato-cloud")
            .build()
            .expect("Cloud runtime")
    })
}

impl Config {
    pub fn load(path: &Path) -> Result<Self> {
        use std::io::Read;
        let mut options = std::fs::OpenOptions::new();
        options.read(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
        }
        let mut file = options.open(path).context("open Cloud config")?;
        let metadata = file.metadata()?;
        if !metadata.is_file() || metadata.len() > 4096 {
            bail!("Cloud config must be a regular file of at most 4096 bytes");
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            if metadata.uid() != unsafe { libc::geteuid() } || metadata.mode() & 0o7177 != 0 {
                bail!("Cloud config must be owned by the current user with mode 0600");
            }
        }
        let mut bytes = Vec::new();
        file.by_ref().take(4097).read_to_end(&mut bytes)?;
        if bytes.len() > 4096 {
            bail!("Cloud config is too large");
        }
        let file: ConfigFile =
            serde_json::from_slice(&bytes).map_err(|_| anyhow!("invalid Cloud config JSON"))?;
        let valid_id = |s: &str| {
            s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        };
        if !(1..=64).contains(&file.host_id.len())
            || !valid_id(&file.host_id)
            || !(32..=128).contains(&file.token.len())
            || !valid_id(&file.token)
        {
            bail!("invalid Cloud host ID or token");
        }
        let relay = enrol::origin(&file.relay, true)?;
        let server = file
            .server
            .as_deref()
            .map(|server| enrol::origin(server, false))
            .transpose()?;
        match (&server, &file.peer_key, &file.public_key) {
            (Some(server), None, Some(public_key))
                if enrol::relay_for(server) == relay
                    && public_key.len() == 64
                    && public_key.bytes().all(|b| b.is_ascii_hexdigit()) => {}
            (None, Some(_), None) => {}
            _ => bail!("expected an enrolled host credential or a pinned desktop configuration"),
        }
        let tls = file
            .relay_ca_der
            .map(|encoded| {
                if !relay.starts_with("wss://") {
                    bail!("a relay CA requires WSS");
                }
                let der = base64::engine::general_purpose::STANDARD
                    .decode(encoded)
                    .context("invalid relay CA encoding")?;
                let mut roots = rustls::RootCertStore::empty();
                roots.add(rustls::pki_types::CertificateDer::from(der))?;
                Ok(Arc::new(
                    rustls::ClientConfig::builder()
                        .with_root_certificates(roots)
                        .with_no_client_auth(),
                ))
            })
            .transpose()?;
        let keys = Keys::new(&file.private_key, file.peer_key.as_deref())?;
        if let Some(expected) = file.peer_fingerprint {
            if keys.peer().map(crate::util::sha256_hex).as_deref() != Some(expected.as_str()) {
                bail!("Cloud host key does not match the expected fingerprint");
            }
        }
        Ok(Self {
            relay,
            host_id: file.host_id,
            token: file.token,
            keys,
            server,
            tls,
            host_home: None,
            trusted: Mutex::new(HashMap::new()),
        })
    }

    fn for_host(mut self, home: &Path) -> Self {
        self.host_home = Some(home.to_path_buf());
        self
    }

    pub fn label(&self) -> String {
        format!("{} on {}", self.host_id, self.relay)
    }

    pub fn machine_id(&self) -> String {
        // Distinguish independent relay origins with the same host ID.
        format!("cloud:{}", crate::util::sha256_hex(self.label().as_bytes()))
    }

    pub fn fingerprint(&self) -> Option<String> {
        self.keys.peer().map(crate::util::sha256_hex)
    }

    async fn authorize_desktop(self: &Arc<Self>, peer: &[u8]) -> Result<bool> {
        if let Some(key) = self.keys.peer() {
            return Ok(peer == key);
        }
        if self
            .trusted
            .lock()
            .get(peer)
            .is_some_and(|at| at.elapsed() < TRUST_TTL)
        {
            return Ok(true);
        }
        let config = self.clone();
        let key = peer.to_vec();
        let trusted = tokio::task::spawn_blocking(move || {
            let server = config
                .server
                .as_deref()
                .context("missing Cloud account authority")?;
            enrol::trusted_device(server, &config.token, &key)
        })
        .await??;
        let mut cache = self.trusted.lock();
        cache.retain(|_, at| at.elapsed() < TRUST_TTL);
        if trusted {
            cache.insert(peer.to_vec(), std::time::Instant::now());
        } else {
            cache.remove(peer);
        }
        Ok(trusted)
    }

    async fn authorize_browser(
        self: &Arc<Self>,
        peer: &[u8],
    ) -> Result<BrowserAuthorization> {
        let home = self
            .host_home
            .clone()
            .context("missing daemon home for browser authorization")?;
        let key = hex::encode(peer);
        tokio::task::spawn_blocking(move || {
            let reply = crate::daemon::client::request(
                &home,
                &serde_json::json!({ "op": "cloud.browser.authorize", "args": { "publicKey": key } }),
            )?;
            let authorized = reply
                .get("authorized")
                .and_then(serde_json::Value::as_bool)
                .context("invalid browser authorization response")?;
            let revoked = reply
                .get("revoked")
                .and_then(serde_json::Value::as_bool)
                .context("invalid browser revocation response")?;
            Ok(if authorized {
                BrowserAuthorization::Approved
            } else if revoked {
                BrowserAuthorization::Revoked
            } else {
                BrowserAuthorization::Unknown
            })
        })
        .await?
    }
}

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;
type OpenReply = oneshot::Sender<Result<Channel>>;
type Link = mpsc::Sender<Command>;

enum Command {
    Open(Kind, OpenReply),
    Frame(Frame),
    Done(u32, u8),
    Authenticated(u32, String),
    CheckBrowsers,
}

struct Active {
    tx: Option<mpsc::Sender<Bytes>>,
    credit: Arc<Semaphore>,
    task: JoinHandle<()>,
    failure: Arc<Mutex<Option<&'static str>>>,
    browser: Option<String>,
    done: bool,
}

impl Drop for Active {
    fn drop(&mut self) {
        if !self.done && !self.task.is_finished() {
            self.failure
                .lock()
                .get_or_insert("Cloud channel disconnected");
            self.task.abort();
        }
    }
}

struct Session {
    config: Arc<Config>,
    path: Option<PathBuf>,
    channels: HashMap<u32, Active>,
    sender: mpsc::WeakSender<Command>,
    next_id: u32,
    /// Desktop opens waiting for a free slot. The relay allows MAX_CHANNELS per host, so bursts
    /// (Git, file watchers, terminals, polling) queue here instead of failing mid-handshake.
    waiting: std::collections::VecDeque<(Kind, OpenReply)>,
    browser_limits: Arc<restricted::BrowserLimits>,
}

impl Session {
    /// Start queued opens while slots are free. Callers that gave up are skipped.
    async fn drain(&mut self, socket: &mut Socket) -> Result<()> {
        while self.channels.len() < MAX_CHANNELS && self.next_id < u32::MAX {
            let Some((kind, reply)) = self.waiting.pop_front() else { break };
            if reply.is_closed() {
                continue;
            }
            self.next_id += 1;
            let id = self.next_id;
            self.start(id, kind, Some(reply))?;
            send(socket, Frame::control(OPEN, id, kind as u8).message()).await?;
        }
        Ok(())
    }

    fn start(&mut self, id: u32, kind: Kind, reply: Option<OpenReply>) -> Result<()> {
        let (tx, inbox) = channel::inbox();
        let credit = Arc::new(Semaphore::new(WINDOW));
        let commands = self
            .sender
            .upgrade()
            .ok_or_else(|| anyhow!("Cloud link closed"))?;
        let mut tunnel = Tunnel {
            id,
            inbox,
            credit: credit.clone(),
            commands: commands.clone(),
        };
        let config = self.config.clone();
        let home = config.host_home.clone();
        let limits = self.browser_limits.clone();
        let failure = Arc::new(Mutex::new(None));
        let task_failure = failure.clone();
        let task = tokio::spawn(async move {
            let result = async {
                let (mut noise, peer, peer_kind) =
                    timeout(DEADLINE, tunnel.authenticate(&config, reply.is_some())).await??;
                if let Some(reply) = reply {
                    if peer_kind != channel::PeerKind::Desktop {
                        bail!("browser keys cannot open desktop channels");
                    }
                    let (pipe, mut bridge) = tokio::io::duplex(wire::CHUNK);
                    let (lifetime, dropped) = oneshot::channel();
                    reply
                        .send(Ok(Channel {
                            pipe,
                            failure: task_failure.clone(),
                            _lifetime: lifetime,
                        }))
                        .map_err(|_| anyhow!("Cloud channel caller cancelled"))?;
                    let result = tokio::select! {
                        result = tunnel.bridge(&mut bridge, noise) => result,
                        _ = dropped => Err(anyhow!("Cloud channel released")),
                    };
                    if result.is_err() {
                        *task_failure.lock() = Some("Cloud channel interrupted");
                    }
                    result
                } else {
                    match peer_kind {
                        channel::PeerKind::Desktop => {
                            let home = home.ok_or_else(|| anyhow!("missing daemon home"))?;
                            tunnel
                                .serve_incoming_desktop(noise, &peer, home)
                                .await
                        }
                        channel::PeerKind::Browser => {
                            if !matches!(kind, Kind::Control) {
                                bail!("browser channels only allow control requests");
                            }
                            let home = home.ok_or_else(|| anyhow!("missing daemon home"))?;
                            restricted::serve_browser(
                                &mut tunnel,
                                &mut noise,
                                home,
                                hex::encode(&peer),
                                limits,
                            )
                            .await
                        }
                    }
                }
            }
            .await;
            let reason = if result.is_ok() { 0 } else { 3 };
            let _ = commands.send(Command::Done(id, reason)).await;
        });
        self.channels.insert(
            id,
            Active {
                tx: Some(tx),
                credit,
                task,
                failure,
                browser: None,
                done: false,
            },
        );
        Ok(())
    }

    async fn command(&mut self, socket: &mut Socket, command: Command) -> Result<()> {
        match command {
            Command::Open(kind, reply) => {
                if self.next_id == u32::MAX {
                    let _ = reply.send(Err(anyhow!("Cloud channel limit reached")));
                    return Ok(());
                }
                if self.waiting.len() >= 4 * MAX_CHANNELS {
                    let _ = reply.send(Err(anyhow!("Too many Cloud requests are waiting; try again")));
                    return Ok(());
                }
                self.waiting.push_back((kind, reply));
                self.drain(socket).await
            }
            Command::Frame(frame) => {
                if self.channels.contains_key(&frame.id) {
                    send(socket, frame.message()).await?;
                }
                Ok(())
            }
            Command::Done(id, reason) => {
                if let Some(mut active) = self.channels.remove(&id) {
                    active.done = true;
                    send(socket, Frame::control(CLOSE, id, reason).message()).await?;
                }
                self.drain(socket).await
            }
            Command::Authenticated(id, key) => {
                if let Some(active) = self.channels.get_mut(&id) {
                    active.browser = Some(key);
                }
                Ok(())
            }
            Command::CheckBrowsers => self.check_browsers(socket).await,
        }
    }

    async fn check_browsers(&mut self, socket: &mut Socket) -> Result<()> {
        let keys = self
            .channels
            .values()
            .filter_map(|active| active.browser.clone())
            .collect::<Vec<_>>();
        if keys.is_empty() {
            return Ok(());
        }
        let Some(home) = self.config.host_home.clone() else {
            return Ok(());
        };
        let request_keys = keys.clone();
        let check = timeout(Duration::from_secs(1), async move {
            tokio::task::spawn_blocking(move || {
                crate::daemon::client::request(
                    &home,
                    &serde_json::json!({ "op": "cloud.browser.check", "args": { "keys": request_keys } }),
                )
            })
            .await?
        })
        .await;
        let Ok(Ok(check)) = check else {
            return Ok(());
        };
        let authorized = check["authorized"].as_array().cloned().unwrap_or_default();
        let revoked = keys
            .iter()
            .filter(|key| !authorized.iter().any(|entry| entry.as_str() == Some(key.as_str())))
            .cloned()
            .collect::<Vec<_>>();
        for key in revoked {
            let ids = self
                .channels
                .iter()
                .filter(|(_, active)| active.browser.as_deref() == Some(key.as_str()))
                .map(|(id, _)| *id)
                .collect::<Vec<_>>();
            for id in ids {
                self.channels.remove(&id);
                send(socket, Frame::control(CLOSE, id, 3).message()).await?;
            }
        }
        self.drain(socket).await
    }

    async fn receive(&mut self, socket: &mut Socket, frame: Frame) -> Result<()> {
        let id = frame.id;
        if frame.op == OPEN {
            if self.path.is_none()
                || id <= self.next_id
                || frame.payload.len() != 1
                || !(1..=3).contains(&frame.payload[0])
            {
                bail!("invalid relay open frame");
            }
            self.next_id = id;
            let kind = match frame.payload[0] {
                1 => Kind::Control,
                2 => Kind::Exec,
                3 => Kind::Pty,
                _ => unreachable!(),
            };
            // The relay enforces MAX_CHANNELS live channels per host and frees a slot as soon as
            // either side closes, while this side still drains the finished channel. Headroom
            // keeps a burst the relay admitted from being refused here.
            return if self.channels.len() >= 2 * MAX_CHANNELS {
                send(socket, Frame::control(CLOSE, id, 2).message()).await
            } else {
                self.start(id, kind, None)
            };
        }
        let Some(active) = self.channels.get_mut(&id) else {
            return Ok(());
        };
        let valid = match frame.op {
            DATA if !frame.payload.is_empty() && frame.payload.len() <= MAX_DATA => active
                .tx
                .as_ref()
                .is_some_and(|tx| tx.try_send(frame.payload).is_ok()),
            CREDIT if frame.payload.len() == 1 && frame.payload[0] != 0 => {
                let n = frame.payload[0] as usize;
                if active.credit.available_permits() + n <= WINDOW {
                    active.credit.add_permits(n);
                    true
                } else {
                    false
                }
            }
            CLOSE if frame.payload.as_ref() == [0] => {
                // Drain already queued ciphertext and require encrypted EOF for a clean finish.
                active.tx.take();
                true
            }
            CLOSE => {
                self.channels.remove(&id);
                return self.drain(socket).await;
            }
            _ => false,
        };
        if !valid {
            self.channels.remove(&id);
            send(socket, Frame::control(CLOSE, id, 2).message()).await?;
            return self.drain(socket).await;
        }
        Ok(())
    }
}

async fn send(socket: &mut Socket, message: Message) -> Result<()> {
    timeout(DEADLINE, socket.send(message)).await??;
    Ok(())
}

async fn dial(config: &Config, role: &str) -> Result<Socket> {
    let mut request = format!("{}/relay/v1/{role}", config.relay).into_client_request()?;
    let token = http::HeaderValue::from_str(&format!("Bearer {}", config.token))?;
    request
        .headers_mut()
        .insert(http::header::AUTHORIZATION, token);
    request
        .headers_mut()
        .insert("x-hato-host", http::HeaderValue::from_str(&config.host_id)?);
    let limits = WebSocketConfig::default()
        .read_buffer_size(MAX_MESSAGE)
        .write_buffer_size(0)
        .max_write_buffer_size(2 * MAX_MESSAGE)
        .max_message_size(Some(MAX_MESSAGE))
        .max_frame_size(Some(MAX_MESSAGE));
    let tls = config
        .tls
        .as_ref()
        .map(|tls| Connector::Rustls(tls.clone()));
    let (socket, _) = timeout(
        DEADLINE,
        connect_async_tls_with_config(request, Some(limits), true, tls),
    )
    .await?
    .map_err(|error| match error {
        tokio_tungstenite::tungstenite::Error::Http(ref reply) => {
            anyhow!("Cloud relay rejected the connection ({})", reply.status())
        }
        _ => anyhow!("could not connect to the Cloud relay: {error}"),
    })?;
    Ok(socket)
}

async fn drive(
    mut socket: Socket,
    mut session: Session,
    mut commands: mpsc::Receiver<Command>,
) -> Result<()> {
    let idle = tokio::time::sleep(HEARTBEAT_TIMEOUT);
    tokio::pin!(idle);
    loop {
        tokio::select! {
            command = commands.recv() => match command {
                Some(command) => session.command(&mut socket, command).await?,
                None => return Ok(()),
            },
            message = socket.next() => {
                let message = message.ok_or_else(|| anyhow!("Cloud relay disconnected"))??;
                idle.as_mut().reset(tokio::time::Instant::now() + HEARTBEAT_TIMEOUT);
                match message {
                    Message::Binary(bytes) => session.receive(&mut socket, Frame::decode(bytes)?).await?,
                    Message::Ping(_) => timeout(DEADLINE, socket.flush()).await??,
                    Message::Pong(_) => {},
                    Message::Close(_) => bail!("Cloud relay closed the link"),
                    _ => bail!("invalid Cloud relay message"),
                }
            },
            _ = &mut idle => bail!("Cloud relay heartbeat timed out"),
        }
    }
}

pub struct Connection {
    config: Arc<Config>,
    link: tokio::sync::Mutex<Option<(Link, JoinHandle<()>)>>,
    closed: std::sync::atomic::AtomicBool,
}

impl Connection {
    pub fn new(config: Config) -> Self {
        Self {
            config: Arc::new(config),
            link: tokio::sync::Mutex::new(None),
            closed: std::sync::atomic::AtomicBool::new(false),
        }
    }

    pub fn machine_id(&self) -> String {
        self.config.machine_id()
    }

    pub fn pinned_host(&self) -> HResult<(&str, &str, String)> {
        let fingerprint = self.config.fingerprint().ok_or_else(|| HostError::invalid("Cloud host key is not pinned"))?;
        Ok((&self.config.relay, &self.config.host_id, fingerprint))
    }

    pub async fn open(&self, kind: Kind) -> Result<Channel> {
        let sender = {
            let mut link = self.link.lock().await;
            if self.closed.load(std::sync::atomic::Ordering::Acquire) {
                bail!("Cloud connection closed");
            }
            if !link
                .as_ref()
                .is_some_and(|(sender, task)| !sender.is_closed() && !task.is_finished())
            {
                let socket = dial(&self.config, "client").await?;
                let (sender, receiver) = mpsc::channel(2 * MAX_CHANNELS);
                let session = Session {
                    config: self.config.clone(),
                    path: None,
                    channels: HashMap::new(),
                    sender: sender.downgrade(),
                    next_id: 0,
                    waiting: std::collections::VecDeque::new(),
                    browser_limits: Arc::new(restricted::BrowserLimits::default()),
                };
                let task = tokio::spawn(async move {
                    let _ = drive(socket, session, receiver).await;
                });
                *link = Some((sender, task));
            }
            link.as_ref().expect("Cloud link initialized").0.clone()
        };
        let (reply, result) = oneshot::channel();
        sender
            .send(Command::Open(kind, reply))
            .await
            .map_err(|_| anyhow!("Cloud relay disconnected"))?;
        timeout(OPEN_DEADLINE, result)
            .await
            .map_err(|_| anyhow!("Cloud host did not answer in time"))?
            .map_err(|_| anyhow!("The Cloud host isn't ready: it may be offline or restarting Hato. Hato retries automatically; if it persists, check the host in the Cloud panel."))?
    }

    pub async fn disconnect(&self) {
        self.closed
            .store(true, std::sync::atomic::Ordering::Release);
        if let Some((_, task)) = self.link.lock().await.take() {
            task.abort();
        }
    }

    pub fn wait<F: std::future::Future>(future: F) -> F::Output {
        runtime().block_on(future)
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        if let Some((_, task)) = self.link.get_mut().take() {
            task.abort();
        }
    }
}

#[cfg(unix)]
pub async fn connect_host(config: Config, path: PathBuf) -> Result<()> {
    let config = Arc::new(config);
    let browser_limits = Arc::new(restricted::BrowserLimits::default());
    let mut delay = Duration::from_millis(250);
    loop {
        let started = tokio::time::Instant::now();
        if let Ok(socket) = dial(&config, "host").await {
            let (sender, receiver) = mpsc::channel(2 * MAX_CHANNELS);
            let checks = sender.clone();
            tokio::spawn(async move {
                loop {
                    tokio::time::sleep(Duration::from_millis(250)).await;
                    if checks.send(Command::CheckBrowsers).await.is_err() {
                        break;
                    }
                }
            });
            let session = Session {
                config: config.clone(),
                path: Some(path.clone()),
                channels: HashMap::new(),
                sender: sender.downgrade(),
                next_id: 0,
                waiting: std::collections::VecDeque::new(),
                browser_limits: browser_limits.clone(),
            };
            let _ = drive(socket, session, receiver).await;
        }
        if started.elapsed() > Duration::from_secs(30) {
            delay = Duration::from_millis(250);
        }
        tokio::time::sleep(delay).await;
        delay = (delay * 2).min(Duration::from_secs(10));
    }
}

#[cfg(unix)]
pub use supervise::{daemon_managed, watch as supervise_daemon};

#[cfg(unix)]
fn run_connector(config: Config, home: &Path) -> Result<()> {
    if let Some(server) = config.server.clone() {
        activity::spawn(home.to_path_buf(), server, config.token.clone());
    }
    Connection::wait(connect_host(
        config.for_host(home),
        crate::daemon::socket_path(home),
    ))
}

pub fn cli(args: &[String]) -> i32 {
    let result = match args.first().map(String::as_str) {
        Some("keygen") if args.len() == 2 => keygen(Path::new(&args[1])),
        #[cfg(unix)]
        Some("devices") => devices(&args[1..]),
        #[cfg(unix)]
        Some("enroll") => enrol::run(&args[1..]),
        #[cfg(unix)]
        Some("upgrade") => {
            let flags = crate::daemon::Args::parse(&args[1..]);
            let home = crate::daemon::home_dir(flags.get("dir"));
            (|| {
                let config = Config::load(&home.join("cloud/host.json"))?;
                if config.server.is_none()
                    || Some(config.relay.as_str()) != flags.get("relay")
                    || Some(config.host_id.as_str()) != flags.get("host-id")
                    || Some(config.keys.local_fingerprint()?.as_str()) != flags.get("fingerprint")
                {
                    bail!("SSH target does not match the enrolled Cloud host");
                }
                supervise::upgrade(&home)
            })()
        }
        #[cfg(unix)]
        Some("connect" | "supervise" | "service") => {
            let command = args[0].as_str();
            let flags = crate::daemon::Args::parse(&args[1..]);
            let home = crate::daemon::home_dir(flags.get("dir"));
            let path = flags
                .get("config")
                .map(PathBuf::from)
                .unwrap_or_else(|| home.join("cloud/host.json"));
            match command {
                "supervise" => supervise::install(&home, flags.has("require-systemd")),
                "service" => supervise::service(&home),
                _ => {
                    if flags.has("parent-stdin") { supervise::close_on_parent_exit(); }
                    Config::load(&path).and_then(|config| run_connector(config, &home))
                }
            }
        }
        _ => Err(anyhow!(
            "usage: hato cloud keygen <private-key-file> | devices list | devices approve <CODE> | devices revoke <KEY-OR-FINGERPRINT> | devices approvals <on|off> | enroll [--server URL] [--claim -] | connect [--dir DIR] [--config FILE]"
        )),
    };
    match result {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("hato cloud: {error:#}");
            1
        }
    }
}

/// Resolve a browser code to a host pending entry. Cloud may name the key, but only this host
/// creates the pending entry that `BrowserStore::approve` will accept.
#[cfg(unix)]
pub(super) fn ensure_browser_pending(home: &Path, args: &Value) -> Result<Value> {
    let code = browser::normalize_code(
        args.get("code")
            .and_then(Value::as_str)
            .ok_or_else(|| anyhow!("missing code"))?,
    )?;
    let supplied_key = args
        .get("publicKey")
        .and_then(Value::as_str)
        .map(browser::parse_key)
        .transpose()?;
    let list = crate::daemon::client::request(
        home,
        &serde_json::json!({"op":"cloud.browser.list","args":{}}),
    )?;
    let pending = list["pending"]
        .as_array()
        .and_then(|devices| {
            devices
                .iter()
                .find(|device| device["code"].as_str() == Some(code.as_str()))
                .cloned()
        });
    let device = match pending {
        Some(device) => device,
        None => {
            let config = Config::load(&home.join("cloud/host.json"))?;
            let server = config.server.as_deref().ok_or_else(|| {
                anyhow!("unknown or expired approval code; no enrolled Cloud authority can resolve it")
            })?;
            enrol::pending_browser(server, &config.token, &code)?
        }
    };
    if supplied_key.as_deref().is_some_and(|key| {
        device["publicKey"].as_str() != Some(key)
    }) {
        bail!("approval code belongs to another browser key");
    }
    if list["pending"]
        .as_array()
        .is_none_or(|devices| !devices.iter().any(|device| device["code"] == code))
    {
        crate::daemon::client::request(
            home,
            &serde_json::json!({"op":"cloud.browser.pending","args":{
                "publicKey":device["publicKey"],"name":device["name"],"code":code
            }}),
        )?;
    }
    Ok(device)
}

#[cfg(unix)]
fn devices(args: &[String]) -> Result<()> {
    use crate::daemon::{self, Args};
    use serde_json::{json, Value};

    if args.is_empty() {
        bail!("usage: hato cloud devices list | approve <CODE> | revoke <KEY-OR-FINGERPRINT> | approvals <on|off>");
    }
    let action = args[0].as_str();
    let positional = match action {
        "list" => 1,
        "approve" | "revoke" | "approvals" => 2,
        _ => bail!("usage: hato cloud devices list | approve <CODE> | revoke <KEY-OR-FINGERPRINT> | approvals <on|off>"),
    };
    if args.len() < positional
        || args
            .get(positional)
            .is_some_and(|argument| !argument.starts_with("--"))
    {
        bail!("usage: hato cloud devices list | approve <CODE> | revoke <KEY-OR-FINGERPRINT> | approvals <on|off>");
    }
    let value = (positional == 2).then(|| args[1].as_str());
    let flags = Args::parse(&args[positional..]);
    if flags
        .flags
        .iter()
        .any(|(name, _)| name != "dir")
        || !flags.bools.is_empty()
        || !flags.rest.is_empty()
    {
        bail!("cloud devices only accepts --dir DIR");
    }
    let home = daemon::home_dir(flags.get("dir"));
    let call = |op: &str, args: Value| -> Result<Value> {
        daemon::client::request(&home, &json!({"op":op,"args":args}))
    };
    let result = match action {
        "list" => call("cloud.browser.list", json!({}))?,
        "revoke" => call(
            "cloud.browser.revoke",
            json!({"publicKey":value.expect("revoke value")}),
        )?,
        "approvals" => {
            let enabled = match value.expect("approval setting") {
                "on" => true,
                "off" => false,
                _ => bail!("approval setting must be on or off"),
            };
            call(
                "cloud.browser.setting",
                json!({"allowApprovalsFromWeb":enabled}),
            )?
        }
        "approve" => {
            let code = browser::normalize_code(value.expect("approval code"))?;
            let device = ensure_browser_pending(&home, &json!({"code":code}))?;
            call(
                "cloud.browser.approve",
                json!({
                    "publicKey":device["publicKey"],
                    "name":device["name"],
                    "code":code,
                    "approvedBy":"cli",
                }),
            )?
        }
        _ => unreachable!(),
    };
    println!("{}", serde_json::to_string_pretty(&result)?);
    Ok(())
}

fn keygen(path: &Path) -> Result<()> {
    use std::io::Write;
    let keys = noise::generate()?;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut out = options.open(path).context("create private key file")?;
    writeln!(out, "{}", hex::encode(&keys.private))?;
    out.sync_all()?;
    println!("public key: {}", hex::encode(&keys.public));
    println!(
        "SHA-256 fingerprint: {}",
        crate::util::sha256_hex(&keys.public)
    );
    Ok(())
}
