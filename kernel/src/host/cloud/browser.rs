//! Host-owned browser device approvals. The relay and Cloud never grant access to a host: only
//! this per-host allowlist does. The daemon owns the file so CLI, desktop and connector requests
//! all observe the same revocation immediately.
use anyhow::{anyhow, bail, Context, Result};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

const MAX_DEVICES: usize = 100;
const MAX_PENDING: usize = 100;
const PENDING_TTL: Duration = Duration::from_secs(15 * 60);
const MAX_AUDIT_BYTES: u64 = 1024 * 1024;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserDevice {
    pub public_key: String,
    pub fingerprint: String,
    pub name: String,
    pub approved_at: u64,
    pub approved_by: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PendingDevice {
    public_key: String,
    fingerprint: String,
    name: String,
    code: String,
    expires_at: u64,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct State {
    version: u8,
    allow_approvals_from_web: bool,
    devices: Vec<BrowserDevice>,
    pending: Vec<PendingDevice>,
    /// Tombstones prevent a revoked browser key from falling through to desktop authorization.
    revoked: Vec<String>,
    revision: u64,
}

impl Default for State {
    fn default() -> Self {
        Self {
            version: 1,
            allow_approvals_from_web: true,
            devices: Vec::new(),
            pending: Vec::new(),
            revoked: Vec::new(),
            revision: 0,
        }
    }
}

pub struct BrowserStore {
    home: PathBuf,
    state: Mutex<State>,
    audit_lock: Mutex<()>,
}

impl BrowserStore {
    pub fn new(home: &Path) -> Result<Self> {
        let directory = home.join("cloud");
        crate::daemon::secure_socket_dir(&directory, true)?;
        let store = Self {
            home: home.to_path_buf(),
            state: Mutex::new(State::default()),
            audit_lock: Mutex::new(()),
        };
        let path = store.path();
        match OpenOptions::new().read(true).open(&path) {
            Ok(mut file) => {
                let metadata = file.metadata()?;
                if !metadata.is_file() || metadata.len() > 256 * 1024 {
                    bail!("browser device config must be a regular file of at most 256 KiB");
                }
                #[cfg(unix)]
                {
                    use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
                    if metadata.uid() != unsafe { libc::geteuid() } || metadata.mode() & 0o077 != 0
                    {
                        bail!("browser device config must be private to the current user");
                    }
                    // Re-open without following a replacement symlink between validation and read.
                    drop(file);
                    file = OpenOptions::new()
                        .read(true)
                        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
                        .open(&path)?;
                }
                let mut bytes = Vec::new();
                file.take(256 * 1024 + 1).read_to_end(&mut bytes)?;
                if bytes.len() > 256 * 1024 {
                    bail!("browser device config is too large");
                }
                let state: State =
                    serde_json::from_slice(&bytes).context("invalid browser device config")?;
                if state.version != 1 {
                    bail!("unsupported browser device config version");
                }
                state.validate()?;
                *store.state.lock() = state;
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error).context("open browser device config"),
        }
        Ok(store)
    }

    fn path(&self) -> PathBuf {
        self.home.join("cloud/browser-devices.json")
    }

    fn audit_path(&self) -> PathBuf {
        self.home.join("data/logs/cloud-browser-audit.jsonl")
    }

    fn save(state: &State, path: &Path) -> Result<()> {
        let directory = path
            .parent()
            .ok_or_else(|| anyhow!("missing config directory"))?;
        let mut temporary = tempfile::Builder::new()
            .prefix(".browser-devices-")
            .tempfile_in(directory)?;
        serde_json::to_writer_pretty(temporary.as_file_mut(), state)?;
        temporary.as_file().sync_all()?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            temporary
                .as_file()
                .set_permissions(std::fs::Permissions::from_mode(0o600))?;
        }
        temporary.persist(path)?;
        File::open(directory)?.sync_all()?;
        Ok(())
    }

    /// Used by the connector's revocation watcher. No request payloads are returned.
    pub fn check(&self, keys: &[String]) -> Result<Value> {
        let mut state = self.state.lock();
        state
            .pending
            .retain(|pending| pending.expires_at > crate::util::now_ms());
        let authorized = keys
            .iter()
            .filter(|key| {
                state
                    .devices
                    .iter()
                    .any(|device| &device.public_key == *key || &device.fingerprint == *key)
            })
            .cloned()
            .collect::<Vec<_>>();
        Ok(json!({
            "revision": state.revision,
            "allowApprovalsFromWeb": state.allow_approvals_from_web,
            "authorized": authorized,
        }))
    }

    pub fn setting(&self) -> bool {
        self.state.lock().allow_approvals_from_web
    }

    pub fn is_approved(&self, identity: &str) -> bool {
        let state = self.state.lock();
        state
            .devices
            .iter()
            .any(|device| device.public_key == identity || device.fingerprint == identity)
    }

    pub fn authorization(&self, identity: &str) -> Value {
        let state = self.state.lock();
        let approved = state
            .devices
            .iter()
            .any(|device| device.public_key == identity || device.fingerprint == identity);
        let revoked = state.revoked.iter().any(|key| {
            key == identity || fingerprint(key).is_ok_and(|fingerprint| fingerprint == identity)
        });
        json!({"authorized":approved,"revoked":revoked})
    }

    pub fn list(&self) -> Result<Value> {
        let mut state = self.state.lock();
        state
            .pending
            .retain(|pending| pending.expires_at > crate::util::now_ms());
        Ok(json!({
            "allowApprovalsFromWeb": state.allow_approvals_from_web,
            "devices": state.devices,
            "pending": state.pending,
            "revision": state.revision,
        }))
    }

    pub fn stage(&self, args: &Value) -> Result<Value> {
        let key = parse_key(
            args.get("publicKey")
                .and_then(Value::as_str)
                .ok_or_else(|| anyhow!("missing publicKey"))?,
        )?;
        let code = normalize_code(
            args.get("code")
                .and_then(Value::as_str)
                .ok_or_else(|| anyhow!("missing code"))?,
        )?;
        let name = clean_name(
            args.get("name")
                .and_then(Value::as_str)
                .unwrap_or("Browser"),
        )?;
        let fingerprint = fingerprint(&key)?;
        let mut state = self.state.lock();
        if state.devices.iter().any(|device| device.public_key == key) {
            bail!("browser key is already approved");
        }
        if state
            .pending
            .iter()
            .any(|pending| pending.code == code && pending.public_key != key)
        {
            bail!("approval code is already pending for another key");
        }
        state.pending.retain(|pending| {
            pending.public_key != key
                && pending.code != code
                && pending.expires_at > crate::util::now_ms()
        });
        if state.pending.len() >= MAX_PENDING {
            bail!("too many pending browser devices");
        }
        state.pending.push(PendingDevice {
            public_key: key,
            fingerprint,
            name,
            code,
            expires_at: crate::util::now_ms() + PENDING_TTL.as_millis() as u64,
        });
        state.revision = state.revision.saturating_add(1);
        Self::save(&state, &self.path())?;
        Ok(json!({"pending": state.pending.len()}))
    }

    pub fn approve(&self, args: &Value) -> Result<Value> {
        let code = normalize_code(
            args.get("code")
                .and_then(Value::as_str)
                .ok_or_else(|| anyhow!("missing code"))?,
        )?;
        let supplied_key = args
            .get("publicKey")
            .and_then(Value::as_str)
            .map(parse_key)
            .transpose()?;
        let approved_by = clean_actor(
            args.get("approvedBy")
                .and_then(Value::as_str)
                .unwrap_or("cli"),
        )?;
        let mut state = self.state.lock();
        let pending = state
            .pending
            .iter()
            .find(|pending| pending.code == code && pending.expires_at > crate::util::now_ms())
            .cloned();
        let pending = pending.ok_or_else(|| {
            anyhow!("unknown or expired approval code; stage or resolve the browser first")
        })?;
        if supplied_key
            .as_deref()
            .is_some_and(|key| key != pending.public_key)
        {
            bail!("approval code belongs to another browser key");
        }
        let key = pending.public_key;
        let name = pending.name;
        let fingerprint = fingerprint(&key)?;
        if state.devices.len() >= MAX_DEVICES
            && !state.devices.iter().any(|device| device.public_key == key)
        {
            bail!("browser device limit reached");
        }
        state.devices.retain(|device| device.public_key != key);
        state.revoked.retain(|revoked| revoked != &key);
        state
            .pending
            .retain(|pending| pending.code != code && pending.public_key != key);
        let device = BrowserDevice {
            public_key: key,
            fingerprint: fingerprint.clone(),
            name,
            approved_at: crate::util::now_ms(),
            approved_by: approved_by.clone(),
        };
        state.devices.push(device.clone());
        state.revision = state.revision.saturating_add(1);
        Self::save(&state, &self.path())?;
        drop(state);
        self.record(&fingerprint, "browser.approve", "ok", Some(&approved_by))?;
        Ok(json!(device))
    }

    pub fn revoke(&self, args: &Value) -> Result<Value> {
        let identity = args
            .get("publicKey")
            .or_else(|| args.get("fingerprint"))
            .and_then(Value::as_str)
            .ok_or_else(|| anyhow!("missing publicKey or fingerprint"))?;
        let identity = if identity.len() == 64 && identity.bytes().all(|b| b.is_ascii_hexdigit()) {
            identity.to_ascii_lowercase()
        } else {
            identity.to_string()
        };
        let mut state = self.state.lock();
        let key = state
            .devices
            .iter()
            .find(|device| device.public_key == identity || device.fingerprint == identity)
            .map(|device| device.public_key.clone())
            .ok_or_else(|| anyhow!("browser device is not approved"))?;
        let revoked_fingerprint = fingerprint(&key)?;
        state
            .devices
            .retain(|device| device.public_key != identity && device.fingerprint != identity);
        if !state.revoked.contains(&key) {
            state.revoked.push(key);
        }
        state
            .pending
            .retain(|pending| pending.public_key != identity && pending.fingerprint != identity);
        state.revision = state.revision.saturating_add(1);
        Self::save(&state, &self.path())?;
        drop(state);
        // The audit log names devices by fingerprint, never by raw public key.
        self.record(&revoked_fingerprint, "browser.revoke", "ok", None)?;
        Ok(json!({"revoked": identity}))
    }

    pub fn set_setting(&self, args: &Value) -> Result<Value> {
        let enabled = args
            .get("allowApprovalsFromWeb")
            .and_then(Value::as_bool)
            .ok_or_else(|| anyhow!("allowApprovalsFromWeb must be a boolean"))?;
        let mut state = self.state.lock();
        state.allow_approvals_from_web = enabled;
        state.revision = state.revision.saturating_add(1);
        Self::save(&state, &self.path())?;
        Ok(json!({"allowApprovalsFromWeb": enabled}))
    }

    /// Append metadata only. Callers must never pass request params, prompts or module results.
    pub fn record(
        &self,
        fingerprint: &str,
        method: &str,
        outcome: &str,
        actor: Option<&str>,
    ) -> Result<()> {
        let _audit = self.audit_lock.lock();
        let path = self.audit_path();
        if let Some(directory) = path.parent() {
            std::fs::create_dir_all(directory)?;
        }
        let metadata = std::fs::metadata(&path);
        if metadata
            .as_ref()
            .is_ok_and(|metadata| metadata.len() > MAX_AUDIT_BYTES)
        {
            let _ = std::fs::rename(&path, path.with_extension("jsonl.1"));
        }
        let mut options = OpenOptions::new();
        options.create(true).append(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600).custom_flags(libc::O_NOFOLLOW);
        }
        let mut file = options.open(path)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
        }
        let method = method.chars().take(80).collect::<String>();
        let outcome = outcome.chars().take(24).collect::<String>();
        let mut entry = json!({
            "at": crate::util::now_iso(),
            "deviceFingerprint": fingerprint,
            "method": method,
            "outcome": outcome,
        });
        if let Some(actor) = actor {
            entry["actor"] = json!(actor.chars().take(120).collect::<String>());
        }
        writeln!(file, "{entry}")?;
        file.flush()?;
        Ok(())
    }

    pub fn audit(&self, limit: usize) -> Result<Value> {
        let _audit = self.audit_lock.lock();
        let limit = limit.clamp(1, 200);
        let path = self.audit_path();
        let Ok(mut file) = File::open(&path) else {
            return Ok(json!({"entries": []}));
        };
        let size = file.metadata()?.len();
        let start = size.saturating_sub(MAX_AUDIT_BYTES);
        file.seek(SeekFrom::Start(start))?;
        let mut bytes = Vec::new();
        file.take(MAX_AUDIT_BYTES).read_to_end(&mut bytes)?;
        if start != 0 {
            if let Some(newline) = bytes.iter().position(|byte| *byte == b'\n') {
                bytes.drain(..=newline);
            }
        }
        let mut entries = bytes
            .split(|byte| *byte == b'\n')
            .filter(|line| !line.is_empty())
            .filter_map(|line| serde_json::from_slice::<Value>(line).ok())
            .collect::<Vec<_>>();
        if entries.len() > limit {
            entries.drain(..entries.len() - limit);
        }
        entries.reverse();
        Ok(json!({"entries": entries}))
    }
}

