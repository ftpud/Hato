use super::wire::{Frame, CHUNK, DATA, WINDOW};
use super::{restricted, Config};
use anyhow::{anyhow, bail, Context as AnyhowContext, Result};
use parking_lot::Mutex;
use snow::TransportState;
use std::io;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, DuplexStream, ReadBuf};
use serde_json::{json, Value};
use tokio::sync::{mpsc, Semaphore};
use tokio_tungstenite::tungstenite::Bytes;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PeerKind {
    Desktop,
    Browser,
}

pub struct Channel {
    pub(super) pipe: DuplexStream,
    pub(super) failure: Arc<Mutex<Option<&'static str>>>,
    pub(super) _lifetime: tokio::sync::oneshot::Sender<()>,
}

impl AsyncRead for Channel {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let before = buf.filled().len();
        let capacity = buf.remaining();
        match Pin::new(&mut self.pipe).poll_read(cx, buf) {
            Poll::Ready(Ok(())) if before == buf.filled().len() && capacity > 0 => {
                match *self.failure.lock() {
                    Some(error) => {
                        Poll::Ready(Err(io::Error::new(io::ErrorKind::ConnectionAborted, error)))
                    }
                    None => Poll::Ready(Ok(())),
                }
            }
            result => result,
        }
    }
}

impl AsyncWrite for Channel {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        data: &[u8],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.pipe).poll_write(cx, data)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.pipe).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.pipe).poll_shutdown(cx)
    }
}

pub(super) struct Tunnel {
    pub id: u32,
    pub inbox: mpsc::Receiver<Bytes>,
    pub credit: Arc<Semaphore>,
    pub commands: mpsc::Sender<super::Command>,
}

impl Tunnel {
    async fn send(&self, op: u8, payload: Bytes) -> Result<()> {
        self.commands
            .send(super::Command::Frame(Frame {
                op,
                id: self.id,
                payload,
            }))
            .await?;
        Ok(())
    }

    async fn data(&self, payload: Bytes) -> Result<()> {
        self.credit.acquire().await?.forget();
        self.send(DATA, payload).await
    }

    async fn read_handshake(&mut self, state: &mut snow::HandshakeState) -> Result<()> {
        let bytes = self
            .inbox
            .recv()
            .await
            .ok_or_else(|| anyhow!("Cloud handshake channel closed"))?;
        if state.read_message(&bytes, &mut [])? != 0 {
            bail!("unexpected Noise handshake payload");
        }
        self.send(super::wire::CREDIT, Bytes::from_static(&[1]))
            .await
    }

    async fn write_handshake(&self, state: &mut snow::HandshakeState) -> Result<()> {
        let mut bytes = vec![0; 128];
        let len = state.write_message(&[], &mut bytes)?;
        bytes.truncate(len);
        self.data(bytes.into()).await
    }

    pub async fn authenticate(
        &mut self,
        config: &Arc<Config>,
        initiator: bool,
    ) -> Result<(TransportState, Vec<u8>, PeerKind)> {
        let mut state = config.keys.handshake(initiator)?;
        if initiator {
            self.write_handshake(&mut state).await?;
            self.read_handshake(&mut state).await?;
            if state.get_remote_static() != config.keys.peer() {
                bail!("Noise host key does not match the configured pin");
            }
            let peer = state
                .get_remote_static()
                .ok_or_else(|| anyhow!("Noise host key missing"))?
                .to_vec();
            Ok((state.into_transport_mode()?, peer, PeerKind::Desktop))
        } else {
            self.read_handshake(&mut state).await?;
            let peer = state
                .get_remote_static()
                .ok_or_else(|| anyhow!("Noise peer key missing"))?
                .to_vec();
            // Browser approval wins if a key is ever present in both sets: it must not inherit
            // the raw daemon bridge. A pinned desktop key needs no daemon round trip.
            let kind = if config.keys.peer() == Some(peer.as_slice()) {
                PeerKind::Desktop
            } else {
                match config.authorize_browser(&peer).await? {
                    super::BrowserAuthorization::Approved => PeerKind::Browser,
                    super::BrowserAuthorization::Revoked => {
                        bail!("Noise browser key has been revoked")
                    }
                    super::BrowserAuthorization::Unknown => {
                        if config.authorize_desktop(&peer).await? {
                            PeerKind::Desktop
                        } else {
                            bail!("Noise peer key is not authorized")
                        }
                    }
                }
            };
            if kind == PeerKind::Browser {
                // Register before the responder handshake lets the client use the channel.
                self.commands
                    .send(super::Command::Authenticated(self.id, hex::encode(&peer)))
                    .await?;
            }
            self.write_handshake(&mut state).await?;
            Ok((state.into_transport_mode()?, peer, kind))
        }
    }

    pub(super) async fn read_record(&mut self, state: &mut TransportState) -> Result<Option<Vec<u8>>> {
        let bytes = self
            .inbox
            .recv()
            .await
            .ok_or_else(|| anyhow!("Cloud channel closed before authenticated EOF"))?;
        let mut plain = vec![0; super::wire::MAX_DATA];
        let len = state.read_message(&bytes, &mut plain)?;
        match &plain[..len] {
            [0] => {
                self.send(super::wire::CREDIT, Bytes::from_static(&[1])).await?;
                Ok(None)
            }
            [1, data @ ..] if !data.is_empty() => {
                self.send(super::wire::CREDIT, Bytes::from_static(&[1])).await?;
                Ok(Some(data.to_vec()))
            }
            _ => bail!("invalid encrypted Cloud record"),
        }
    }

