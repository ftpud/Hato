# INC-014 — Interface motion, browser sessions and the Halo shell

| | |
| --- | --- |
| Status | Delivered |
| Period | 2026-11-24 → 2026-11-25 |
| Commits | `fdc8cfc` interface motion · `4e52619`, `48973c7` persistent browser sessions · `db0b583` Halo shell primitives, progress reporting · `9580054`, `f3c887e` follow-up fixes |

## Goal

Give Hato a modern, animated shell (Ember + Halo floating rails replacing the classic bars),
an embedded browser agents can drive, and visible agent progress.

## Scope

- Generic motion primitive: `theme.motion` (system/on/off), per-surface `transition`
  descriptors, `sdk/motion.ts` presets.
- Animated popovers, menus, selects, tooltips, toasts, button states, split pane reveal.
- Native persistent browser sessions (surface, websocket host) and browser MCP tools
  (navigate, click, type, screenshot, batches, waits, network, console).
- Halo shell: module-defined floating rails, glass surfaces, window chrome; inline workflow
  navigation; Editor toggle.
- Agent progress via `report_progress` tool or hidden reply markers.

## Functional requirements

- **FR-1** Motion follows the OS reduce-motion preference live in System mode and drops to
  opacity-only; Off settles running transitions.
- **FR-2** Closing surfaces release input immediately; transitions can be interrupted.
- **FR-3** Docked panes animate their real size so neighbors follow.
- **FR-4** Browser sessions persist sign-ins and tabs; agents control them through MCP.
- **FR-5** Rails, their placement and contents are module data.
- **FR-6** Agents report percent progress with an optional note shown in the sidebar.

## Acceptance criteria

- [x] Browser tool contract tests pass (batches, waits).
- [x] Halo shell renders from published plugins.

## Follow-ups

- 2026-12-08: Focus mode (left rail button and Settings → Appearance) removes the gaps and rounded
  corners around panels and rails for small screens.
