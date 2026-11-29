//! The single audited quoting adapter used for remote (SSH) execution: POSIX shells on Unix
//! hosts, PowerShell on Windows OpenSSH hosts. Local execution never goes through a shell: it
//! uses argv directly.
use base64::Engine as _;

/// The command language a remote machine runs SSH exec requests in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RemoteShell {
    /// `sh`-compatible (Linux, macOS, MSYS/Git Bash hosts, WSL).
    Posix,
    /// Windows OpenSSH, whose `DefaultShell` is cmd or PowerShell. Commands are sent as
    /// `powershell.exe … -EncodedCommand <base64>`, which both run unchanged: the encoded text has
    /// no characters either shell interprets.
    Windows,
}

impl RemoteShell {
    /// From a detected platform `os` (`std::env::consts::OS` naming); unknown means POSIX.
    pub fn for_os(os: Option<&str>) -> RemoteShell {
        if os == Some("windows") { RemoteShell::Windows } else { RemoteShell::Posix }
    }

    /// Quote one word for this shell.
    pub fn quote(self, s: &str) -> String {
        match self {
            RemoteShell::Posix => sh_quote(s),
            RemoteShell::Windows => ps_quote(s),
        }
    }
}

/// Quote one word for a POSIX shell using single quotes.
pub fn sh_quote(s: &str) -> String {
    if !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_./:=@%+,".contains(&b)) {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len() + 2);
    out.push('\'');
    for c in s.chars() {
        if c == '\'' {
            out.push_str("'\\''");
        } else {
            out.push(c);
        }
    }
    out.push('\'');
    out
}

/// A PowerShell single-quoted literal: nothing inside expands; every single-quote character
/// (PowerShell also treats the typographic ones as quotes) is escaped by doubling it.
pub fn ps_quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('\'');
    for c in s.chars() {
        if matches!(c, '\'' | '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}') {
            out.push(c);
        }
        out.push(c);
    }
    out.push('\'');
    out
}

