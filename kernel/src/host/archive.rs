//! `fs.installArchive` helper (`hato daemon install-archive`): download a `.zip` / `.tar.gz` over
//! HTTPS, verify its SHA-256 before anything is unpacked, extract it into a fresh directory beside
//! the destination and swap it in. Runs on the workspace machine (this executable locally, the
//! uploaded daemon binary over SSH); the broker has already checked the destination against a
//! writable file grant. Entries may not escape the destination (absolute paths, `..`, links
//! pointing outside), and sizes are capped. Prints one JSON line on success.
use anyhow::{anyhow, bail, Context, Result};
use sha2::{Digest, Sha256};
use std::io::{Read, Seek, Write};
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

const MAX_DOWNLOAD: u64 = 1 << 30;
const MAX_UNPACKED: u64 = 4 << 30;
const MAX_ENTRIES: usize = 100_000;
const MAX_REDIRECTS: usize = 5;

pub struct Request<'a> {
    pub url: &'a str,
    pub sha256: &'a str,
    pub dest: &'a Path,
    /// Unwrap a single top-level directory (`jdk-21.0.5+11/…` → `…`).
    pub flatten: bool,
}

pub fn run(req: &Request) -> Result<()> {
    let bytes = install(req)?;
    println!("{}", serde_json::json!({"ok": true, "path": req.dest.to_string_lossy(), "bytes": bytes}));
    Ok(())
}

/// Returns the downloaded size.
pub fn install(req: &Request) -> Result<u64> {
    let digest = req.sha256.to_ascii_lowercase();
    if digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit()) {
        bail!("sha256 must be 64 hex characters");
    }
    let name = req.dest.file_name().and_then(|n| n.to_str()).filter(|n| !n.starts_with('.')).ok_or_else(|| anyhow!("invalid destination"))?;
    let parent = req.dest.parent().ok_or_else(|| anyhow!("destination needs a parent directory"))?;
    std::fs::create_dir_all(parent).with_context(|| format!("creating {}", parent.display()))?;
    let work = tempfile::Builder::new().prefix(&format!(".{name}-download-")).tempdir_in(parent).context("creating a work directory")?;
    let mut file = tempfile::tempfile_in(work.path()).context("creating the download file")?;
    let (size, actual, url) = download(req.url, &mut file)?;
    if actual != digest {
        bail!("checksum mismatch for {}: expected {digest}, got {actual}", crate::host::http::check_url(&url).unwrap_or_default());
    }
    file.rewind()?;
    let payload = work.path().join("payload");
    std::fs::create_dir(&payload)?;
    let mut magic = [0u8; 4];
    let n = file.read(&mut magic)?;
    file.rewind()?;
    match &magic[..n] {
        [b'P', b'K', 3, 4] => extract_zip(file, &payload)?,
        [0x1f, 0x8b, ..] => extract_tar_gz(file, &payload)?,
        _ => bail!("unsupported archive (expected .zip or .tar.gz)"),
    }
    let source = if req.flatten { single_child_dir(&payload)?.unwrap_or(payload) } else { payload };
    swap_into(&source, req.dest)?;
    Ok(size)
}

/// Stream to `out`, following up to five redirects (each hop re-validated). Returns size, SHA-256
/// and the final URL.
fn download(url: &str, out: &mut std::fs::File) -> Result<(u64, String, String)> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(30)))
        .timeout_recv_body(Some(Duration::from_secs(120)))
        .http_status_as_error(false)
        .max_redirects(0)
        .user_agent("Hato-install-archive")
        .build()
        .into();
    let mut url = url.to_string();
    for _ in 0..=MAX_REDIRECTS {
        crate::host::http::check_url(&url).map_err(|e| anyhow!("{}", e.message))?;
        let mut resp = agent.get(&url).call().map_err(|e| anyhow!("download failed: {e}"))?;
        let status = resp.status().as_u16();
        if (300..400).contains(&status) {
            let location = resp.headers().get("location").and_then(|l| l.to_str().ok()).ok_or_else(|| anyhow!("redirect without a location"))?;
            url = resolve_location(&url, location)?;
            continue;
        }
        if status != 200 {
            bail!("download failed: HTTP {status}");
        }
        let mut reader = resp.body_mut().with_config().limit(MAX_DOWNLOAD + 1).reader();
        let (mut hash, mut size, mut buf) = (Sha256::new(), 0u64, vec![0u8; 1 << 16]);
        loop {
            let n = reader.read(&mut buf).map_err(|e| anyhow!("download interrupted: {e}"))?;
            if n == 0 { break; }
            size += n as u64;
            if size > MAX_DOWNLOAD {
                bail!("archive exceeds {} MiB", MAX_DOWNLOAD >> 20);
            }
            hash.update(&buf[..n]);
            out.write_all(&buf[..n])?;
        }
        out.flush()?;
        return Ok((size, hex::encode(hash.finalize()), url));
    }
    bail!("too many redirects")
}

