# INC-012 — Run configurations, debugger and security approvals

| | |
| --- | --- |
| Status | Delivered |
| Period | 2026-11-21 → 2026-11-23 |
| Commits | `011580a` security auto-approve, gutter markers, tab strip, tree activation · `ed9e684` run configurations release · `a551832`, `076b00c` debugger primitives and SDK · `de40fb9` Java debugger patch · `9dcc43e` SVG tab icons · `41fd8ee` persisted desktop auto-approvals |

## Goal

Run and debug code from Hato, and let trusted users reduce approval prompts without
weakening the kernel's security model.

## Scope

- Run configuration contract (`sdk/run.ts`) and run session plugin.
- Debugger: `sdk/debug.ts`, gutter click/context actions on any line, full-line highlights,
  breakpoints, language server command allowlist; Java debugger support.
- Settings → Security: opt-in "Automatically approve all security requests".
- Tab strip: tooltips, context submenus, drag reorder, double-click rename, SVG icons.
- Tree: Enter / double-click activation and arrow-key selection.
- Editor: clickable gutter marker lane; fixed declaration annotations when scrolled.

## Functional requirements

- **FR-1** Users define, detect and launch run configurations per project.
- **FR-2** Users set breakpoints in the gutter, start debug sessions, step, inspect stack,
  scopes and variables, and evaluate expressions.
- **FR-3** Debug and run operations are also exposed as MCP tools for agents.
- **FR-4** Auto-approve is native-only, confirmed when enabled, not writable by modules or MCP,
  audited, and indicated in the window chrome.
- **FR-5** Desktop automatic approvals persist in kernel settings.

## Non-functional requirements

- **NFR-1** Only allow-listed language server/debug adapter commands can be launched.

## Acceptance criteria

- [x] A Java program can be run and debugged with breakpoints.
- [x] Auto-approvals appear in the audit log.