    pub(super) async fn read_line(
        &mut self,
        state: &mut TransportState,
        limit: usize,
    ) -> Result<Option<(Vec<u8>, Vec<u8>)>> {
        let mut line = Vec::new();
        while let Some(mut record) = self.read_record(state).await? {
            line.append(&mut record);
            if line.len() > limit {
                bail!("Cloud request exceeds the size limit");
            }
            if let Some(newline) = line.iter().position(|byte| *byte == b'\n') {
                let remainder = line.split_off(newline + 1);
                line.truncate(newline);
                return Ok(Some((line, remainder)));
            }
        }
        if line.is_empty() {
            Ok(None)
        } else {
            bail!("Cloud request has no newline")
        }
    }

    pub(super) async fn write_record(
        &mut self,
        state: &mut TransportState,
        plaintext: &[u8],
        eof: bool,
    ) -> Result<()> {
        for chunk in plaintext.chunks(CHUNK) {
            self.write_single_record(state, chunk, false).await?;
        }
        if eof {
            self.write_single_record(state, &[], true).await?;
        }
        Ok(())
    }

    async fn write_single_record(
        &mut self,
        state: &mut TransportState,
        plaintext: &[u8],
        eof: bool,
    ) -> Result<()> {
        let mut plain = Vec::with_capacity(plaintext.len() + 1);
        plain.push(u8::from(!eof));
        plain.extend_from_slice(plaintext);
        let mut cipher = vec![0; super::wire::MAX_DATA];
        let len = state.write_message(&plain, &mut cipher)?;
        self.credit.acquire().await?.forget();
        self.send(DATA, Bytes::copy_from_slice(&cipher[..len])).await
    }

    /// Incoming desktop channels are the normal remote-daemon path. Only the host-owned browser
    /// management namespace is intercepted; every other line is bridged unchanged.
    pub(super) async fn serve_incoming_desktop(
        &mut self,
        mut state: TransportState,
        peer: &[u8],
        home: PathBuf,
    ) -> Result<()> {
        let line = self
            .read_line(&mut state, crate::daemon::MAX_FRAME)
            .await?;
        let Some((line, remainder)) = line else {
            bail!("desktop closed before sending a request");
        };
        let request: Value = serde_json::from_slice(&line).unwrap_or(Value::Null);
        let op = request.get("op").and_then(Value::as_str).unwrap_or("");
        if restricted::is_desktop_op(op) {
            if !remainder.is_empty() {
                bail!("multiple requests on one Cloud channel");
            }
            let fingerprint = crate::util::sha256_hex(peer);
            let result = restricted::desktop_request(
                &home,
                op,
                request.get("args").cloned().unwrap_or_else(|| json!({})),
                &fingerprint,
            );
            let output = match result {
                Ok(value) => json!({"ok":true,"value":value}),
                Err(error) => json!({"ok":false,"error":{"code":"EREQUEST","message":format!("{error:#}")}}),
            };
            let mut bytes = serde_json::to_vec(&output)?;
            bytes.push(b'\n');
            self.write_record(&mut state, &bytes, true).await?;
            return Ok(());
        }
        #[cfg(unix)]
        {
            let path = crate::daemon::socket_path(&home);
            let parent = path.parent().context("missing daemon socket directory")?;
            crate::daemon::secure_socket_dir(parent, false)?;
            let mut socket = tokio::net::UnixStream::connect(path).await?;
            if socket.peer_cred()?.uid() != unsafe { libc::geteuid() } {
                bail!("daemon socket belongs to another user");
            }
            let mut bytes = line;
            bytes.push(b'\n');
            bytes.extend(remainder);
            socket.write_all(&bytes).await?;
            self.bridge(&mut socket, state).await
        }
        #[cfg(not(unix))]
        {
            let _ = (state, home);
            bail!("the daemon connector requires Unix")
        }
    }

    pub async fn bridge<T: AsyncRead + AsyncWrite + Unpin>(
        &mut self,
        stream: &mut T,
        state: TransportState,
    ) -> Result<()> {
        let (mut input, mut output) = tokio::io::split(stream);
        let state = Mutex::new(state);
        let tx = self.commands.clone();
        let id = self.id;
        let send = async {
            let mut plain = vec![0; CHUNK + 1];
            let mut cipher = vec![0; super::wire::MAX_DATA];
            loop {
                let permit = self.credit.acquire().await?;
                let n = input.read(&mut plain[1..]).await?;
                plain[0] = u8::from(n > 0);
                let len = state.lock().write_message(&plain[..=n], &mut cipher)?;
                permit.forget();
                tx.send(super::Command::Frame(Frame {
                    op: DATA,
                    id,
                    payload: Bytes::copy_from_slice(&cipher[..len]),
                }))
                .await?;
                if n == 0 {
                    return Ok::<_, anyhow::Error>(());
                }
            }
        };
        let receive = async {
            let mut plain = vec![0; super::wire::MAX_DATA];
            while let Some(bytes) = self.inbox.recv().await {
                let len = state.lock().read_message(&bytes, &mut plain)?;
                match &plain[..len] {
                    [0] => {
                        output.shutdown().await?;
                        tx.send(super::Command::Frame(Frame::control(
                            super::wire::CREDIT,
                            id,
                            1,
                        )))
                        .await?;
                        return Ok::<_, anyhow::Error>(());
                    }
                    [1, data @ ..] if !data.is_empty() => output.write_all(data).await?,
                    _ => bail!("invalid encrypted Cloud record"),
                }
                tx.send(super::Command::Frame(Frame::control(
                    super::wire::CREDIT,
                    id,
                    1,
                )))
                .await?;
            }
            bail!("Cloud channel closed before authenticated EOF")
        };
        tokio::try_join!(send, receive)?;
        Ok(())
    }
}

pub(super) fn inbox() -> (mpsc::Sender<Bytes>, mpsc::Receiver<Bytes>) {
    mpsc::channel(WINDOW)
}
