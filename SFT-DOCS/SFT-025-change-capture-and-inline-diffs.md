# SFT-025 — Change capture and inline diffs in chat

| | |
| --- | --- |
| Covers | INC-011, INC-012 · `files/change-capture.ts`, `ai-sessions` |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** edits made by an agent are recorded and can be reviewed in the chat and history.

## Preconditions
- An authenticated ACP provider (SFT-033) and a project with a file to edit.

## Test sequence
1. **Do:** In Settings → Change history enable "Capture project changes".
   **Expect:** Capture starts for the current project; retention and size options are visible.
2. **Do:** Ask the agent to edit a file and send the prompt.
   **Expect:** The tool card shows the edit and, with "Show inline diffs" on, the changed lines appear in the chat.
3. **Do:** Turn "Show inline diffs" off and repeat.
   **Expect:** Only the tool card text is shown; no inline diff is rendered.
4. **Do:** Open Prompt history (SFT-043) for that prompt.
   **Expect:** The changed file is listed and "Review all" opens every change in one diff.
5. **Do:** Change "Keep changes for" and "Maximum history per project", then click "Clear history" / "Clear captured history".
   **Expect:** Old captures are pruned or cleared; the action asks for confirmation and reports the result.
6. **Do:** Edit a file outside Hato while capture is on.
   **Expect:** The shell edit is captured with a correct Git-based diff.
7. **Do:** Restart the app.
   **Expect:** Captured history within retention limits is still available.

## Variants
- Text files over the documented size limit are skipped with a clear note.

## Known limits
- Change capture is local; it is not synced to Cloud as file content.