fn resolve_location(base: &str, location: &str) -> Result<String> {
    if location.contains("://") {
        return Ok(location.to_string());
    }
    let scheme_end = base.find("://").ok_or_else(|| anyhow!("bad URL"))? + 3;
    let origin_end = base[scheme_end..].find('/').map(|i| i + scheme_end).unwrap_or(base.len());
    if let Some(rest) = location.strip_prefix("//") {
        return Ok(format!("{}{rest}", &base[..scheme_end]));
    }
    if location.starts_with('/') {
        return Ok(format!("{}{location}", &base[..origin_end]));
    }
    let path = &base[..base[..base.find('?').unwrap_or(base.len())].rfind('/').filter(|i| *i >= origin_end).map(|i| i + 1).unwrap_or(base.len())];
    Ok(if path.ends_with('/') { format!("{path}{location}") } else { format!("{path}/{location}") })
}

/// `name` as a path inside the destination: relative, no `..`, no drive or root.
fn safe_relative(name: &str) -> Result<PathBuf> {
    let name = name.replace('\\', "/");
    let mut out = PathBuf::new();
    for part in Path::new(&name).components() {
        match part {
            Component::Normal(p) => out.push(p),
            Component::CurDir => {}
            _ => bail!("archive entry escapes the destination: {name}"),
        }
    }
    if name.len() >= 2 && name.as_bytes()[1] == b':' {
        bail!("archive entry escapes the destination: {name}");
    }
    Ok(out)
}

/// A link target relative to the link's directory that stays inside the root.
fn link_stays_inside(entry: &Path, target: &Path) -> bool {
    if target.is_absolute() || target.to_string_lossy().contains(':') {
        return false;
    }
    let mut depth = entry.components().count() as i64 - 1; // the link's directory
    for part in target.components() {
        match part {
            Component::ParentDir => depth -= 1,
            Component::Normal(_) => depth += 1,
            Component::CurDir => {}
            _ => return false,
        }
        if depth < 0 {
            return false;
        }
    }
    true
}

fn extract_zip(file: std::fs::File, root: &Path) -> Result<()> {
    let mut zip = zip::ZipArchive::new(std::io::BufReader::new(file)).context("reading the zip")?;
    if zip.len() > MAX_ENTRIES {
        bail!("archive has too many entries");
    }
    let mut total = 0u64;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i)?;
        let name = entry.name()?.into_owned();
        let rel = safe_relative(&name)?;
        if rel.as_os_str().is_empty() { continue; }
        let path = root.join(&rel);
        if entry.is_dir() {
            std::fs::create_dir_all(&path)?;
            continue;
        }
        if entry.is_symlink() {
            bail!("symbolic links in zip archives are not supported: {name}");
        }
        if let Some(p) = path.parent() { std::fs::create_dir_all(p)?; }
        let mut out = std::fs::File::create(&path).with_context(|| format!("writing {}", rel.display()))?;
        total += copy_capped(&mut entry, &mut out, MAX_UNPACKED.saturating_sub(total))?;
        #[cfg(unix)]
        if let Some(mode) = entry.unix_mode() {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode & 0o755))?;
        }
    }
    Ok(())
}

