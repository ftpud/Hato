# SFT-047 — Start, stop, answer, text input and output

| | |
| --- | --- |
| Covers | INC-005, INC-017 · `workflow-runner`, `workflows-panel/runs.ts` |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** users can run a workflow and interact with its prompts from the panel.

## Preconditions
- A valid workflow with a `user_prompt`, a `yes_no_prompt` and a `text_input` block (SFT-046).

## Test sequence
1. **Do:** Press "Start" on the workflow.
   **Expect:** A run appears in the run list with a status and start time; the designer shows active blocks.
2. **Do:** Reach a `user_prompt` block and type "Type your answer, then Enter".
   **Expect:** The answer card accepts input and the run continues after Enter.
3. **Do:** Reach a `yes_no_prompt` block and choose Yes/No.
   **Expect:** The chosen path is taken and the other branch is not executed.
4. **Do:** Reach a `text_input` block and submit text.
   **Expect:** "Keep the run open waiting for text…" holds and the value is passed to downstream blocks.
5. **Do:** Use "Open chat" on a run block.
   **Expect:** The related agent chat opens with the correct session.
6. **Do:** Use "Copy output" on a finished run.
   **Expect:** Output is copied to the clipboard without extra formatting.
7. **Do:** Press "Stop this run" mid-run.
   **Expect:** The run stops, child processes are terminated and status becomes stopped.
8. **Do:** Use "Delete this run and its agent sessions".
   **Expect:** A confirmation is shown and associated agent sessions are removed.
9. **Do:** Restart the desktop while a run is in progress.
   **Expect:** The durable daemon run continues and the panel reconnects to it (sessions may show as waiting).

## Variants
- Runs are not durable across a *daemon* restart; verify and record that behavior separately.

## Known limits
- Meeting block `shake` requires `peer_block_id` and a non-empty message.
