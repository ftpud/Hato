# INC-003 — Terminals, Git and module MCP tools

| | |
| --- | --- |
| Status | Delivered |
| Period | 2026-11-03 → 2026-11-05 |
| Commits | `01e9733` module MCP tools, terminal controls · `a6523c3` Git service and panel · `73ac7ad` live Git diffs, Sakura Twilight theme · `214f828` terminal selection and links · `6198f65` / `3db002b` Git branch menu |
| Related docs | `docs/MODULE_MCP.md`, `docs/GIT_PANELS.md` |

## Goal

Give the workspace the core developer tools (terminals and Git) and let modules expose
their features to AI agents as MCP tools.

## Scope

- Terminal panel on kernel PTYs, with controls, selection and clickable links.
- Git service module and Git panel; live diffs; compact branch menu in the toolbar.
- Module-contributed commands on Hato's internal MCP server.
- File viewer links; first theme (Sakura Twilight).

## Functional requirements

- **FR-1** Users open multiple terminals per project; terminals support selection, copy and links.
- **FR-2** The Git panel shows status, live diffs, and branch switching from a toolbar menu
  that displays the current branch.
- **FR-3** Modules register MCP tools (`exportMcpTools`) that agents can call.
- **FR-4** MCP tool calls get workspace scope from the authenticated session, not from
  agent-supplied arguments.
- **FR-5** Users enable or disable individual contributed commands in Settings.
- **FR-6** The file tree supports filtering.

## Non-functional requirements

- **NFR-1** Provider handlers keep their normal kernel capability checks; no wildcard RPC grants.
- **NFR-2** Daemon PTY replies are never duplicated.

## Acceptance criteria

- [x] Terminal, Git and MCP tools work in a local project.
- [x] An agent can list and call a module-provided tool.
