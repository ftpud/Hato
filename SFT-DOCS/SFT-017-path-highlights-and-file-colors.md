# SFT-017 — Path highlights and file colors

| | |
| --- | --- |
| Covers | INC-009, INC-010 · `path-highlights`, `file-presentation.ts` |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** presentation rules make files and folders recognizable across projects.

## Preconditions
- Project with folders such as `src/test` and `generated`; SFT-015 complete.

## Test sequence
1. **Do:** Open Settings → Path highlights and enable "Enable path coloring".
   **Expect:** Existing rules color matching paths in the file tree; "Background opacity" changes intensity.
2. **Do:** Click "Add highlight rule" with path `src/test` and a color.
   **Expect:** A section "Path highlight: <path>" opens with "Enable this rule", "Relative path", "Color" and "Remove highlight rule".
3. **Do:** Use a glob such as `**/generated` and verify nested folders.
   **Expect:** All matching paths are colored; non-matching paths are unaffected.
4. **Do:** Disable one rule, then remove it.
   **Expect:** Coloring updates immediately and removing returns to the shared settings section.
5. **Do:** Switch the color mode to Light and Dark.
   **Expect:** Colors remain readable in both modes with the chosen opacity.
6. **Do:** Switch project and verify the rules still apply.
   **Expect:** Path highlight rules are global across projects, tasks and workspaces.
7. **Do:** In Settings → Java file appearance toggle declaration icons and file coloring (if the Java plugin is installed).
   **Expect:** Java files show the configured icons/colors.

## Variants
- Windows: verify case-insensitive matching where documented.

## Known limits
- Invalid patterns are ignored; the rule remains editable so the user can fix it.