impl State {
    fn validate(&self) -> Result<()> {
        if self.devices.len() > MAX_DEVICES || self.pending.len() > MAX_PENDING {
            bail!("too many browser devices in config");
        }
        let mut keys = std::collections::HashSet::new();
        let mut codes = std::collections::HashSet::new();
        for device in &self.devices {
            let key = parse_key(&device.public_key)?;
            if !keys.insert(key.clone())
                || device.fingerprint != fingerprint(&key)?
                || clean_name(&device.name).is_err()
                || clean_actor(&device.approved_by).is_err()
            {
                bail!("invalid or duplicate browser device in config");
            }
        }
        for revoked in &self.revoked {
            let key = parse_key(revoked)?;
            if keys.contains(&key) {
                bail!("revoked browser key is also active in config");
            }
        }
        for pending in &self.pending {
            let key = parse_key(&pending.public_key)?;
            let code = normalize_code(&pending.code)?;
            if !keys.insert(key.clone())
                || !codes.insert(code)
                || pending.fingerprint != fingerprint(&key)?
                || clean_name(&pending.name).is_err()
            {
                bail!("invalid or duplicate pending browser device in config");
            }
        }
        Ok(())
    }
}

fn fingerprint(key: &str) -> Result<String> {
    Ok(crate::util::sha256_hex(&hex::decode(key)?))
}

