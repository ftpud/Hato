# INC-018 — Native Windows workspaces, platform-neutral contracts and machine policy

| | |
| --- | --- |
| Status | In progress (`experimental` branch) |
| Period | 2026-11-27 → 2026-11-28 |
| Commits | `20c4ab2` native Windows workspaces · `451e3b8` platform-neutral SDK · `3834520` remote platform detection · `8886499` per-OS plugin support · `5d078ec` daemon install consent · `8fb2318` Windows daemon, machine limits · `64e0d72` Windows popup crash, crash logging · `025ce63` split `minSizes` · `40feffd` fix · `2e27065` Windows remote quoting, `ui.revealPath`, macOS memory limits · `9f2db5c` plugins lock → Hato-plugins `01520a8` (foundation 0.1.71, git 0.1.22, remote 0.1.10) |
| Tracking | Epic [#27](https://github.com/ftpud/Hato/issues/27) · open items #1–#21 (label `INC-018`) |
| Related docs | [windows-plan.md](windows-plan.md), [runtime-policy-plan.md](runtime-policy-plan.md), `docs/WINDOWS.md` |

## Goal

Run projects natively on Windows folders (not only WSL/SSH), make the SDK OS-neutral, and
let machine owners limit what plugins and agents may do on their machine.

## Scope

- Native Windows projects: shell candidates, `verbatimArgs`, well-known folders, ConPTY,
  Job Objects; Windows `hatod` with AF_UNIX sockets and same-user peer checks.
- `sdk/platform.ts`: `MachineOs`, workspace OS, shell profile table, neutral helpers;
  `env.info` `knownDirs`, host features and executable.
- Remote platform detection once per SSH connection; daemon install refuses Windows SSH hosts.
- Plugin manifests declare `platforms.<os>` support; kernel refuses unsupported plugins.
- Trusted one-time consent before installing `hatod` on a machine.
- Daemon machine policy (`policy.get`/`policy.set`): capability deny list, allowed folders,
  caps on programs/terminals, per-program memory limits.
- Agent limits (`AgentLimits`) shared by remote-runtime and agent-runner.
- Local daemon force upgrade.
- Crash logging; 16 MB main-thread stack on Windows; split-pane `minSizes`.

## Functional requirements

- **FR-1** A Windows folder works as a project with files, Git, terminals, run configs,
  language servers and agents running on Windows.
- **FR-2** Local Windows terminals can persist after the app quits through the daemon.
- **FR-3** The first daemon install per machine asks once; the answer is remembered.
- **FR-4** Policy denials are logged, audited and reported; an unreadable policy blocks all capabilities.
- **FR-5** Plugins unsupported on the current OS are refused at load, with a note.
- **FR-6** Native panics and faults are logged with a backtrace before exit.

## Non-functional requirements

- **NFR-1** Policy is enforced by the daemon (Rust), changeable only with `remote.daemon.admin`.
- **NFR-2** Rebuilding the app is not blocked by a running local daemon (content-named copy).

## Acceptance criteria

- [x] `windows_daemon.rs` detach/reattach test and `daemon_policy.rs` end-to-end test pass.
- [ ] Remaining native Windows items in [windows-plan.md](windows-plan.md) (#1–#16).
- [ ] Remaining machine policy items in [runtime-policy-plan.md](runtime-policy-plan.md) (#17–#21).
- [ ] Merge of `experimental` into `main`.
