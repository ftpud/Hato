//! Capability grants.
//!
//! * Install-time grants: the first-party grant registry (`grants/first-party.json`) is compiled into
//!   the kernel binary, so no module (or agent with a shell) can widen it at runtime. Additional
//!   capabilities requested by a changed manifest need a trusted native approval and are recorded in
//!   the kernel-owned `approved-grants.json` in the protected data dir.
//! * Effective capabilities of a generation = manifest request ∩ (install grant ∪ approved extras).
//! * Scope grants: runtime, resource-specific grants (a local root, a verified remote root, the module
//!   source tree, the build tool) handed out as opaque handles and checked on every operation.
use crate::util::{HResult, HostError};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;

pub const FIRST_PARTY_GRANTS: &str = include_str!("../../grants/first-party.json");

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct InstallGrant {
    pub kind: String,
    pub capabilities: Vec<String>,
    #[serde(default)]
    pub calls: Vec<String>,
    /// Callee-side grants preinstalled for first-party modules (see `Manifest::callable_by`).
    #[serde(rename = "callableBy", default)]
    pub callable_by: BTreeMap<String, Vec<String>>,
}

#[derive(Debug, Clone, Deserialize)]
struct GrantFile {
    #[serde(rename = "schemaVersion")]
    schema_version: u32,
    modules: HashMap<String, InstallGrant>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct Manifest {
    #[serde(rename = "schemaVersion")]
    pub schema_version: u32,
    pub id: String,
    pub kind: String,
    pub entry: String,
    /// Marketplace-only sources are built/exported but never auto-discovered as built-ins.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub distribution: String,
    #[serde(rename = "moduleApiVersion")]
    pub module_api_version: u32,
    #[serde(default)]
    pub dependencies: Vec<String>,
    #[serde(default)]
    pub capabilities: Vec<String>,
    #[serde(rename = "stateVersion", default)]
    pub state_version: u32,
    #[serde(default)]
    pub description: String,
    /// Human-readable plugin name (defaults to the id).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Contracts this plugin implements (e.g. "shell.root", "ai.chat"). Opaque strings to the kernel.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub provides: Vec<String>,
    /// Contracts this plugin needs some enabled plugin to provide.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub requires: Vec<String>,
    /// Modules this plugin wants to RPC. For non-first-party plugins every entry needs approval.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub calls: Vec<String>,
    /// Where the plugin may run: "ui" (always the local window process), "workspace" (the machine
    /// that holds the workspace, e.g. a remote hatod) or "either".
    #[serde(rename = "runsOn", default, skip_serializing_if = "String::is_empty")]
    pub runs_on: String,
    /// Callee-side opt-in: modules that may call this plugin without listing it in their own `calls`,
    /// each limited to methods starting with one of the given prefixes (e.g.
    /// `{"workflow-runner": ["workflowBlock."]}`). Needs approval as `callable:<caller>`.
    #[serde(rename = "callableBy", default, skip_serializing_if = "BTreeMap::is_empty")]
    pub callable_by: BTreeMap<String, Vec<String>>,
    /// Free-form, module-interpreted contributions (panels, bar items, settings...). The kernel only
    /// forwards this data; it never interprets it.
    #[serde(default, skip_serializing_if = "Value::is_null")]
    pub contributes: Value,
    /// Opaque manifest metadata retained for module-owned package/version presentation.
    #[serde(flatten)]
    pub metadata: std::collections::BTreeMap<String, Value>,
}

impl Manifest {
    pub fn display_name(&self) -> String { if self.name.is_empty() { self.id.clone() } else { self.name.clone() } }

    /// `platforms.<os>` (`std::env::consts::OS` naming): `{status: supported|untested|unsupported, note?}`.
    /// Returns why the plugin cannot run on `os`, when it declares that OS unsupported. Other
    /// statuses and undeclared OSes run; presentation of them belongs to modules.
    pub fn unsupported_on(&self, os: &str) -> Option<String> {
        let entry = self.metadata.get("platforms")?.get(os)?;
        if entry.get("status")?.as_str()? != "unsupported" { return None; }
        let note = entry.get("note").and_then(|n| n.as_str()).filter(|n| !n.is_empty());
        Some(format!("{} does not support {os}{}", self.display_name(), note.map(|n| format!(": {n}")).unwrap_or_default()))
    }

