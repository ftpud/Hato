# INC-001 — Microkernel and hot-swappable TypeScript modules

| | |
| --- | --- |
| Status | Delivered |
| Period | 2026-11-02 |
| Commits | `587f22f` POC specification · `4e23742` architecture revision · `1d314c7` kernel and modules |
| Related docs | `ARCHITECTURE.md`, `docs/COMPATIBILITY.md`, `docs/TESTING.md` |

## Goal

Establish Hato's founding architecture: a small Rust kernel that owns native rendering, OS
adapters, resource handles and capability enforcement, with application behavior living in
TypeScript modules that can be rebuilt and swapped while the app runs.

## Scope

In scope:
- Rust kernel with native window and renderer (GPUI).
- Module runtime that loads TypeScript modules, routes RPC between them and the kernel.
- Host primitives: file system, processes, PTY, network, SQLite database, SSH and SFTP.
- Capability grants (`grants/first-party.json`), trusted approval prompts and an audit log.
- Resource handles owned by the kernel so they survive module reloads.
- Headless mode for automated tests.
- Shared `sdk/` contract (`sdk/types.ts`).

Out of scope: plugin packaging, marketplace, remote daemon (later increments).

## Functional requirements

- **FR-1** The kernel loads modules from source, builds them, and activates them at runtime.
- **FR-2** A changed module can be rebuilt and re-activated without restarting the app.
- **FR-3** Modules reach native capabilities (fs, process, pty, net, db, ssh, sftp) only through
  kernel ops checked against their grants.
- **FR-4** Operations needing user consent show a trusted, kernel-rendered approval prompt.
- **FR-5** Granted and denied capability use is written to an audit log.
- **FR-6** Kernel-owned handles (processes, terminals, connections) persist across a module reload.
- **FR-7** Modules describe UI as data; the kernel renders it natively.
- **FR-8** A headless mode runs the kernel and modules without a window, for tests.

## Non-functional requirements

- **NFR-1** The Rust core holds no product-domain concepts (projects, conversations, providers).
- **NFR-2** A module crash or reload must not take down the kernel or lose kernel-owned state.
- **NFR-3** Capability enforcement and approval decisions stay in Rust; modules can't bypass them.

## Acceptance criteria

- [x] App launches and renders module-defined panels.
- [x] Editing a module and re-activating it changes behavior live.
- [x] Ungranted capability calls are refused and audited.
- [x] Headless test harness runs.
