//! Real daemon + relay + Noise coverage for the restricted browser channel. The relay is a small
//! loopback WebSocket switch; it sees only the same encrypted relay frames as HatoCloud.
#![cfg(unix)]

use anyhow::{bail, ensure, Context, Result};
use futures::{SinkExt, StreamExt};
use hato_kernel::daemon::client::request as daemon_request;
use hato_kernel::host::cloud::{Config, Connection, Kind};
use serde_json::{json, Value};
use std::net::TcpListener;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tokio::time::timeout;
use tokio_tungstenite::accept_hdr_async;
use tokio_tungstenite::tungstenite::handshake::server::ErrorResponse;
use tokio_tungstenite::tungstenite::http::header;
use tokio_tungstenite::tungstenite::Message;

const HATO: &str = env!("CARGO_BIN_EXE_hato");
const TOKEN: &str = "browser-relay-test-token-000000000000";

struct ChildGuard(Child);
impl Drop for ChildGuard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn keypair() -> Result<snow::Keypair> {
    Ok(snow::Builder::new("Noise_IK_25519_ChaChaPoly_BLAKE2s".parse()?).generate_keypair()?)
}

fn private_config(path: &Path, fields: Value) -> Result<()> {
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    std::io::Write::write_all(&mut file, &serde_json::to_vec(&fields)?)?;
    Ok(())
}

fn wait_daemon(home: &Path) -> Result<()> {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        if daemon_request(home, &json!({"op":"hello"})).is_ok() {
            return Ok(());
        }
        ensure!(Instant::now() < deadline, "daemon did not start");
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn push_test_cloud_control(home: &Path) -> Result<()> {
    daemon_request(
        home,
        &json!({"op":"plugins.push","args":{
            "manifest":{
                "schemaVersion":2,"id":"cloud-control","name":"Cloud control test",
                "kind":"service","entry":"dist/cloud-control.mjs","moduleApiVersion":1,
                "runsOn":"workspace","capabilities":[],"calls":[]
            },
            "code":"export default {id:'cloud-control',moduleApiVersion:1,methods:{'sessions.list':(_ctx,args,meta)=>({caller:meta.caller,deviceFingerprint:args.deviceFingerprint})}};",
            "approved":[]
        }}),
    )?;
    Ok(())
}

#[derive(Clone, Copy, Debug)]
enum Role {
    Host,
    Browser,
}

impl Role {
    fn other(self) -> Self {
        match self {
            Self::Host => Self::Browser,
            Self::Browser => Self::Host,
        }
    }
}

type PeerSlot = Arc<StdMutex<Option<mpsc::UnboundedSender<Message>>>>;

struct Relay {
    listener: JoinHandle<()>,
    peers: Arc<StdMutex<Vec<JoinHandle<()>>>>,
}

impl Relay {
    #[allow(clippy::result_large_err)]
    async fn start() -> Result<(Self, u16)> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let port = listener.local_addr()?.port();
        listener.set_nonblocking(true)?;
        let listener = tokio::net::TcpListener::from_std(listener)?;
        let host: PeerSlot = Arc::new(StdMutex::new(None));
        let browser: PeerSlot = Arc::new(StdMutex::new(None));
        let peers = Arc::new(StdMutex::new(Vec::new()));
        let accept_peers = peers.clone();
        let accept_host = host.clone();
        let accept_browser = browser.clone();
        let accept = tokio::spawn(async move {
            loop {
                let Ok((stream, _)) = listener.accept().await else {
                    break;
                };
                let host = accept_host.clone();
                let browser = accept_browser.clone();
                accept_peers.lock().unwrap().push(tokio::spawn(async move {
                    let mut role = None;
                    let socket = accept_hdr_async(stream, |request: &tokio_tungstenite::tungstenite::handshake::server::Request, response| {
                        let authorized = request.headers().get(header::AUTHORIZATION)
                            .and_then(|value| value.to_str().ok()) == Some(format!("Bearer {TOKEN}").as_str())
                            && request.headers().get("x-hato-host").and_then(|value| value.to_str().ok()) == Some("browser-test");
                        role = match request.uri().path() {
                            "/relay/v1/host" => Some(Role::Host),
                            "/relay/v1/client" => Some(Role::Browser),
                            _ => None,
                        };
                        if authorized && role.is_some() { Ok(response) } else {
                            Err(ErrorResponse::new(Some("forbidden".into())))
                        }
                    }).await;
                    let Ok(mut socket) = socket else { return };
                    let Some(role) = role else { return };
                    let (incoming, mut outgoing) = mpsc::unbounded_channel::<Message>();
                    let slot = match role { Role::Host => &host, Role::Browser => &browser };
                    *slot.lock().unwrap() = Some(incoming);
                    loop {
                        tokio::select! {
                            message = socket.next() => match message {
                                Some(Ok(Message::Binary(bytes))) => {
                                    let peer = match role.other() { Role::Host => &host, Role::Browser => &browser };
                                    let Some(sender) = peer.lock().unwrap().clone() else { continue };
                                    if sender.send(Message::Binary(bytes)).is_err() { break; }
                                }
                                Some(Ok(Message::Ping(bytes))) => { let _ = socket.send(Message::Pong(bytes)).await; }
                                Some(Ok(Message::Pong(_))) => {}
                                _ => break,
                            },
                            message = outgoing.recv() => match message {
                                Some(message) => { if socket.send(message).await.is_err() { break; } }
                                None => break,
                            },
                        }
                    }
                }));
            }
        });
        Ok((
            Self {
                listener: accept,
                peers,
            },
            port,
        ))
    }
}