    /// Effective placement: explicit `runsOn`, else UI modules are local-only and services may run anywhere.
    pub fn placement(&self) -> &str {
        match self.runs_on.as_str() {
            "ui" | "workspace" | "either" => self.runs_on.as_str(),
            _ if self.kind == "ui" => "ui",
            _ => "either",
        }
    }

    pub fn validate(&self) -> HResult<()> {
        if self.schema_version != 1 && self.schema_version != 2 {
            return Err(HostError::invalid(format!("unsupported manifest schemaVersion {}", self.schema_version)));
        }
        if !self.distribution.is_empty() && !matches!(self.distribution.as_str(), "builtin" | "marketplace") {
            return Err(HostError::invalid(format!("invalid distribution {:?}", self.distribution)));
        }
        if !self.runs_on.is_empty() && !matches!(self.runs_on.as_str(), "ui" | "workspace" | "either") {
            return Err(HostError::invalid(format!("invalid runsOn {:?}", self.runs_on)));
        }
        if self.kind == "ui" && self.runs_on == "workspace" {
            return Err(HostError::invalid("UI modules cannot run on the workspace machine"));
        }
        if let Some(platforms) = self.metadata.get("platforms") {
            let map = platforms.as_object().ok_or_else(|| HostError::invalid("platforms must be an object"))?;
            for (os, entry) in map {
                let status = entry.get("status").and_then(|s| s.as_str());
                if !matches!(os.as_str(), "windows" | "macos" | "linux") || !matches!(status, Some("supported" | "untested" | "unsupported")) {
                    return Err(HostError::invalid(format!("invalid platforms entry {os:?}")));
                }
            }
        }
        for c in self.provides.iter().chain(&self.requires) {
            if c.is_empty() || c.len() > 80 || !c.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-:".contains(&b)) {
                return Err(HostError::invalid(format!("invalid contract name {c:?}")));
            }
        }
        for c in &self.calls {
            if !valid_module_id(c) {
                return Err(HostError::invalid(format!("invalid call target {c:?}")));
            }
        }
        if self.callable_by.len() > 16 {
            return Err(HostError::invalid("callableBy is limited to 16 callers"));
        }
        for (caller, prefixes) in &self.callable_by {
            if !valid_module_id(caller) || caller == &self.id {
                return Err(HostError::invalid(format!("invalid callableBy caller {caller:?}")));
            }
            if prefixes.is_empty() || prefixes.len() > 16 || prefixes.iter().any(|p| !valid_method_prefix(p)) {
                return Err(HostError::invalid(format!("callableBy.{caller} needs 1–16 method prefixes ending in '.'")));
            }
        }
        if self.module_api_version != 1 {
            return Err(HostError::invalid(format!("unsupported moduleApiVersion {}", self.module_api_version)));
        }
        if !valid_module_id(&self.id) {
            return Err(HostError::invalid(format!("invalid module id {:?}", self.id)));
        }
        if self.kind != "service" && self.kind != "ui" {
            return Err(HostError::invalid(format!("invalid module kind {:?}", self.kind)));
        }
        for c in &self.capabilities {
            if c.len() > 80 || c.chars().any(|ch| ch.is_whitespace()) {
                return Err(HostError::invalid(format!("invalid capability {c:?}")));
            }
        }
        Ok(())
    }
}

pub fn valid_module_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 48 && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// A callee-side grant names a method namespace (`workflowBlock.`), never a whole module.
fn valid_method_prefix(p: &str) -> bool {
    p.len() >= 2 && p.len() <= 64 && p.ends_with('.') && p.as_bytes()[0].is_ascii_alphabetic()
        && p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_')
}

/// Approval text for a pending permission key, as shown in the plugin approval prompt.
pub fn describe_permission(key: &str) -> String {
    match key.strip_prefix("callable:") {
        Some("workflow-runner") => "callable:workflow-runner (Lets workflows run its blocks)".into(),
        Some(caller) => format!("callable:{caller} (Lets '{caller}' call its exposed methods)"),
        None => key.to_string(),
    }
}

