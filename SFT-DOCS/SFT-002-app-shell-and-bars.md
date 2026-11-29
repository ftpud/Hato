# SFT-002 — App shell, bars and execution machine

| | |
| --- | --- |
| Covers | INC-001, INC-002, INC-014 · `workspace-layout`, `left-sidebar`, `sidebar` |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** the shell renders from modules and the user can see the workspace, branch, execution machine and status indicators.

## Preconditions
- SFT-001 complete; at least one project added (SFT-010).

## Test sequence
1. **Do:** Open the app and look at the top bar.
   **Expect:** "Hato", the active workspace, the "Git branch" item, "Layout", "Settings", the Modules button, an approvals indicator and the execution machine are visible.
2. **Do:** Look at the bottom bar.
   **Expect:** Plan usage meters, the "lng-srv" language status, approvals and module status are shown and do not overlap.
3. **Do:** Resize the window narrow and wide, then restore.
   **Expect:** Bars and rails reflow without clipping or losing controls; no panel disappears permanently.
4. **Do:** Click the "Git branch" item.
   **Expect:** The branch dropdown opens (see SFT-021); it closes with Esc.
5. **Do:** Hover the approvals and execution-machine indicators.
   **Expect:** Tooltips explain their state; no stale "pending" indicator remains after a grant is handled.
6. **Do:** Switch the execution machine between local and a connected SSH/daemon machine if available.
   **Expect:** The indicator updates and subsequent commands run on the selected machine.

## Variants
- Headless/source launch: bars still render from module data; no native chrome differences.

## Known limits
- Rails are module data; a missing module removes its items rather than showing native fallback UI.