impl Drop for Relay {
    fn drop(&mut self) {
        self.listener.abort();
        for peer in self.peers.lock().unwrap().drain(..) {
            peer.abort();
        }
    }
}

async fn browser_request(connection: &Connection, method: &str, params: Value) -> Result<Value> {
    let mut channel = connection.open(Kind::Control).await?;
    let line = format!(
        "{}\n",
        json!({"id":"browser-test","method":method,"params":params})
    );
    channel.write_all(line.as_bytes()).await?;
    let reader = BufReader::new(channel);
    let mut line = Vec::new();
    reader
        .take(1024 * 1024 + 1)
        .read_until(b'\n', &mut line)
        .await?;
    ensure!(
        line.len() <= 1024 * 1024 && line.last() == Some(&b'\n'),
        "truncated browser response"
    );
    Ok(serde_json::from_slice(&line)?)
}

async fn wait_browser(connection: &Connection) -> Result<Value> {
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        match browser_request(connection, "host.info", json!({})).await {
            Ok(reply) if reply["ok"] == true => return Ok(reply),
            Ok(reply) => bail!("host.info failed: {reply}"),
            Err(error) if Instant::now() < deadline => {
                let _ = error;
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
            Err(error) => return Err(error),
        }
    }
}

async fn wait_desktop(connection: &Connection) -> Result<()> {
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        let last = match connection.request(&json!({"op":"hello"})).await {
            Ok(reply) if reply["abi"] == 1 => return Ok(()),
            Ok(reply) => format!("unexpected reply {reply}"),
            Err(error) => error.to_string(),
        };
        if Instant::now() >= deadline {
            bail!("desktop channel did not become ready: {last}");
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

fn device_cli(home: &Path, args: &[&str]) -> Result<Value> {
    let output = Command::new(HATO)
        .arg("cloud")
        .arg("devices")
        .args(args)
        .arg("--dir")
        .arg(home)
        .output()?;
    ensure!(
        output.status.success(),
        "cloud devices {:?} failed: {}",
        args,
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(serde_json::from_slice(&output.stdout)?)
}

#[test]
fn device_cli_approves_lists_sets_and_revokes() -> Result<()> {
    let temporary = tempfile::tempdir()?;
    let home = temporary.path();
    let _daemon = ChildGuard(
        Command::new(HATO)
            .args(["daemon", "serve", "--dir"])
            .arg(home)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?,
    );
    wait_daemon(home)?;
    let key = "55".repeat(32);
    let fingerprint = hato_kernel::util::sha256_hex(&hex::decode(&key)?);
    ensure!(daemon_request(
        home,
        &json!({"op":"cloud.browser.approve","args":{
            "publicKey":key,"name":"CLI browser","code":"ABCD-EFGH"
        }})
    )
    .is_err());
    daemon_request(
        home,
        &json!({"op":"cloud.browser.pending","args":{
            "publicKey":key,"name":"CLI browser","code":"ABCD-EFGH"
        }}),
    )?;
    let approved = device_cli(home, &["approve", "abcd-efgh"])?;
    ensure!(approved["approvedBy"] == "cli" && approved["fingerprint"] == fingerprint);
    let listed = device_cli(home, &["list"])?;
    ensure!(listed["devices"]
        .as_array()
        .unwrap()
        .iter()
        .any(|device| device["fingerprint"] == fingerprint));
    let setting = device_cli(home, &["approvals", "off"])?;
    ensure!(setting["allowApprovalsFromWeb"] == false);
    ensure!(device_cli(home, &["list"])?["allowApprovalsFromWeb"] == false);
    device_cli(home, &["revoke", &fingerprint])?;
    ensure!(device_cli(home, &["list"])?["devices"]
        .as_array()
        .unwrap()
        .is_empty());
    let rejected = Command::new(HATO)
        .args(["cloud", "devices", "approve", "ABCD-EFGH", "--dir"])
        .arg(home)
        .output()?;
    ensure!(
        !rejected.status.success(),
        "expired approval code was accepted"
    );
    Ok(())
}

#[test]
fn browser_devices_are_host_approved_restricted_and_revocable() -> Result<()> {
    Connection::wait(async { timeout(Duration::from_secs(90), exercise()).await? })
}

async fn exercise() -> Result<()> {
    let temporary = tempfile::tempdir()?;
    let home = temporary.path();
    std::fs::create_dir(home.join("cloud"))?;
    std::fs::set_permissions(home.join("cloud"), std::fs::Permissions::from_mode(0o700))?;
    let host_key = keypair()?;
    let desktop_key = keypair()?;
    let browser_key = keypair()?;
    let unknown_key = keypair()?;
    let (_relay, port) = Relay::start().await?;
    let relay = format!("ws://127.0.0.1:{port}");

    let daemon = ChildGuard(
        Command::new(HATO)
            .args(["daemon", "serve", "--dir"])
            .arg(home)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?,
    );
    wait_daemon(home)?;
    push_test_cloud_control(home)?;

    let host_config = home.join("cloud/host.json");
    private_config(
        &host_config,
        json!({
            "relay":relay,"hostId":"browser-test","token":TOKEN,
            "privateKey":hex::encode(&host_key.private),"peerKey":hex::encode(&desktop_key.public),
        }),
    )?;
    let _host = ChildGuard(
        Command::new(HATO)
            .args(["cloud", "connect", "--dir"])
            .arg(home)
            .arg("--config")
            .arg(&host_config)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?,
    );

    let client = |name: &str, private: &[u8], public: &[u8]| -> Result<Connection> {
        let path = home.join(name);
        private_config(
            &path,
            json!({
                "relay":relay,"hostId":"browser-test","token":TOKEN,
                "privateKey":hex::encode(private),"peerKey":hex::encode(public),
            }),
        )?;
        Ok(Connection::new(Config::load(&path)?))
    };
    let desktop = client("desktop.json", &desktop_key.private, &host_key.public)?;
    wait_desktop(&desktop).await?;
    let public_key = hex::encode(&browser_key.public);
    let fingerprint = hato_kernel::util::sha256_hex(&browser_key.public);
    daemon_request(
        home,
        &json!({"op":"cloud.browser.pending","args":{
            "publicKey":public_key,"name":"Pixel","code":"ABCD-EFGH"
        }}),
    )?;
    let approved = desktop
        .request(&json!({"op":"cloud.browser.approve","args":{
            "publicKey":public_key,"name":"Pixel","code":"ABCD-EFGH"
        }}))
        .await
        .map_err(|error| anyhow::anyhow!("{error}"))?;
    ensure!(
        approved["approvedBy"].as_str()
            == Some(
                format!(
                    "desktop:{}",
                    hato_kernel::util::sha256_hex(&desktop_key.public)
                )
                .as_str()
            )
    );
    desktop.disconnect().await;

    let unknown = client("unknown.json", &unknown_key.private, &host_key.public)?;
    ensure!(
        matches!(
            timeout(Duration::from_secs(5), unknown.open(Kind::Control)).await,
            Err(_) | Ok(Err(_))
        ),
        "unknown browser key opened a channel"
    );
    drop(unknown);

    let browser = client("browser.json", &browser_key.private, &host_key.public)?;
    let info = wait_browser(&browser).await?;
    ensure!(info["result"]["device"]["fingerprint"] == fingerprint);

    let control = browser_request(&browser, "sessions.list", json!({})).await?;
    ensure!(control["ok"] == true);
    ensure!(control["result"]["caller"] == "cloud.browser");
    ensure!(control["result"]["deviceFingerprint"] == fingerprint);

    // The web client keeps one channel per host and sends many requests over it.
    {
        let channel = browser.open(Kind::Control).await?;
        let (read, mut write) = tokio::io::split(channel);
        let mut lines = BufReader::new(read).lines();
        for id in ["first", "second", "third"] {
            let request = json!({"id":id,"method":"sessions.list","params":{}});
            write.write_all(format!("{request}\n").as_bytes()).await?;
            let line = lines.next_line().await?.context("persistent channel closed early")?;
            let reply: Value = serde_json::from_str(&line)?;
            ensure!(reply["id"] == id && reply["ok"] == true, "persistent reply {reply}");
        }
    }

    let refused = browser_request(&browser, "exec", json!({"text":"DO-NOT-AUDIT"})).await?;
    ensure!(
        refused["ok"] == false
            && refused["error"]["message"]
                .as_str()
                .is_some_and(|message| message.contains("not allowed"))
    );

    daemon_request(
        home,
        &json!({"op":"cloud.browser.setting","args":{"allowApprovalsFromWeb":false}}),
    )?;
    ensure!(
        daemon_request(home, &json!({"op":"cloud.browser.setting","args":{}}))?
            ["allowApprovalsFromWeb"]
            == false
    );
    let disabled = browser_request(
        &browser,
        "sessions.permission",
        json!({
            "id":"session","permissionId":"permission","optionId":"allow-once"
        }),
    )
    .await?;
    ensure!(
        disabled["ok"] == false
            && disabled["error"]["message"]
                .as_str()
                .is_some_and(|message| message.contains("disabled"))
    );
    daemon_request(
        home,
        &json!({"op":"cloud.browser.setting","args":{"allowApprovalsFromWeb":true}}),
    )?;

    let audit = std::fs::read_to_string(home.join("data/logs/cloud-browser-audit.jsonl"))?;
    ensure!(
        audit.contains(&fingerprint)
            && audit.contains("host.info")
            && audit.contains("sessions.list")
            && audit.contains("refused")
    );
    ensure!(
        !audit.contains("DO-NOT-AUDIT"),
        "audit stored request payloads"
    );

    let mut live = browser.open(Kind::Control).await?;
    daemon_request(
        home,
        &json!({"op":"cloud.browser.revoke","args":{"publicKey":public_key}}),
    )?;
    let mut byte = [0u8; 1];
    let read = timeout(Duration::from_secs(3), live.read(&mut byte)).await;
    ensure!(
        matches!(read, Ok(Err(_)) | Ok(Ok(0))),
        "revoked browser channel stayed live: {read:?}"
    );
    ensure!(
        matches!(
            timeout(Duration::from_secs(5), browser.open(Kind::Control)).await,
            Err(_) | Ok(Err(_))
        ),
        "revoked browser key reconnected"
    );
    browser.disconnect().await;
    let desktop = client("desktop-2.json", &desktop_key.private, &host_key.public)?;
    wait_desktop(&desktop).await?;

    drop(daemon);
    Ok(())
}
