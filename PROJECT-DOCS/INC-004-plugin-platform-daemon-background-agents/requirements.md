# INC-004 — Plugin platform, remote daemon and background agents

| | |
| --- | --- |
| Status | Delivered |
| Period | 2026-11-03 |
| Commits | `ca372aa` plugin platform, remote daemon runtime, scoped settings · `a35439e` persistent background agents, MCP management |
| Related docs | `docs/PLUGINS.md`, `docs/PLUGIN_RUNTIME.md`, `docs/PERSISTENT_AGENTS.md` |

## Goal

Let work continue when the desktop is closed: run modules inside a workspace daemon (`hatod`)
on the local machine or an SSH host, and use it to host long-running background agents.

## Scope

- Plugin platform: manifests, permissions, lifecycle.
- `hatod` daemon runtime on local and SSH machines.
- Scoped settings (global / workspace / module).
- Background agents panel, `agent-runner` daemon module, dedicated MCP server management.

## Functional requirements

- **FR-1** Plugins declare manifests and permissions; the kernel enforces them on desktop and daemon.
- **FR-2** Hato installs and starts `hatod` on the workspace machine on demand.
- **FR-3** Background agents run in the daemon, keep sessions, messages, queued steering and
  permissions in their own SQLite namespace, and continue after the desktop disconnects.
- **FR-4** Creating or selecting a background agent opens the chat bound to that session;
  users can prompt or steer it and switch back to normal chats without stopping it.
- **FR-5** Agents can be created with provider, instruction file, skills and MCP servers.
- **FR-6** MCP servers are managed in a dedicated panel.
- **FR-7** Settings can be scoped per workspace.

## Non-functional requirements

- **NFR-1** Hato never installs or authenticates AI providers implicitly.
- **NFR-2** Background agents don't share the desktop chat's controller or tables.

## Acceptance criteria

- [x] A background agent keeps running after the desktop quits and is reattached later.
