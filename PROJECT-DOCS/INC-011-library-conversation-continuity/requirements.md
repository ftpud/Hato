# INC-011 — Library and conversation continuity

| | |
| --- | --- |
| Status | Delivered |
| Period | 2026-11-13 → 2026-11-20 |
| Commits | `6728272` Library docs/tests, virtual editor documents, chat handoff · `962e26b` built-in MCP servers in workflow blocks, session config tracking · `e617068` Library catalog SDK contract |
| Related docs | `docs/LIBRARY.md` |

## Goal

Give users a managed library of skills and agent instruction templates, editable inside Hato,
and keep conversations coherent when switching providers.

## Scope

- `library` service with its own database namespace (global and per-project collections).
- Library panel; Skills (`SKILL.md`) and Agents (`AGENT.md`) with relative `.md`/`.sh` files.
- Virtual editor documents (`sdk/virtual-documents.ts`) for provider-owned tabs.
- `library__list/read/write/remove` MCP tools with revision checks.
- Published Library catalog: machine availability, `library:` refs, text fingerprints; AgentSpec
  carries inline Library text and digests.
- Bounded conversation handoff on provider change (`sdk/chat-handoff.ts`).
- Built-in MCP servers selectable in workflow MCP blocks.

## Functional requirements

- **FR-1** Users create, edit, rename and delete Library entries and files.
- **FR-2** Library files open as Editor tabs with Markdown preview, autosave and relative links.
- **FR-3** Saves are rejected as "Changed elsewhere" on conflict; users choose Overwrite or Reload.
- **FR-4** MCP writes require `expectedRevision` (null to create).
- **FR-5** Agents and workflows can reference Library entries by `library:` refs.
- **FR-6** Switching provider mid-conversation hands off a bounded summary of the conversation.

## Non-functional requirements

- **NFR-1** Library content lives outside project checkouts and isn't copied to SSH hosts or
  injected into prompts automatically.
- **NFR-2** Shell scripts are stored as text and never auto-executed.

## Acceptance criteria

- [x] Library unit, integration and snapshot tests pass.
