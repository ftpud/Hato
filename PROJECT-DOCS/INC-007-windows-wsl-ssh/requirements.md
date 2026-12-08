# INC-007 — Windows, WSL and SSH hardening

| | |
| --- | --- |
| Status | Delivered |
| Period | 2026-11-06 → 2026-11-12 |
| Commits | `5851f63` Windows and WSL support · `fdc9846` SSH password auth · `eba60fa`, `265d416`, `5798a7e` Windows fixes · `2ad3a96` SSH fixes · `81f9d85` 16 connections per machine · `8778d5f`, `489da20` local port forwarding · `11b183c` SSH commands through the daemon socket, watcher exclusions · `66bc09d` WSL agent tool detection · `f77c5f8` one `wsl.exe` for WSL commands · `Hato-plugins` `b80a2e0` fewer Git commands per view |
| Related docs | `docs/WINDOWS.md`, `docs/COMPATIBILITY.md` |

## Goal

Run Hato on Windows with WSL and remote SSH projects, and make SSH workspaces reliable and
fast under heavy concurrent use.

## Scope

- Windows desktop build; WSL distributions as project locations.
- ACP executable discovery and module paths on Windows.
- SSH password authentication; refreshed project setup flow.
- Local SSH port forwarding (`ssh.forward` grant).
- Command and PTY execution through the `hatod` socket instead of SSH sessions.
- File watcher exclusions.

## Functional requirements

- **FR-1** The app runs on Windows 10 1903+/11 x64; projects can live in a WSL distribution or on
  an SSH host.
- **FR-2** SSH supports key, agent/Pageant and password authentication.
- **FR-3** Up to 16 concurrent SSH connections per machine.
- **FR-4** Users can forward local ports to an SSH host.
- **FR-5** Commands and terminals use direct-streamlocal channels to the daemon socket, so
  `MaxSessions` no longer limits concurrency; Hato falls back to sessions when forwarding is refused.
- **FR-6** `fs.watch` accepts excludes; excluded trees use no inotify watches on Linux; exhausted
  watch limits are reported.
- **FR-7** `ssh.status` reports the daemon route and connections.
- **FR-8** Agent tools in WSL are Linux programs: Windows executables that WSL adds to `PATH`
  (`/mnt/<drive>/…`) are ignored unless configured by explicit path.
- **FR-9** Git views on WSL/SSH start few programs (each can cost a second through `wsl.exe`): a file
  diff takes two, a status two (three the first time), and panels that refresh together share one status.
- **FR-10** WSL commands share one long-lived `wsl.exe` running `hato daemon mux` instead of launching one
  each; Hato falls back to a launch per command while the daemon is not installed. `ssh.status` reports
  `commandChannel`.

## Non-functional requirements

- **NFR-1** Socket paths too long for `sun_path` move to a private `/tmp/hato-<uid>/`.
- **NFR-2** The daemon raises its fd limit and backs off on accept errors.

## Acceptance criteria

- [x] `ssh_daemon_route` test passes with `MaxSessions 1`.
- [x] WSL and SSH projects open files, Git and terminals on Windows.
