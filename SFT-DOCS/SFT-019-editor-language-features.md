# SFT-019 — Hover, completion, definition and symbols

| | |
| --- | --- |
| Covers | INC-009, INC-016 · `viewer/assist.ts`, `language-service` |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** the editor gives useful language assistance from module-supplied providers.

## Preconditions
- Language server enabled (SFT-018) with a TypeScript or Java file open.

## Test sequence
1. **Do:** Hover over a symbol with documentation.
   **Expect:** A hover card shows docs; repeated hovers page correctly and do not stack.
2. **Do:** Start typing to trigger completion and accept a suggestion.
   **Expect:** Relevant members appear, the accepted completion inserts valid code, and unrelated members are absent.
3. **Do:** Modifier-click (Cmd/Ctrl+click) a member with a definition in the workspace.
   **Expect:** The editor jumps to the correct declaration.
4. **Do:** Modifier-click a definition from an external or virtual URI.
   **Expect:** An explanatory message appears instead of a broken navigation.
5. **Do:** Open "Symbols…" and search within the current file.
   **Expect:** Matches jump to the right line; an empty search shows no results without error.
6. **Do:** Observe semantic highlighting and bracket-depth colors.
   **Expect:** Tokens are colored according to the chosen color scheme; changing the scheme updates them.
7. **Do:** Enable author annotations and Git change bars, then edit a line.
   **Expect:** Declaration authors and change bars appear; clicking a change bar opens the diff review.

## Variants
- Verify feature availability per language: SAP languages provide syntax only, no server features.

## Known limits
- UTF-16 is the supported encoding for these features; hover for dependency sources is not implemented.