#[derive(Debug, Clone)]
pub struct EffectiveCaps {
    pub caps: BTreeSet<String>,
    pub calls: BTreeSet<String>,
    /// Approved callee-side grants: caller module → allowed method prefixes.
    pub callable_by: BTreeMap<String, Vec<String>>,
    /// The kernel's operator limits and this module's id. Checked on every use, so a policy
    /// change applies to running modules too.
    pub policy: Option<(std::sync::Arc<crate::host_policy::PolicyState>, String)>,
}

impl EffectiveCaps {
    fn blocked(&self, cap: &str) -> bool { self.policy.as_ref().is_some_and(|(p, _)| p.denies_capability(cap)) }
    pub fn has(&self, cap: &str) -> bool { self.caps.contains(cap) && !self.blocked(cap) }
    pub fn require(&self, cap: &str) -> HResult<()> {
        if !self.caps.contains(cap) {
            return Err(HostError::denied(format!("capability '{cap}' not granted to this module")));
        }
        if let Some((policy, module)) = self.policy.as_ref().filter(|_| self.blocked(cap)) {
            let reason = format!("capability '{cap}' is blocked by this machine's policy");
            policy.record_denial(module, cap, &reason);
            return Err(HostError::denied(reason));
        }
        Ok(())
    }
    pub fn may_call(&self, target: &str) -> bool { self.calls.contains("*") || self.calls.contains(target) }
    /// Callee-side check: may `caller` invoke `method` on the module holding these caps?
    pub fn callable_by(&self, caller: &str, method: &str) -> bool {
        self.callable_by.get(caller).is_some_and(|ps| ps.iter().any(|p| method.len() > p.len() && method.starts_with(p.as_str())))
    }
}

pub struct GrantRegistry {
    install: HashMap<String, InstallGrant>,
    approved_path: PathBuf,
    approved: Mutex<HashMap<String, BTreeSet<String>>>,
}

impl GrantRegistry {
    pub fn load(approved_path: PathBuf) -> anyhow::Result<Self> {
        Self::from_str(FIRST_PARTY_GRANTS, approved_path)
    }

    pub fn from_str(src: &str, approved_path: PathBuf) -> anyhow::Result<Self> {
        let f: GrantFile = serde_json::from_str(src)?;
        anyhow::ensure!(f.schema_version == 1, "unsupported grants schema");
        let approved = std::fs::read_to_string(&approved_path)
            .ok()
            .and_then(|s| serde_json::from_str::<HashMap<String, BTreeSet<String>>>(&s).ok())
            .unwrap_or_default();
        Ok(GrantRegistry { install: f.modules, approved_path, approved: Mutex::new(approved) })
    }

    pub fn install_grant(&self, id: &str) -> Option<&InstallGrant> { self.install.get(id) }

    /// Capabilities and call targets requested by the manifest but not covered by the install grant
    /// or prior approvals. Call targets are reported as `call:<module>`.
    pub fn escalation(&self, m: &Manifest) -> Vec<String> {
        let approved = self.approved.lock();
        let install = self.install.get(&m.id);
        let base: BTreeSet<String> = install.map(|g| g.capabilities.iter().cloned().collect()).unwrap_or_default();
        let base_calls: BTreeSet<String> = install.map(|g| g.calls.iter().cloned().collect()).unwrap_or_default();
        let extra = approved.get(&m.id).cloned().unwrap_or_default();
        let mut out: Vec<String> = m.capabilities.iter().filter(|c| !base.contains(*c) && !extra.contains(*c)).cloned().collect();
        for c in &m.calls {
            let key = format!("call:{c}");
            if !base_calls.contains(c) && !base_calls.contains("*") && !extra.contains(&key) {
                out.push(key);
            }
        }
        for (caller, prefixes) in &m.callable_by {
            let key = format!("callable:{caller}");
            let preinstalled = install.and_then(|g| g.callable_by.get(caller)).is_some_and(|ps| prefixes.iter().all(|p| ps.contains(p)));
            if !preinstalled && !extra.contains(&key) {
                out.push(key);
            }
        }
        out
    }