fn extract_tar_gz(file: std::fs::File, root: &Path) -> Result<()> {
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(std::io::BufReader::new(file)));
    let (mut total, mut count) = (0u64, 0usize);
    let mut links = Vec::new();
    for entry in tar.entries().context("reading the archive")? {
        let mut entry = entry?;
        count += 1;
        if count > MAX_ENTRIES {
            bail!("archive has too many entries");
        }
        let name = entry.path()?.to_string_lossy().into_owned();
        let rel = safe_relative(&name)?;
        if rel.as_os_str().is_empty() { continue; }
        let path = root.join(&rel);
        let kind = entry.header().entry_type();
        if kind.is_dir() {
            std::fs::create_dir_all(&path)?;
        } else if kind.is_file() || kind == tar::EntryType::Continuous {
            if let Some(p) = path.parent() { std::fs::create_dir_all(p)?; }
            let mut out = std::fs::File::create(&path).with_context(|| format!("writing {}", rel.display()))?;
            total += copy_capped(&mut entry, &mut out, MAX_UNPACKED.saturating_sub(total))?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mode = entry.header().mode().unwrap_or(0o644) & 0o755;
                std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode))?;
            }
        } else if kind.is_symlink() || kind.is_hard_link() {
            let target = entry.link_name()?.ok_or_else(|| anyhow!("link without a target: {name}"))?.into_owned();
            // Hard link targets are archive paths; symbolic ones are relative to the link.
            let inside = if kind.is_hard_link() { safe_relative(&target.to_string_lossy()).is_ok() } else { link_stays_inside(&rel, &target) };
            if !inside {
                bail!("archive link escapes the destination: {name}");
            }
            links.push((rel, target, kind.is_hard_link()));
        } else if matches!(kind, tar::EntryType::XGlobalHeader | tar::EntryType::XHeader | tar::EntryType::GNULongName | tar::EntryType::GNULongLink) {
            // Metadata handled by the reader.
        } else {
            bail!("unsupported archive entry: {name}");
        }
    }
    // Links last, so none can redirect a later file write outside the root.
    for (rel, target, hard) in links {
        let path = root.join(&rel);
        if let Some(p) = path.parent() { std::fs::create_dir_all(p)?; }
        let _ = std::fs::remove_file(&path);
        if hard {
            std::fs::hard_link(root.join(safe_relative(&target.to_string_lossy())?), &path)
                .with_context(|| format!("linking {}", rel.display()))?;
        } else {
            make_symlink(&target, &path).with_context(|| format!("linking {}", rel.display()))?;
        }
    }
    Ok(())
}

#[cfg(unix)]
fn make_symlink(target: &Path, path: &Path) -> std::io::Result<()> { std::os::unix::fs::symlink(target, path) }

/// Windows needs privileges for symbolic links: copy the (already extracted) target instead.
#[cfg(windows)]
fn make_symlink(target: &Path, path: &Path) -> std::io::Result<()> {
    let source = path.parent().unwrap_or(Path::new(".")).join(target);
    if source.is_dir() { Ok(()) } else { std::fs::copy(source, path).map(|_| ()) }
}

fn copy_capped(r: &mut impl Read, w: &mut impl Write, budget: u64) -> Result<u64> {
    let n = std::io::copy(&mut r.take(budget + 1), w)?;
    if n > budget {
        bail!("archive unpacks to more than {} GiB", MAX_UNPACKED >> 30);
    }
    Ok(n)
}

fn single_child_dir(dir: &Path) -> Result<Option<PathBuf>> {
    let mut entries = std::fs::read_dir(dir)?.collect::<std::io::Result<Vec<_>>>()?;
    Ok(match (entries.pop(), entries.is_empty()) {
        (Some(e), true) if e.file_type()?.is_dir() => Some(e.path()),
        _ => None,
    })
}

/// Windows: a virus scanner (or the search indexer) briefly opens freshly extracted files, and a
/// directory with an open file inside cannot be renamed ("Access is denied"). Retry for a while.
fn rename_retrying(from: &Path, to: &Path) -> std::io::Result<()> {
    let deadline = std::time::Instant::now() + Duration::from_secs(if cfg!(windows) { 60 } else { 0 });
    loop {
        match std::fs::rename(from, to) {
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied && std::time::Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(250));
            }
            other => return other,
        }
    }
}

