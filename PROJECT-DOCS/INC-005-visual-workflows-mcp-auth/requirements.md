# INC-005 — Visual workflows and MCP authentication

| | |
| --- | --- |
| Status | Delivered |
| Period | 2026-11-04 → 2026-11-05 |
| Commits | `d0726a1` workflows · `07db516` MCP auth, usage panels, workflow improvements · `f2a7090` signed-in MCP servers in chat |
| Related docs | `docs/WORKFLOWS.md` |

## Goal

Let users compose agents, scripts and tools into visual workflow graphs that run durably on
the workspace daemon, and support MCP servers that require sign-in.

## Scope

- Workflows panel with list, runs, designer window and inline canvas.
- `workflow-runner` daemon module: definitions, durable runs, scripts, Run App processes,
  per-session `hato-workflow` MCP endpoint.
- Generic native `canvas` node (items, ports, edges).
- Import of HatoPad workflow JSON.
- MCP server authentication (OAuth/sign-in) and provider usage panels.

## Functional requirements

- **FR-1** Users design workflows of blocks and connections on a canvas.
- **FR-2** Runs execute on `hatod` (local or SSH) and survive desktop or SSH disconnects.
- **FR-3** AI Agent / Chatbox blocks run as background agent sessions.
- **FR-4** Workflow definitions are validated against `sdk/workflows.ts`; templates are provided.
- **FR-5** HatoPad JSON imports where its block types are supported.
- **FR-6** MCP servers that need authentication can be signed into and used in chat sessions.
- **FR-7** Usage panels show provider usage.

## Non-functional requirements

- **NFR-1** The canvas is a generic primitive; workflow semantics live in TypeScript.

## Acceptance criteria

- [x] A multi-block workflow runs to completion after the desktop is closed mid-run.