    /// Forget every approval recorded for a plugin (on uninstall).
    pub fn forget(&self, id: &str) {
        let mut approved = self.approved.lock();
        if approved.remove(id).is_some() {
            if let Ok(s) = serde_json::to_string_pretty(&*approved) {
                let _ = std::fs::write(&self.approved_path, s);
            }
        }
    }

    pub fn is_first_party(&self, id: &str) -> bool { self.install.contains_key(id) }

    pub fn record_approval(&self, id: &str, caps: &[String]) {
        let mut approved = self.approved.lock();
        approved.entry(id.to_string()).or_default().extend(caps.iter().cloned());
        if let Ok(s) = serde_json::to_string_pretty(&*approved) {
            let _ = std::fs::write(&self.approved_path, s);
        }
    }

    /// Effective capability set: request ∩ (install ∪ approved). Never more than the upper bound.
    pub fn effective(&self, m: &Manifest) -> EffectiveCaps {
        let approved = self.approved.lock();
        let mut upper: BTreeSet<String> = self.install.get(&m.id).map(|g| g.capabilities.iter().cloned().collect()).unwrap_or_default();
        if let Some(extra) = approved.get(&m.id) {
            upper.extend(extra.iter().cloned());
        }
        let caps = m.capabilities.iter().filter(|c| upper.contains(*c)).cloned().collect();
        let mut calls: BTreeSet<String> = self.install.get(&m.id).map(|g| g.calls.iter().cloned().collect()).unwrap_or_default();
        if let Some(extra) = approved.get(&m.id) {
            calls.extend(m.calls.iter().filter(|c| extra.contains(&format!("call:{c}"))).cloned());
        }
        let extra = approved.get(&m.id);
        let preinstalled = self.install.get(&m.id).map(|g| &g.callable_by);
        let callable_by = m.callable_by.iter().filter_map(|(caller, prefixes)| {
            let allowed: Vec<String> = if extra.is_some_and(|e| e.contains(&format!("callable:{caller}"))) {
                prefixes.clone()
            } else {
                let pre = preinstalled.and_then(|c| c.get(caller));
                prefixes.iter().filter(|p| pre.is_some_and(|ps| ps.contains(*p))).cloned().collect()
            };
            (!allowed.is_empty()).then(|| (caller.clone(), allowed))
        }).collect();
        EffectiveCaps { caps, calls, callable_by, policy: None }
    }

    pub fn known_modules(&self) -> Vec<String> {
        let mut v: Vec<String> = self.install.keys().cloned().collect();
        v.sort();
        v
    }
}

// ---------------------------------------------------------------------------------------------
// Scope grants

#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    Local,
    /// Remote machine reached through a live SSH master; `machine_id` is kernel-derived.
    Ssh { machine_id: String, master_key: String },
    Cloud { machine_id: String, connection: String, requested_root: String },
}