pub fn parse_key(value: &str) -> Result<String> {
    if value.len() != 64 || !value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        bail!("browser publicKey must be 32 bytes of hex");
    }
    let value = value.to_ascii_lowercase();
    if value == "0".repeat(64) {
        bail!("browser publicKey is missing");
    }
    Ok(value)
}

pub fn normalize_code(value: &str) -> Result<String> {
    let value = value.trim().to_ascii_uppercase();
    if value.len() != 9
        || value.as_bytes()[4] != b'-'
        || !value
            .bytes()
            .enumerate()
            .all(|(index, byte)| index == 4 || byte.is_ascii_uppercase() || byte.is_ascii_digit())
    {
        bail!("approval code must look like ABCD-EFGH");
    }
    Ok(value)
}

fn clean_name(value: &str) -> Result<String> {
    let value = value.trim();
    if value.is_empty() || value.chars().count() > 80 || value.chars().any(char::is_control) {
        bail!("browser name must be 1..80 printable characters");
    }
    Ok(value.to_string())
}

fn clean_actor(value: &str) -> Result<String> {
    let value = value.trim();
    if value.is_empty() || value.chars().count() > 120 || value.chars().any(char::is_control) {
        bail!("invalid approval actor");
    }
    Ok(value.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn approval_revoke_and_setting_survive_reload() -> Result<()> {
        let home = tempfile::tempdir()?;
        let key = "11".repeat(32);
        let store = BrowserStore::new(home.path())?;
        assert!(store.setting());
        assert!(store.list()?["devices"].as_array().unwrap().is_empty());
        store.stage(&json!({"publicKey":key,"name":"Pixel","code":"ABCD-EFGH"}))?;
        let device = store.approve(&json!({"code":"abcd-efgh","approvedBy":"cli"}))?;
        assert_eq!(device["fingerprint"], fingerprint(&key)?);
        assert!(BrowserStore::new(home.path())?.list()?["devices"]
            .as_array()
            .unwrap()
            .iter()
            .any(|device| device["publicKey"] == key));
        store.set_setting(&json!({"allowApprovalsFromWeb":false}))?;
        assert!(!BrowserStore::new(home.path())?.setting());
        store.revoke(&json!({"fingerprint":device["fingerprint"]}))?;
        let reloaded = BrowserStore::new(home.path())?;
        assert!(reloaded.list()?["devices"].as_array().unwrap().is_empty());
        assert_eq!(reloaded.authorization(&key)["revoked"], true);
        assert_eq!(
            reloaded.authorization(&"44".repeat(32))["authorized"],
            false
        );
        assert!(reloaded.approve(&json!({"code":"ABCD-EFGH"})).is_err());
        Ok(())
    }

    #[test]
    fn approval_requires_a_matching_key_and_valid_code() -> Result<()> {
        let home = tempfile::tempdir()?;
        let store = BrowserStore::new(home.path())?;
        let key = "22".repeat(32);
        assert!(store
            .approve(&json!({"code":"ABCD-EFGH","publicKey":key}))
            .is_err());
        store.stage(&json!({"publicKey":key,"code":"ABCD-EFGH"}))?;
        assert!(store
            .approve(&json!({"code":"ABCD-EFGH","publicKey":"33".repeat(32)}))
            .is_err());
        assert!(store.approve(&json!({"code":"bad"})).is_err());
        store.state.lock().pending[0].expires_at = 0;
        assert!(store.approve(&json!({"code":"ABCD-EFGH"})).is_err());
        assert!(store.list()?["devices"].as_array().unwrap().is_empty());
        assert!(store
            .stage(&json!({"publicKey":"00".repeat(32),"code":"IJKL-MNOP"}))
            .is_err());
        Ok(())
    }

    #[test]
    fn revocation_tombstones_do_not_fail_open_after_many_revocations() -> Result<()> {
        let home = tempfile::tempdir()?;
        let store = BrowserStore::new(home.path())?;
        let key = format!("{:064x}", 1001);
        let fingerprint = fingerprint(&key)?;
        {
            let mut state = store.state.lock();
            state.revoked = (1..=1000).map(|value| format!("{value:064x}")).collect();
            state.devices.push(BrowserDevice {
                public_key: key.clone(),
                fingerprint: fingerprint.clone(),
                name: "Old browser".into(),
                approved_at: 1,
                approved_by: "test".into(),
            });
        }
        store.revoke(&json!({"publicKey":key}))?;
        assert_eq!(store.state.lock().revoked.len(), 1001);
        assert_eq!(store.authorization(&fingerprint)["revoked"], true);
        Ok(())
    }

    #[test]
    fn audit_contains_metadata_not_request_payloads() -> Result<()> {
        let home = tempfile::tempdir()?;
        let store = BrowserStore::new(home.path())?;
        store.record(&"ab".repeat(32), "sessions.prompt", "ok", None)?;
        let text = std::fs::read_to_string(store.audit_path())?;
        assert!(text.contains("sessions.prompt"));
        assert!(!text.contains("params"));
        assert_eq!(store.audit(10)?["entries"].as_array().unwrap().len(), 1);
        Ok(())
    }
}