/// One argument as the Microsoft C runtime (`CommandLineToArgvW`) splits command lines.
pub fn msvc_quote(s: &str) -> String {
    if !s.is_empty() && !s.contains([' ', '\t', '\n', '\u{0B}', '"']) {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    let mut backslashes = 0;
    for c in s.chars() {
        match c {
            '\\' => backslashes += 1,
            '"' => {
                out.extend(std::iter::repeat_n('\\', backslashes * 2 + 1));
                out.push('"');
                backslashes = 0;
            }
            _ => {
                out.extend(std::iter::repeat_n('\\', backslashes));
                out.push(c);
                backslashes = 0;
            }
        }
    }
    out.extend(std::iter::repeat_n('\\', backslashes * 2));
    out.push('"');
    out
}

/// A path as Windows programs take it: Windows OpenSSH's SFTP form `/C:/x` becomes `C:/x`;
/// anything else is returned unchanged.
pub fn windows_native_path(path: &str) -> &str {
    let b = path.as_bytes();
    if b.len() >= 3 && b[0] == b'/' && b[1].is_ascii_alphabetic() && b[2] == b':' && (b.len() == 3 || b[3] == b'/' || b[3] == b'\\') {
        &path[1..]
    } else {
        path
    }
}

/// `powershell.exe` running `script`, as one command line that either Windows OpenSSH default
/// shell (cmd or PowerShell) runs as is. The execution policy is left alone: an encoded command
/// is not a script file, so the policy does not apply to it.
fn powershell_encoded(script: &str, interactive: bool) -> String {
    let utf16: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let encoded = base64::engine::general_purpose::STANDARD.encode(utf16);
    let flags = if interactive { "-NoLogo -NoExit" } else { "-NoLogo -NoProfile -NonInteractive" };
    format!("powershell.exe {flags} -EncodedCommand {encoded}")
}

/// A PowerShell `script` as one command line for a Windows OpenSSH host (cmd or PowerShell
/// default shell). Callers quote every value they splice in with `ps_quote`.
pub fn windows_script(script: &str) -> String {
    powershell_encoded(&format!("[Console]::OutputEncoding=[Text.Encoding]::UTF8;$ErrorActionPreference='Stop';{script}"), false)
}

/// UTF-8 output, stop on errors, then enter `cwd`: the start of every Windows script below.
fn windows_prelude(cwd: &str) -> String {
    format!("[Console]::OutputEncoding=[Text.Encoding]::UTF8;$ErrorActionPreference='Stop';Set-Location -LiteralPath {};",
        ps_quote(windows_native_path(cwd)))
}

fn valid_env_name(k: &str) -> bool {
    !k.is_empty() && k.bytes().enumerate().all(|(i, b)| b == b'_' || b.is_ascii_alphabetic() || (i > 0 && b.is_ascii_digit()))
}

/// `remote_command_on` for a POSIX host.
pub fn remote_command(cwd: &str, exe: &str, args: &[String], env: &[(String, String)], env_remove: &[String], login_shell: bool) -> Result<String, String> {
    remote_command_on(RemoteShell::Posix, cwd, exe, args, env, env_remove, login_shell)
}

/// The remote command line that runs `exe` with `args` in `cwd` on a machine with `shell`.
///
/// POSIX: `cd -- <cwd> && exec [env K=V...] <exe> <args...>`. When `login_shell` is set the inner
/// command runs through the user's login shell so that PATH from profile files applies (the inner
/// command is itself quoted as one word).
///
/// Windows: PowerShell enters `cwd`, then starts `exe` with the environment changes and a command
/// line built by Microsoft C runtime rules (PowerShell never rewrites the arguments), waits, and
/// exits with its status. `login_shell` has no meaning there: PATH comes from the user's
/// environment.
pub fn remote_command_on(shell: RemoteShell, cwd: &str, exe: &str, args: &[String], env: &[(String, String)], env_remove: &[String], login_shell: bool) -> Result<String, String> {
    if exe.is_empty() {
        return Err("empty executable".into());
    }
    if exe.contains('\0') || cwd.contains('\0') || args.iter().any(|a| a.contains('\0')) {
        return Err("NUL byte in command".into());
    }
    if let Some(k) = env_remove.iter().chain(env.iter().map(|(k, _)| k)).find(|k| !valid_env_name(k)) {
        return Err(format!("invalid environment variable name {k:?}"));
    }
    match shell {
        RemoteShell::Windows => Ok(windows_command(cwd, exe, args, env, env_remove)),
        RemoteShell::Posix => Ok(posix_command(cwd, exe, args, env, env_remove, login_shell)),
    }
}

fn posix_command(cwd: &str, exe: &str, args: &[String], env: &[(String, String)], env_remove: &[String], login_shell: bool) -> String {
    let mut inner = format!("cd -- {} && exec ", sh_quote(cwd));
    if !env.is_empty() || !env_remove.is_empty() {
        inner.push_str("env ");
        for k in env_remove {
            inner.push_str("-u ");
            inner.push_str(k);
            inner.push(' ');
        }
        for (k, v) in env {
            inner.push_str(&sh_quote(&format!("{k}={v}")));
            inner.push(' ');
        }
    }
    inner.push_str(&sh_quote(exe));
    for a in args {
        inner.push(' ');
        inner.push_str(&sh_quote(a));
    }
    if login_shell {
        format!("exec \"${{SHELL:-/bin/sh}}\" -lc {}", sh_quote(&inner))
    } else {
        inner
    }
}

/// Environment names are validated by the caller, so they are written unquoted.
fn windows_command(cwd: &str, exe: &str, args: &[String], env: &[(String, String)], env_remove: &[String]) -> String {
    let arguments = args.iter().map(|a| msvc_quote(a)).collect::<Vec<_>>().join(" ");
    let mut script = windows_prelude(cwd);
    script.push_str("$p=New-Object System.Diagnostics.ProcessStartInfo;$p.UseShellExecute=$false;");
    script.push_str(&format!("$p.FileName={};$p.Arguments={};$p.WorkingDirectory={};",
        ps_quote(exe), ps_quote(&arguments), ps_quote(windows_native_path(cwd))));
    for k in env_remove {
        script.push_str(&format!("[void]$p.EnvironmentVariables.Remove('{k}');"));
    }
    for (k, v) in env {
        script.push_str(&format!("$p.EnvironmentVariables['{k}']={};", ps_quote(v)));
    }
    script.push_str("$c=[Diagnostics.Process]::Start($p);$c.WaitForExit();exit $c.ExitCode");
    powershell_encoded(&script, false)
}

/// `remote_shell_on` for a POSIX host.
pub fn remote_shell(cwd: &str, shell: Option<&str>) -> String { remote_shell_on(RemoteShell::Posix, cwd, shell) }

/// Remote interactive shell for a PTY, started in `cwd`: the given program, else the login shell
/// (POSIX) or PowerShell (Windows).
pub fn remote_shell_on(kind: RemoteShell, cwd: &str, shell: Option<&str>) -> String {
    match (kind, shell) {
        (RemoteShell::Windows, Some(s)) => powershell_encoded(&format!("{}& {};exit $LASTEXITCODE", windows_prelude(cwd), ps_quote(s)), false),
        (RemoteShell::Windows, None) => powershell_encoded(&windows_prelude(cwd), true),
        (RemoteShell::Posix, Some(s)) => format!("cd -- {} && exec {} -l", sh_quote(cwd), sh_quote(s)),
        (RemoteShell::Posix, None) => format!("cd -- {} && exec \"${{SHELL:-/bin/sh}}\" -l", sh_quote(cwd)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quoting() {
        assert_eq!(sh_quote("abc"), "abc");
        assert_eq!(sh_quote("a b"), "'a b'");
        assert_eq!(sh_quote("it's"), "'it'\\''s'");
        assert_eq!(sh_quote("$(rm -rf /)"), "'$(rm -rf /)'");
        assert_eq!(sh_quote(""), "''");
    }
    #[test]
    fn command() {
        let c = remote_command("/tmp/x y", "git", &["-C".into(), "/a;b".into()], &[], &[], false).unwrap();
        assert_eq!(c, "cd -- '/tmp/x y' && exec git -C '/a;b'");
        let c = remote_command("/r", "node", &[], &[("A".into(), "1 2".into())], &[], true).unwrap();
        assert!(c.starts_with("exec \"${SHELL:-/bin/sh}\" -lc "));
        assert!(remote_command("/r", "x", &[], &[("A;B".into(), "1".into())], &[], false).is_err());
        let c = remote_command("/r", "agent", &[], &[], &["ANTHROPIC_API_KEY".into()], false).unwrap();
        assert_eq!(c, "cd -- /r && exec env -u ANTHROPIC_API_KEY agent");
        assert!(remote_command("/r", "x", &[], &[], &["A B".into()], false).is_err());
    }

    /// The script inside a Windows command line; only base64 may reach the remote shell.
    fn decode(command: &str) -> String {
        let b64 = command.rsplit(' ').next().unwrap();
        assert!(b64.bytes().all(|b| b.is_ascii_alphanumeric() || b"+/=".contains(&b)));
        let bytes = base64::engine::general_purpose::STANDARD.decode(b64).unwrap();
        String::from_utf16(&bytes.chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()).unwrap()
    }

    #[test]
    fn powershell_literals() {
        assert_eq!(ps_quote("abc"), "'abc'");
        assert_eq!(ps_quote(""), "''");
        assert_eq!(ps_quote("it's"), "'it''s'");
        assert_eq!(ps_quote("a\u{2019}b"), "'a\u{2019}\u{2019}b'");
        assert_eq!(ps_quote("$(Remove-Item C:/)"), "'$(Remove-Item C:/)'");
        assert_eq!(RemoteShell::Windows.quote("x y"), "'x y'");
        assert_eq!(RemoteShell::Posix.quote("x y"), "'x y'");
        assert_eq!(RemoteShell::for_os(Some("windows")), RemoteShell::Windows);
        assert_eq!(RemoteShell::for_os(Some("linux")), RemoteShell::Posix);
        assert_eq!(RemoteShell::for_os(None), RemoteShell::Posix);
    }

    #[test]
    fn msvc_arguments() {
        assert_eq!(msvc_quote("abc"), "abc");
        assert_eq!(msvc_quote(""), r#""""#);
        assert_eq!(msvc_quote("a b"), r#""a b""#);
        assert_eq!(msvc_quote(r#"say "hi""#), r#""say \"hi\"""#);
        assert_eq!(msvc_quote(r"C:\dir\"), r"C:\dir\");
        assert_eq!(msvc_quote(r"C:\my dir\"), r#""C:\my dir\\""#);
        assert_eq!(msvc_quote(r#"a\"b"#), r#""a\\\"b""#);
    }

    #[test]
    fn windows_paths() {
        assert_eq!(windows_native_path("/C:/Users/me"), "C:/Users/me");
        assert_eq!(windows_native_path("/c:"), "c:");
        assert_eq!(windows_native_path("C:/x"), "C:/x");
        assert_eq!(windows_native_path("/home/me"), "/home/me");
        assert_eq!(windows_native_path("/C:x"), "/C:x");
    }

    #[test]
    fn windows_command_line() {
        let args = ["log".to_string(), r#"it's "q""#.to_string()];
        let c = remote_command_on(RemoteShell::Windows, "/C:/work dir", "git", &args,
            &[("A".into(), "1 '2'".into())], &["SECRET".into()], true).unwrap();
        assert!(c.starts_with("powershell.exe -NoLogo -NoProfile -NonInteractive -EncodedCommand "));
        let script = decode(&c);
        assert!(script.contains("Set-Location -LiteralPath 'C:/work dir';"), "{script}");
        assert!(script.contains("$p.FileName='git';"), "{script}");
        assert!(script.contains(r#"$p.Arguments='log "it''s \"q\""';"#), "{script}");
        assert!(script.contains("[void]$p.EnvironmentVariables.Remove('SECRET');"), "{script}");
        assert!(script.contains("$p.EnvironmentVariables['A']='1 ''2''';"), "{script}");
        assert!(script.ends_with("exit $c.ExitCode"));
        assert!(remote_command_on(RemoteShell::Windows, "C:/r", "x", &[], &[("A;B".into(), "1".into())], &[], false).is_err());
        assert!(remote_command_on(RemoteShell::Windows, "C:/r", "x", &[], &[], &["A B".into()], false).is_err());
    }

    #[test]
    fn windows_shell() {
        let interactive = remote_shell_on(RemoteShell::Windows, "/D:/p", None);
        assert!(interactive.starts_with("powershell.exe -NoLogo -NoExit -EncodedCommand "));
        assert!(decode(&interactive).ends_with("Set-Location -LiteralPath 'D:/p';"));
        let chosen = remote_shell_on(RemoteShell::Windows, "D:/p", Some("C:/Program Files/PowerShell/7/pwsh.exe"));
        assert!(decode(&chosen).contains("& 'C:/Program Files/PowerShell/7/pwsh.exe';exit $LASTEXITCODE"));
        assert_eq!(remote_shell_on(RemoteShell::Posix, "/r", None), remote_shell("/r", None));
    }
}