impl Target {
    pub fn machine_id(&self) -> String {
        match self {
            Target::Local => "local".into(),
            Target::Ssh { machine_id, .. } | Target::Cloud { machine_id, .. } => machine_id.clone(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ScopeKind {
    /// Workspace files (read-only unless `write`).
    Fs,
    /// Processes with cwd inside root.
    Process,
    /// PTYs with cwd inside root.
    Pty,
    /// Allowlisted module source tree (`<repo>/modules`). Writes need per-operation native approval.
    Source,
    /// Build tool execution (esbuild only, cwd = repo root, output to stdout only).
    Build,
}

impl ScopeKind {
    pub fn parse(s: &str) -> HResult<Self> {
        Ok(match s {
            "fs" => ScopeKind::Fs,
            "process" => ScopeKind::Process,
            "pty" => ScopeKind::Pty,
            "source" => ScopeKind::Source,
            "build" => ScopeKind::Build,
            _ => return Err(HostError::invalid(format!("unknown scope kind {s:?}"))),
        })
    }
    pub fn name(&self) -> &'static str {
        match self {
            ScopeKind::Fs => "fs",
            ScopeKind::Process => "process",
            ScopeKind::Pty => "pty",
            ScopeKind::Source => "source",
            ScopeKind::Build => "build",
        }
    }
}

#[derive(Debug)]
pub struct ScopeGrant {
    pub kind: ScopeKind,
    pub target: Target,
    /// Canonical root on the target machine.
    pub root: String,
    pub write: bool,
    pub owner: String,
    pub revoked: std::sync::atomic::AtomicBool,
}

impl ScopeGrant {
    pub fn check_live(&self) -> HResult<()> {
        if self.revoked.load(std::sync::atomic::Ordering::SeqCst) {
            Err(HostError::denied("grant has been revoked"))
        } else {
            Ok(())
        }
    }
}

/// Lexical containment check for already-canonical absolute paths.
pub fn path_within(root: &str, path: &str) -> bool {
    if path == root {
        return true;
    }
    let r = root.trim_end_matches('/');
    if r.is_empty() {
        return path.starts_with('/');
    }
    path.starts_with(r) && path.as_bytes().get(r.len()) == Some(&b'/')
}

/// Normalize a POSIX path lexically (resolve `.` and `..`), returning None if it escapes `/`.
pub fn normalize_posix(path: &str) -> Option<String> {
    if !path.starts_with('/') {
        return None;
    }
    let mut parts: Vec<&str> = Vec::new();
    for p in path.split('/') {
        match p {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            x => parts.push(x),
        }
    }
    Some(format!("/{}", parts.join("/")))
}

/// Join a workspace-relative path onto a root, rejecting absolute or escaping relative paths.
pub fn join_relative(root: &str, rel: &str) -> HResult<String> {
    if rel.contains('\0') {
        return Err(HostError::invalid("NUL in path"));
    }
    // Remote roots on Windows OpenSSH hosts are `/C:/x`; an absolute `C:/x` names the same place.
    let rel = crate::host::sftp::to_wire(rel);
    let joined = if rel.starts_with('/') { rel.to_string() } else { format!("{}/{}", root.trim_end_matches('/'), rel) };
    let n = normalize_posix(&joined).ok_or_else(|| HostError::denied("path escapes root"))?;
    if !path_within(root, &n) {
        return Err(HostError::denied(format!("path {rel:?} is outside the granted root")));
    }
    Ok(n)
}

/// `join_relative` for this machine's own paths, whose roots come from `util::canonical_string`.
#[cfg(not(windows))]
pub fn join_local(root: &str, rel: &str) -> HResult<String> { join_relative(root, rel) }

#[cfg(windows)]
pub fn join_local(root: &str, rel: &str) -> HResult<String> { join_windows(root, rel) }

/// Join under a canonical Windows root (`C:/x` or `//server/share/x`). A root has no POSIX form,
/// and anything Windows would reinterpret is refused before the path reaches the filesystem:
/// separators, drives, alternate data streams, DOS device names and trailing dots or spaces.
#[cfg_attr(not(windows), allow(dead_code))]
fn join_windows(root: &str, rel: &str) -> HResult<String> {
    if rel.contains('\0') {
        return Err(HostError::invalid("NUL in path"));
    }
    let base = root.trim_end_matches('/');
    let rel = if rel == root || rel == base { "" } else { rel.strip_prefix(base).and_then(|r| r.strip_prefix('/')).unwrap_or(rel) };
    if rel.starts_with('/') || rel.contains('\\') || rel.contains(':') {
        return Err(HostError::denied(format!("path {rel:?} is outside the granted root")));
    }
    let mut parts: Vec<&str> = Vec::new();
    for p in rel.split('/') {
        match p {
            "" | "." => {}
            ".." => {
                parts.pop().ok_or_else(|| HostError::denied("path escapes root"))?;
            }
            x if !windows_safe_component(x) => return Err(HostError::denied(format!("path component {x:?} is not allowed on Windows"))),
            x => parts.push(x),
        }
    }
    Ok(if parts.is_empty() { root.to_string() } else { format!("{base}/{}", parts.join("/")) })
}

fn windows_safe_component(c: &str) -> bool {
    if c.ends_with('.') || c.ends_with(' ') {
        return false;
    }
    let stem = c.split('.').next().unwrap_or(c).trim_end().to_ascii_uppercase();
    let device = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$")
        || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.as_bytes()[3].is_ascii_digit());
    !device
}

#[cfg(test)]
mod tests {
    use super::*;
    fn reg() -> GrantRegistry {
        GrantRegistry::from_str(
            r#"{"schemaVersion":1,"modules":{"projects":{"kind":"service","capabilities":["db:persistence","fs.scope"],"calls":["persistence"]}}}"#,
            std::env::temp_dir().join(format!("hato-approved-{}.json", crate::util::random_hex(4))),
        )
        .unwrap()
    }
    fn manifest(caps: &[&str]) -> Manifest {
        Manifest {
            schema_version: 1, id: "projects".into(), kind: "service".into(), entry: "src/index.ts".into(),
            module_api_version: 1, dependencies: vec![], capabilities: caps.iter().map(|s| s.to_string()).collect(),
            state_version: 1, description: String::new(), ..Default::default()
        }
    }
    #[test]
    fn user_plugin_calls_need_approval() {
        let r = reg();
        let mut m = manifest(&["fs.scope"]);
        m.id = "my-plugin".into();
        m.calls = vec!["workspace".into(), "persistence".into()];
        // Unknown (user) plugin: no install grant, so everything is an escalation.
        assert_eq!(r.escalation(&m), vec!["fs.scope".to_string(), "call:workspace".into(), "call:persistence".into()]);
        assert!(!r.effective(&m).may_call("workspace"));
        r.record_approval("my-plugin", &["call:workspace".to_string()]);
        assert!(r.effective(&m).may_call("workspace"));
        assert!(!r.effective(&m).may_call("persistence"));
        assert!(!r.effective(&m).has("fs.scope"));
        r.forget("my-plugin");
        assert!(!r.effective(&m).may_call("workspace"));
    }
    #[test]
    fn callee_side_grant_needs_approval_and_checks_prefix() {
        let r = reg();
        let mut m = manifest(&[]);
        m.id = "jira".into();
        m.callable_by.insert("workflow-runner".into(), vec!["workflowBlock.".into()]);
        assert!(m.validate().is_ok());
        assert_eq!(r.escalation(&m), vec!["callable:workflow-runner".to_string()]);
        assert!(!r.effective(&m).callable_by("workflow-runner", "workflowBlock.run"));
        r.record_approval("jira", &["callable:workflow-runner".to_string()]);
        assert!(r.escalation(&m).is_empty());
        let eff = r.effective(&m);
        assert!(eff.callable_by("workflow-runner", "workflowBlock.run"));
        assert!(eff.callable_by("workflow-runner", "workflowBlock.cancel"));
        assert!(!eff.callable_by("workflow-runner", "workflowBlock."));
        assert!(!eff.callable_by("workflow-runner", "secrets.dump"));
        assert!(!eff.callable_by("workflow-runnerx", "workflowBlock.run"));
        assert!(!eff.callable_by("agent-runner", "workflowBlock.run"));
        // The callee grant never widens the plugin's own calls.
        assert!(!eff.may_call("workflow-runner"));
        assert_eq!(describe_permission("callable:workflow-runner"), "callable:workflow-runner (Lets workflows run its blocks)");
        r.forget("jira");
        assert!(!r.effective(&m).callable_by("workflow-runner", "workflowBlock.run"));
    }
    #[test]
    fn callee_side_grant_validation() {
        let mut m = manifest(&[]);
        for (caller, prefixes) in [("workflow-runner", vec![""]), ("workflow-runner", vec!["*"]), ("workflow-runner", vec!["run"]),
            ("Bad", vec!["a."]), ("projects", vec!["a."]), ("workflow-runner", vec![])] {
            m.callable_by.clear();
            m.callable_by.insert(caller.into(), prefixes.into_iter().map(String::from).collect());
            assert!(m.validate().is_err(), "{caller} must be refused");
        }
    }
    #[test]
    fn manifest_validation() {
        let mut m = manifest(&[]);
        m.schema_version = 2;
        m.provides = vec!["shell.root".into()];
        assert!(m.validate().is_ok());
        m.metadata.insert("platforms".into(), serde_json::json!({"windows": {"status": "unsupported", "note": "needs a POSIX shell"}, "linux": {"status": "supported"}}));
        assert!(m.validate().is_ok());
        assert_eq!(m.unsupported_on("linux"), None);
        assert_eq!(m.unsupported_on("macos"), None);
        assert!(m.unsupported_on("windows").unwrap().ends_with("does not support windows: needs a POSIX shell"));
        m.metadata.insert("platforms".into(), serde_json::json!({"beos": {"status": "supported"}}));
        assert!(m.validate().is_err());
        m.metadata.remove("platforms");
        m.runs_on = "mars".into();
        assert!(m.validate().is_err());
        m.runs_on = "workspace".into();
        m.kind = "ui".into();
        assert!(m.validate().is_err());
        m.kind = "service".into();
        m.calls = vec!["Bad Id".into()];
        assert!(m.validate().is_err());
    }
    #[test]
    fn manifest_cannot_self_escalate() {
        let r = reg();
        let m = manifest(&["fs.scope", "process.scope", "modules.admin"]);
        let eff = r.effective(&m);
        assert!(eff.has("fs.scope"));
        assert!(!eff.has("process.scope"));
        assert!(!eff.has("modules.admin"));
        assert_eq!(r.escalation(&m), vec!["process.scope".to_string(), "modules.admin".to_string()]);
        r.record_approval("projects", &["process.scope".to_string()]);
        assert!(r.effective(&m).has("process.scope"));
        assert!(!r.effective(&m).has("modules.admin"));
        assert!(r.effective(&m).may_call("persistence"));
        assert!(!r.effective(&m).may_call("module-dev"));
    }
    #[test]
    fn containment() {
        assert!(path_within("/a/b", "/a/b/c"));
        assert!(!path_within("/a/b", "/a/bc"));
        assert_eq!(join_relative("/a/b", "c/../d").unwrap(), "/a/b/d");
        assert!(join_relative("/a/b", "../x").is_err());
        assert!(join_relative("/a/b", "/etc/passwd").is_err());
        assert_eq!(normalize_posix("/../x"), None);
    }
    #[test]
    fn windows_containment() {
        // Canonical local paths use `/`, so containment needs no Windows-specific code.
        assert!(path_within("C:/Users/me", "C:/Users/me/a"));
        assert!(!path_within("C:/Users/me", "C:/Users/me2"));
        assert!(!path_within("C:/Users/me", "D:/Users/me/a"));
        assert!(path_within("C:/", "C:/a"));
        assert!(path_within("//wsl.localhost/Ubuntu/home", "//wsl.localhost/Ubuntu/home/a"));
    }
    #[test]
    fn windows_join() {
        let r = "C:/Users/me/My Project";
        assert_eq!(join_windows(r, "src/../a.txt").unwrap(), "C:/Users/me/My Project/a.txt");
        assert_eq!(join_windows(r, ".").unwrap(), r);
        assert_eq!(join_windows(r, "日本語/ファイル.txt").unwrap(), "C:/Users/me/My Project/日本語/ファイル.txt");
        assert_eq!(join_windows(r, "C:/Users/me/My Project/a").unwrap(), "C:/Users/me/My Project/a");
        assert_eq!(join_windows("C:/", "a").unwrap(), "C:/a");
        for bad in ["../x", "a/../../x", "..\\x", "a\\b", "D:/x", "C:evil", "/etc/passwd", "//server/share", "a.txt:stream", "a.txt::$DATA",
            "CON", "nul.txt", "x/COM1", "lpt9.log", "trailing.", "trailing ", "..."] {
            assert!(join_windows(r, bad).is_err(), "{bad:?} must be refused");
        }
        assert!(join_windows(r, "C:/Users/me/My Project2/a").is_err());
        assert!(join_windows(r, "console.txt").is_ok());
        assert!(join_windows(r, "COMMON/x").is_ok());
    }
}
