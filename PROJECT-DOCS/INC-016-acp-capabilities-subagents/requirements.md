# INC-016 — ACP capability roadmap and subagents

| | |
| --- | --- |
| Status | Delivered |
| Period | 2026-11-26 |
| Commits | `d456b5e`, `d6f76bd` ACP capability roadmap · `e1cadf8` MCP relay helper · `daf3aad`, `acd3eef` subagents under working agents · `2017bcc` change history SDK, chat/window polish · `9a620d9` setup wizard for OpenCode and background agents · `bcccff1` two-row composer · `2610f13` consolidated architecture docs |
| Related docs | `docs/ACP_CAPABILITIES.md`, `ARCHITECTURE.md` |

## Goal

Implement the ACP capabilities advertised by Codex, GitHub Copilot, OpenCode and Claude
adapters end to end, and make multi-agent activity readable.

## Scope

- Capability matrix and SDK support (`sdk/acp-protocol.ts`, `chat-replay`, `context-usage`).
- MCP relay (`sdk/mcp-relay.ts`) that survives Hato restarts; hashed tokens at rest.
- Slash commands for background agents; Reconnect MCPs.
- Subagent projection (incl. OpenCode `child_update`) nested under working agents.
- Change history SDK (`sdk/change-capture`).
- Setup wizard covering OpenCode and background agents; two-row chat composer.

## Functional requirements

- **FR-1** Each advertised capability is either implemented, explicitly disabled, or has a fallback,
  as recorded in the matrix.
- **FR-2** Internal MCP endpoints keep their port and token across restarts.
- **FR-3** Subagents show as nested rows that linger briefly then clear; finished agents stay
  Done until opened; stale subagents are hidden after reconnect.
- **FR-4** Agent file changes are captured as reviewable history. Capture is driven by file-watch
  notifications and reads only files whose size or mtime changed; an idle project is not rescanned
  apart from a full check every 10 minutes.

## Acceptance criteria

- [x] Live handshakes verified for all four adapters (2026-11-26).
- [x] Tests for subagent lifecycle, relay restart and composer layout pass.
