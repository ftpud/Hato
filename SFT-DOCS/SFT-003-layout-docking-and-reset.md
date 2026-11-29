# SFT-003 — Layout, docking, panel sharing and reset

| | |
| --- | --- |
| Covers | INC-002, INC-010, INC-014 · `workspace-layout` |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** users can arrange panels and restore defaults without editing configuration.

## Preconditions
- At least two panels visible (Projects, Files, Editor, Git changes).

## Test sequence
1. **Do:** Open "Layout" in the top bar.
   **Expect:** The modal shows Rails ("Show left sidebar", "Show right sidebar"), Panels ("Show collapsed panels tray", "Show panel titles", "Show panel control buttons") and "Reset appearance & layout".
2. **Do:** Turn the left sidebar off and on again.
   **Expect:** The rail hides and returns with the same panel items and order.
3. **Do:** Drag a panel title (⠿) onto another panel's edge, then onto its center.
   **Expect:** It docks as a split and then as tabs; the dragged panel stays usable in both positions.
4. **Do:** From a panel's context menu use "Column", "Bottom", "Float", "Window" and "Hide".
   **Expect:** Each placement takes effect; hidden panels can be restored from the collapsed tray or rails.
5. **Do:** In Settings → Panel sharing, set two panels to the same shared space and a third to "Independent".
   **Expect:** Switching workspaces keeps shared panels together and independent panels separate.
6. **Do:** Click "Reset appearance & layout".
   **Expect:** Panel positions, rail visibility and sharing return to defaults; no open project or chat is lost.
7. **Do:** Restart the app.
   **Expect:** The layout is unchanged from the last state.

## Variants
- Verify drag/dock with a mouse and with trackpad on macOS; verify no native window chrome glitches.

## Known limits
- Bottom rail groups are reached through defaults; settings only edit order and spacers.
