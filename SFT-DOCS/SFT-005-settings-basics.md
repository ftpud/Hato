# SFT-005 — Settings modal, search and field types

| | |
| --- | --- |
| Covers | INC-002, INC-010 · `settings/src/index.ts` |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** users can find and change every documented preference, including non-trivial field types.

## Preconditions
- Default plugin set installed.

## Test sequence
1. **Do:** Open Settings from the top bar.
   **Expect:** A modal with a category list and a right pane opens; categories include Appearance, Workspace, Editor & Git, AI & tools, Tools & runtime, Advanced, Plugins and Security.
2. **Do:** Type "font" into "Search settings".
   **Expect:** Only matching sections remain; "No matching settings." appears for a nonsense query.
3. **Do:** Change a toggle, a text field (press Enter), a select, a range slider and a color field.
   **Expect:** Each control commits its value and the UI updates immediately; text fields do not commit until Enter.
4. **Do:** Open an `order` field (for example sidebar order) and use + Spacer, move up/down and remove.
   **Expect:** Reordering is reflected in the rail and survives closing/reopening Settings.
5. **Do:** Press an action button such as "Check dependencies" or "Reload".
   **Expect:** The action runs and reports success or a clear error, with no silent failure.
6. **Do:** Use a category reset button such as "Reset appearance & layout".
   **Expect:** Only that category resets; other categories keep their values.
7. **Do:** Open a section from a plugin that is disabled; look for "Update Settings to edit this option".
   **Expect:** Unknown field types are explained rather than rendered as a broken control.

## Variants
- Narrow window: category list remains reachable and the right pane scrolls.

## Known limits
- Some settings only apply after a module reload or app restart; each such section should say so.
