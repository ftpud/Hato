# SFT-007 — Typography and table/list density

| | |
| --- | --- |
| Covers | INC-009, INC-010 · `workspace-layout`, `viewer`, `path-highlights` |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** text and list density are readable and configurable across panels.

## Preconditions
- A project with a few files open; SFT-005 complete.

## Test sequence
1. **Do:** In Settings → Typography change "Interface font", "Text size" and "Text weight".
   **Expect:** UI text changes everywhere; code and terminals keep their own font unless the global default is chosen.
2. **Do:** In Settings → Editor font change Font, Size, Line height and Font weight.
   **Expect:** The editor and diffs update; "Global default"/"Global" restores the shared setting.
3. **Do:** In Settings → Tables & lists switch "Row density" between Compact, Comfortable and Spacious.
   **Expect:** File trees, Git changes and other lists update row height immediately.
4. **Do:** Toggle "Alternating row backgrounds" and "Row divider lines".
   **Expect:** Each list reflects the change; selected rows stay distinguishable.
5. **Do:** Set "System" as interface font on Windows and macOS.
   **Expect:** Hato still uses JetBrains Mono for code and terminals as documented.
6. **Do:** Restart the app.
   **Expect:** Typography and density settings persist.

## Variants
- Large font sizes: verify no clipped buttons or truncated panel titles.

## Known limits
- Virtualized lists may show different row heights until scrolled; verify after a refresh.
