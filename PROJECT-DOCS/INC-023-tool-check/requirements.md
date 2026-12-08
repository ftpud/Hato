# INC-023 — Tool check

| | |
| --- | --- |
| Status | In progress — implemented and unit tested; remote and install checks in the running app remain |
| Period | 2026-12-08 → |
| Commits | Hato `021373d` · Hato-plugins `19b992b` (published foundation 0.1.82) · Windows probe fix: Hato `f641a26` · Hato-plugins `f427aee` (foundation 0.1.83) |
| Tracking | Epic not filed yet |
| Related docs | `docs/PLUGINS.md` (`contributes.tools`), `sdk/tools.ts` |

## Goal

One place to see whether every external program, folder and key file Hato needs is present, on this
computer and on remote machines, and to install what is missing.

## Scope

All TypeScript module and SDK work; no native change. Out of scope: programs named by individual run
configurations, and machines that have no project.

## Functional requirements

- **FR-1** Settings → Tool check lists each machine that has a project and checks it on demand.
- **FR-2** Plugins declare tools in `contributes.tools`; agent providers, language servers, custom
  agent profiles and command-based MCP servers are included automatically.
- **FR-3** Project and task folders, and SSH key files on this computer, are checked for existence.
- **FR-4** Each item shows ready, missing, too old or not working, with its path and version.
- **FR-5** Install runs the command in a visible terminal on that machine. The command is also in a
  collapsed box with Copy.

## Non-functional requirements

- **NFR-1** Checking installs nothing. Plugin manifests name packages, never command lines.

## Acceptance criteria

- [x] `tests/ts/tools.test.mjs` passes (declarations, commands, POSIX probe, page).
- [x] Offscreen snapshot shows real results for the local machine.
- [ ] A missing tool is installed from the page on a local and an SSH project.
- [ ] The check works on native Windows and WSL.