/// Replace `dest` with `source` (same filesystem), keeping the old copy until the move succeeded.
fn swap_into(source: &Path, dest: &Path) -> Result<()> {
    let backup = dest.with_file_name(format!(".{}-previous-{}", dest.file_name().unwrap_or_default().to_string_lossy(), crate::util::random_hex(4)));
    let existed = std::fs::symlink_metadata(dest).is_ok();
    if existed {
        rename_retrying(dest, &backup).with_context(|| format!("moving the previous {} aside", dest.display()))?;
    }
    if let Err(e) = rename_retrying(source, dest) {
        if existed { let _ = rename_retrying(&backup, dest); }
        return Err(anyhow!(e).context(format!("installing into {}", dest.display())));
    }
    if existed {
        let _ = std::fs::remove_dir_all(&backup).or_else(|_| std::fs::remove_file(&backup));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn serve(body: Vec<u8>, redirect_first: bool) -> String {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for (i, stream) in listener.incoming().take(if redirect_first { 2 } else { 1 }).enumerate() {
                let mut s = stream.unwrap();
                let mut req = [0u8; 2048];
                let _ = s.read(&mut req);
                if redirect_first && i == 0 {
                    let _ = s.write_all(b"HTTP/1.1 302 Found\r\nLocation: /real/archive\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                } else {
                    let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).as_bytes());
                    let _ = s.write_all(&body);
                }
            }
        });
        format!("http://127.0.0.1:{port}/archive")
    }

    fn tar_gz(entries: &[(&str, &[u8])], link: Option<(&str, &str)>) -> Vec<u8> {
        let mut b = tar::Builder::new(flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast()));
        for (name, data) in entries {
            let mut h = tar::Header::new_gnu();
            h.set_size(data.len() as u64);
            h.set_mode(0o755);
            h.set_entry_type(tar::EntryType::Regular);
            b.append_data(&mut h, name, Cursor::new(*data)).unwrap();
        }
        if let Some((name, target)) = link {
            let mut h = tar::Header::new_gnu();
            h.set_entry_type(tar::EntryType::Symlink);
            h.set_size(0);
            b.append_link(&mut h, name, target).unwrap();
        }
        b.into_inner().unwrap().finish().unwrap()
    }

    fn zip_bytes(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, data) in entries {
            w.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            w.write_all(data).unwrap();
        }
        w.finish().unwrap().into_inner()
    }

    fn sha(b: &[u8]) -> String { hex::encode(Sha256::digest(b)) }

    fn scratch() -> PathBuf {
        let d = std::env::temp_dir().join(format!("hato-archive-{}", crate::util::random_hex(6)));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn installs_a_flattened_tar_gz_after_a_redirect_and_replaces_the_old_copy() {
        let data = tar_gz(&[("jdk-21/bin/java", b"#!/bin/sh\n"), ("jdk-21/release", b"JAVA_VERSION=21")], Some(("jdk-21/bin/j", "java")));
        let dir = scratch();
        let dest = dir.join("java-21");
        std::fs::create_dir_all(dest.join("stale")).unwrap();
        let url = serve(data.clone(), true);
        install(&Request { url: &url, sha256: &sha(&data), dest: &dest, flatten: true }).unwrap();
        assert_eq!(std::fs::read_to_string(dest.join("release")).unwrap(), "JAVA_VERSION=21");
        assert!(dest.join("bin/java").is_file() && dest.join("bin/j").exists() && !dest.join("stale").exists());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "work and backup directories are removed");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn installs_a_zip_without_flattening() {
        let data = zip_bytes(&[("node-v22-win-x64/node.exe", b"MZ"), ("node-v22-win-x64/npm.cmd", b"@echo")]);
        let dir = scratch();
        let dest = dir.join("node");
        install(&Request { url: &serve(data.clone(), false), sha256: &sha(&data), dest: &dest, flatten: false }).unwrap();
        assert!(dest.join("node-v22-win-x64/node.exe").is_file());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn refuses_a_checksum_mismatch_and_leaves_nothing_behind() {
        let data = zip_bytes(&[("a.txt", b"a")]);
        let dir = scratch();
        let dest = dir.join("tool");
        let err = install(&Request { url: &serve(data, false), sha256: &"0".repeat(64), dest: &dest, flatten: false }).unwrap_err();
        assert!(err.to_string().contains("checksum mismatch"), "{err}");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn entries_and_links_cannot_escape() {
        for bad in ["../x", "/etc/x", "a/../../x", "C:/x", "C:\\x"] {
            assert!(safe_relative(bad).is_err(), "{bad}");
        }
        assert_eq!(safe_relative("./a/b").unwrap(), PathBuf::from("a/b"));
        assert!(link_stays_inside(Path::new("a/b/link"), Path::new("../c")));
        assert!(!link_stays_inside(Path::new("a/link"), Path::new("../../c")));
        assert!(!link_stays_inside(Path::new("link"), Path::new("/etc/passwd")));
        let data = tar_gz(&[("a", b"a")], Some(("evil", "../../outside")));
        let dir = scratch();
        let err = install(&Request { url: &serve(data.clone(), false), sha256: &sha(&data), dest: &dir.join("t"), flatten: false }).unwrap_err();
        assert!(err.to_string().contains("escapes"), "{err}");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn redirect_locations_resolve_against_the_current_url() {
        assert_eq!(resolve_location("https://a.io/x/y?q", "/z").unwrap(), "https://a.io/z");
        assert_eq!(resolve_location("https://a.io/x/y", "z").unwrap(), "https://a.io/x/z");
        assert_eq!(resolve_location("https://a.io/x", "//b.io/z").unwrap(), "https://b.io/z");
        assert_eq!(resolve_location("https://a.io/x", "https://c.io/").unwrap(), "https://c.io/");
    }
}
