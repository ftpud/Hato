# INC-002 — Workspace shell and AI chat over ACP

| | |
| --- | --- |
| Status | Delivered |
| Period | 2026-11-02 → 2026-11-03 |
| Commits | `e9d5332` ACP adapter management · `273be3d` docking and bars · `f3d3471` UI, settings, sidebars, chat · `fdbd232` floating agent editor |
| Related docs | `docs/SETTINGS.md`, `docs/COMPATIBILITY.md` |

## Goal

Turn the kernel into a usable workspace: dockable panels, sidebars, settings, and an AI chat
that talks to coding agents through the Agent Client Protocol (ACP).

## Scope

- Persistent workspace layout: docking panels, bars, sidebars.
- Settings panel, persisted through the persistence service.
- AI chat panel with conversation history.
- ACP adapter management (install detection, profiles; Codex ACP adapter first).
- Detection that a module has a newer version available.
- Agent creation and editing in a floating panel.

## Functional requirements

- **FR-1** Panel layout (dock positions, sizes, visibility) persists and restores on launch.
- **FR-2** Users can show, hide and rearrange panels from bars and sidebars.
- **FR-3** Settings are module-defined fields stored per scope.
- **FR-4** The chat panel starts ACP sessions with a configured provider, streams responses and
  keeps conversation history.
- **FR-5** Hato manages ACP adapter profiles and reports when an adapter is missing.
- **FR-6** Hato detects module updates and offers to load them.
- **FR-7** Agent definitions are created and edited in a floating panel.

## Non-functional requirements

- **NFR-1** Layout, labels and presentation are module data, not Rust code.
- **NFR-2** A native control failure must not crash the app (fixed native button crash).

## Acceptance criteria

- [x] Layout survives restart.
- [x] A chat with an installed ACP agent works end to end.
- [x] Settings changes persist.
