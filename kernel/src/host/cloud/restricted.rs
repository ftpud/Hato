//! Restricted browser protocol. Rust owns the capability boundary; `cloud-control` owns response
//! shaping and application behavior. Browser plaintext is never bridged to the daemon socket.
use super::channel::Tunnel;
use anyhow::{anyhow, bail, Result};
use parking_lot::Mutex;
use serde::Deserialize;
use serde_json::{json, Value};
use snow::TransportState;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::Semaphore;
use tokio::time::timeout;

pub(super) const MAX_REQUEST_BYTES: usize = 64 * 1024;
pub(super) const MAX_RESPONSE_BYTES: usize = 1024 * 1024;
pub(super) const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
const REQUESTS_PER_MINUTE: f64 = 60.0;
const BURST: f64 = 10.0;
const MAX_CONCURRENT: usize = 4;

const METHODS: &[&str] = &[
    "host.info",
    "sessions.list",
    "sessions.view",
    "sessions.prompt",
    "sessions.cancel",
    "sessions.permission",
    "runs.list",
    "runs.view",
    "runs.cancel",
    "runs.answer",
    "runs.send",
    "runs.blockAction",
    "runs.blockOutput",
];

pub(crate) fn method_allowed(method: &str) -> bool {
    METHODS.contains(&method)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Request {
    id: String,
    method: String,
    #[serde(default)]
    params: Value,
}

struct RateState {
    tokens: f64,
    at: Instant,
    concurrent: Arc<Semaphore>,
}

#[derive(Default)]
pub(super) struct BrowserLimits(Mutex<HashMap<String, RateState>>);

struct Permit {
    _concurrent: tokio::sync::OwnedSemaphorePermit,
}

impl BrowserLimits {
    fn acquire(&self, fingerprint: &str) -> Option<Permit> {
        let mut states = self.0.lock();
        let now = Instant::now();
        let state = states
            .entry(fingerprint.to_string())
            .or_insert_with(|| RateState {
                tokens: BURST,
                at: now,
                concurrent: Arc::new(Semaphore::new(MAX_CONCURRENT)),
            });
        state.tokens =
            (state.tokens + (now - state.at).as_secs_f64() * REQUESTS_PER_MINUTE / 60.0).min(BURST);
        state.at = now;
        if state.tokens < 1.0 {
            return None;
        }
        let concurrent = state.concurrent.clone().try_acquire_owned().ok()?;
        state.tokens -= 1.0;
        Some(Permit {
            _concurrent: concurrent,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ControlDeny {
    Invalid(&'static str),
    ApprovalsDisabled,
}

/// Shared by the encrypted handler and the daemon's defense-in-depth check. The setting always
/// comes from the host store; neither caller may hardcode it.
pub(crate) fn validate_control(
    method: &str,
    params: &Value,
    allow_approvals: bool,
) -> Result<(), ControlDeny> {
    if !method_allowed(method) {
        return Err(ControlDeny::Invalid("request method is not allowed"));
    }
    if !params.is_object() {
        return Err(ControlDeny::Invalid("params must be an object"));
    }
    if method == "sessions.permission" {
        if !allow_approvals {
            return Err(ControlDeny::ApprovalsDisabled);
        }
        if !params
            .get("optionId")
            .and_then(Value::as_str)
            .is_some_and(|option| !option.is_empty())
            && !params.get("allow").and_then(Value::as_bool).is_some()
        {
            return Err(ControlDeny::Invalid(
                "permission requires optionId or allow",
            ));
        }
    }
    Ok(())
}

fn validate_request(request: &Request, allow_approvals: bool) -> Result<()> {
    if request.id.is_empty() || request.id.chars().count() > 64 {
        bail!("id must be 1..64 characters");
    }
    validate_control(&request.method, &request.params, allow_approvals).map_err(|deny| match deny {
        ControlDeny::Invalid(message) => anyhow!(message),
        ControlDeny::ApprovalsDisabled => anyhow!("web approvals are disabled on this host"),
    })
}

fn error(code: &str, message: impl Into<String>) -> Value {
    json!({"ok": false, "error": {"code": code, "message": message.into()}})
}

fn response(id: Value, result: Result<Value, String>) -> Value {
    match result {
        Ok(result) => json!({"id": id, "ok": true, "result": result}),
        Err(message) => {
            let code = message
                .split_once(':')
                .map(|(code, _)| code)
                .filter(|code| matches!(*code, "EPERM" | "EINVAL" | "ENOENT" | "EIO" | "ETIMEDOUT"))
                .map(str::to_string)
                .unwrap_or_else(|| "EREQUEST".into());
            let mut reply = error(&code, message);
            reply["id"] = id;
            reply
        }
    }
}

fn daemon(home: &Path, request: Value) -> Result<Value> {
    crate::daemon::client::request(home, &request)
}

async fn daemon_async(home: &Path, request: Value) -> Result<Value> {
    let home = home.to_path_buf();
    tokio::task::spawn_blocking(move || daemon(&home, request)).await?
}

fn audit(home: &Path, fingerprint: &str, method: &str, outcome: &str) {
    let _ = daemon(
        home,
        json!({ "op": "cloud.browser.record", "args": {
            "deviceFingerprint": fingerprint, "method": method, "outcome": outcome
        }}),
    );
}

async fn audit_async(home: PathBuf, fingerprint: String, method: String, outcome: String) {
    let _ =
        tokio::task::spawn_blocking(move || audit(&home, &fingerprint, &method, &outcome)).await;
}

/// Read the next newline-terminated request, keeping any bytes after it for the next call.
/// `None` is a clean encrypted EOF between requests.
async fn next_line(
    tunnel: &mut Tunnel,
    state: &mut TransportState,
    buffer: &mut Vec<u8>,
) -> Result<Option<Result<Vec<u8>, ()>>> {
    loop {
        if let Some(newline) = buffer.iter().position(|byte| *byte == b'\n') {
            let rest = buffer.split_off(newline + 1);
            let mut line = std::mem::replace(buffer, rest);
            line.truncate(newline);
            return Ok(Some(if line.len() > MAX_REQUEST_BYTES { Err(()) } else { Ok(line) }));
        }
        if buffer.len() > MAX_REQUEST_BYTES {
            // No newline within the limit: the stream cannot be resynchronised.
            return Ok(Some(Err(())));
        }
        match tunnel.read_record(state).await? {
            Some(mut record) => buffer.append(&mut record),
            None if buffer.is_empty() => return Ok(None),
            None => return Ok(Some(Err(()))),
        }
    }
}

/// One browser channel carries many requests. Each request is answered in order with one
/// newline-terminated JSON line; the channel stays open until the browser sends EOF, the
/// request stream becomes unreadable, or the key is revoked (the session closes the channel).
async fn run_requests(
    tunnel: &mut Tunnel,
    state: &mut TransportState,
    home: PathBuf,
    public_key: String,
    fingerprint: String,
    limits: Arc<BrowserLimits>,
) -> Result<()> {
    let mut buffer = Vec::new();
    loop {
        let Some(line) = next_line(tunnel, state, &mut buffer).await? else {
            tunnel.write_record(state, &[], true).await?;
            return Ok(());
        };
        let Ok(line) = line else {
            let reply = response(Value::Null, Err("request exceeds 64 KiB or has no newline".into()));
            audit_async(home.clone(), fingerprint.clone(), "invalid".into(), "error".into()).await;
            tunnel.write_record(state, &serialize_reply(reply)?, true).await?;
            return Ok(());
        };
        let request = serde_json::from_slice::<Request>(&line);
        let id = request.as_ref().map(|request| json!(request.id)).unwrap_or(Value::Null);
        let Some(_permit) = limits.acquire(&fingerprint) else {
            let reply = response(id, Err("request rate limit exceeded".into()));
            tunnel.write_record(state, &serialize_reply(reply)?, false).await?;
            audit_async(home.clone(), fingerprint.clone(), "invalid".into(), "rate_limited".into()).await;
            continue;
        };
        let (method, result) = match request {
            Ok(request) => {
                // Unknown method text is untrusted input, not audit metadata.
                let method = if method_allowed(&request.method) { request.method.clone() } else { "refused".into() };
                let work = dispatch_with_key(home.clone(), public_key.clone(), fingerprint.clone(), request);
                match timeout(REQUEST_TIMEOUT, work).await {
                    Ok(result) => (method, result),
                    Err(_) => ("timeout".into(), Err("ETIMEDOUT: request timed out".into())),
                }
            }
            Err(_) => ("invalid".into(), Err("invalid JSON request".into())),
        };
        let (bytes, ok) = serialize_response(id, result)?;
        let outcome = if ok { "ok" } else if method == "timeout" { "timeout" } else { "error" };
        audit_async(home.clone(), fingerprint.clone(), method, outcome.into()).await;
        tunnel.write_record(state, &bytes, false).await?;
    }
}

async fn dispatch_with_key(
    home: PathBuf,
    public_key: String,
    fingerprint: String,
    request: Request,
) -> Result<Value, String> {
    let setting = daemon_async(&home, json!({"op":"cloud.browser.setting","args":{}}))
        .await
        .map_err(|error| error.to_string())?;
    let allow_approvals = setting["allowApprovalsFromWeb"]
        .as_bool()
        .ok_or_else(|| "invalid host approval setting".to_string())?;
    validate_request(&request, allow_approvals).map_err(|error| error.to_string())?;
    if request.method == "host.info" {
        if !request.params.as_object().unwrap().is_empty() {
            return Err("host.info takes no params".into());
        }
        let hello = daemon_async(&home, json!({"op":"hello"}))
            .await
            .map_err(|error| error.to_string())?;
        let devices = daemon_async(&home, json!({"op":"cloud.browser.list","args":{}}))
            .await
            .map_err(|error| error.to_string())?;
        let device = devices["devices"]
            .as_array()
            .and_then(|devices| {
                devices
                    .iter()
                    .find(|device| device["fingerprint"] == fingerprint)
                    .cloned()
            })
            .ok_or_else(|| "browser approval was revoked".to_string())?;
        return Ok(json!({
            "host": {
                "id": hello["home"].as_str().and_then(|home| std::path::Path::new(home).file_name()).and_then(|name| name.to_str()).unwrap_or("hato-host"),
                "name": std::env::var_os("HOSTNAME").map(|name| name.to_string_lossy().chars().take(120).collect::<String>()).filter(|name| !name.trim().is_empty()).unwrap_or_else(|| "Hato host".into()),
                "version": hello["version"],
            },
            "settings": {"allowApprovalsFromWeb": devices["allowApprovalsFromWeb"]},
            "device": device,
        }));
    }
    daemon_async(
        &home,
        json!({ "op": "cloud.control", "args": {
            "method": request.method,
            "params": request.params,
            "publicKey": public_key,
            "deviceFingerprint": fingerprint,
        }}),
    )
    .await
    .map_err(|error| error.to_string())
}

fn serialize_reply(reply: Value) -> Result<Vec<u8>> {
    let mut bytes = serde_json::to_vec(&reply)?;
    if bytes.len() > MAX_RESPONSE_BYTES {
        bail!("Cloud response exceeds 1 MiB");
    }
    bytes.push(b'\n');
    Ok(bytes)
}

/// Serialize a module result once. Only an oversized result needs a second, small error encoding.
fn serialize_response(id: Value, result: Result<Value, String>) -> Result<(Vec<u8>, bool)> {
    let ok = result.is_ok();
    let mut bytes = serde_json::to_vec(&response(id.clone(), result))?;
    if bytes.len() > MAX_RESPONSE_BYTES {
        bytes = serde_json::to_vec(&response(
            id,
            Err("cloud-control response exceeds 1 MiB".into()),
        ))?;
        bytes.push(b'\n');
        return Ok((bytes, false));
    }
    bytes.push(b'\n');
    Ok((bytes, ok))
}

pub(super) async fn serve_browser(
    tunnel: &mut Tunnel,
    state: &mut TransportState,
    home: PathBuf,
    public_key: String,
    limits: Arc<BrowserLimits>,
) -> Result<()> {
    // The fingerprint is over decoded key bytes, not their hex text.
    let fingerprint = crate::util::sha256_hex(&hex::decode(&public_key)?);
    run_requests(tunnel, state, home, public_key, fingerprint, limits).await
}

pub(super) fn is_desktop_op(op: &str) -> bool {
    matches!(
        op,
        "cloud.browser.approve"
            | "cloud.browser.pending"
            | "cloud.browser.list"
            | "cloud.browser.revoke"
            | "cloud.browser.setting"
    )
}

pub(super) fn desktop_request(
    home: &Path,
    op: &str,
    args: Value,
    desktop_fingerprint: &str,
) -> Result<Value> {
    let mut args = args;
    if op == "cloud.browser.approve" {
        args["approvedBy"] = json!(format!("desktop:{desktop_fingerprint}"));
        super::ensure_browser_pending(home, &args)?;
    }
    daemon(home, json!({"op":op,"args":args}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn browser_allowlist_refuses_daemon_and_management_operations() {
        for method in [
            "exec",
            "fs.read",
            "modules.call",
            "policy.set",
            "cloud.browser.revoke",
            "sessions.unknown",
            "runs.start",
            "",
        ] {
            assert!(!method_allowed(method), "accepted {method}");
        }
        for method in METHODS {
            assert!(method_allowed(method), "refused {method}");
        }
    }

    #[test]
    fn request_envelope_is_strict() {
        let request: Request = serde_json::from_value(json!({
            "id":"one","method":"sessions.list","params":{}
        }))
        .unwrap();
        assert_eq!(request.method, "sessions.list");
        assert!(serde_json::from_value::<Request>(json!({
            "id":"one","method":"sessions.list","params":{},"op":"exec"
        }))
        .is_err());
        assert!(serde_json::from_value::<Request>(json!({
            "id":"one","method":"sessions.list"
        }))
        .is_ok());
    }

    #[test]
    fn approval_setting_off_refuses_permission_actions() {
        let request: Request = serde_json::from_value(json!({
            "id":"permission","method":"sessions.permission",
            "params":{"id":"session","permissionId":"permission","allow":true}
        }))
        .unwrap();
        assert!(validate_request(&request, true).is_ok());
        assert!(validate_request(&request, false).is_err());
        let read: Request = serde_json::from_value(json!({
            "id":"view","method":"sessions.view","params":{"id":"session"}
        }))
        .unwrap();
        assert!(validate_request(&read, false).is_ok());
    }

    #[test]
    fn oversized_module_results_are_refused_without_closing_silently() {
        let (bytes, ok) = serialize_response(
            json!("one"),
            Ok(json!({"text":"x".repeat(MAX_RESPONSE_BYTES)})),
        )
        .unwrap();
        assert!(!ok);
        let reply: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(reply["id"], "one");
        assert_eq!(reply["ok"], false);
        assert!(bytes.len() < MAX_RESPONSE_BYTES);
    }

    #[test]
    fn rate_limit_enforces_burst_and_concurrency() {
        let limits = BrowserLimits::default();
        let permits = (0..MAX_CONCURRENT)
            .map(|_| limits.acquire("device").expect("concurrency permit"))
            .collect::<Vec<_>>();
        assert!(limits.acquire("device").is_none());
        drop(permits);
        for _ in 0..(BURST as usize - MAX_CONCURRENT) {
            assert!(limits.acquire("device").is_some());
        }
        assert!(limits.acquire("device").is_none());
    }
}
