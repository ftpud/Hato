# SFT-043 — Prompt history and change review

| | |
| --- | --- |
| Covers | INC-011, INC-016 · `prompt-history` |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** users can find past prompts and review the file changes each prompt caused.

## Preconditions
- At least one chat prompt and one background-agent prompt with file edits (SFT-032, SFT-038).

## Test sequence
1. **Do:** Open "Prompt history" in the right rail.
   **Expect:** Prompts from chats and background agents are listed newest first; "Select a project to see its prompts." appears with no project.
2. **Do:** Use "Search prompts or files".
   **Expect:** Only matching prompts remain; clearing restores the list.
3. **Do:** Toggle "Changes only".
   **Expect:** Only prompts with recorded file changes are shown.
4. **Do:** Expand a prompt's changed files and click "Review all".
   **Expect:** Every change opens in one diff; "No file changes recorded for this prompt." appears where empty.
5. **Do:** Open a single changed file with no recorded line changes.
   **Expect:** "No line changes were recorded for this edit." is shown as a toast.
6. **Do:** Use "Open chat" on a prompt.
   **Expect:** The originating conversation opens at the right point.
7. **Do:** Reload the app.
   **Expect:** Prompt change virtual diff tabs are restored; paging "more" loads older prompts.
8. **Do:** Click "Refresh" after a new prompt.
   **Expect:** The new prompt appears at the top and order is based on activity, not insertion.

## Variants
- Large histories: paging stays bounded and does not freeze the panel.

## Known limits
- Prompts from providers with no change capture appear without diffs.
