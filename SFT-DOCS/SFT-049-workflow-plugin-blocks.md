# SFT-049 — Plugin-defined workflow blocks

| | |
| --- | --- |
| Covers | INC-019 · `example-blocks`, `workflow-runner/plugin-blocks.ts`, callee-side grant |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Experimental |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** a plugin can contribute blocks that run, ask, trigger and instruct agents.

## Preconditions
- INC-019 build with `example-blocks` installed and enabled; a valid workflow.

## Test sequence
1. **Do:** Open "Add block ⌄" → Other.
   **Expect:** "Classify text", "Approval with countdown", "Ticker" and "House rules" appear under Examples.
2. **Do:** Add "Classify text", set its text and positive/negative words, and run the workflow.
   **Expect:** The run takes the positive/negative/neutral route according to the input.
3. **Do:** Add "Approval with countdown" with "Answer style" yesno, then choice.
   **Expect:** The card asks the question after the countdown and the approved/declined route is taken.
4. **Do:** Enter a value in the "Signing key (example secret)" field and run, then inspect the card and logs.
   **Expect:** The input is masked and the secret never appears in the definition, card, logs or block output.
5. **Do:** Add the "Ticker" trigger with an interval and "Stop after ticks".
   **Expect:** It fires at the interval and stops after the configured number of ticks; 0 means never.
6. **Do:** Add "House rules" with instructions and an optional MCP server command, then connect an agent block.
   **Expect:** The connected agent receives the instructions and any MCP tools from the capability block.
7. **Do:** Disable the `example-blocks` plugin while a run is open and edit the plugin source.
   **Expect:** Only that block fails with a clear message; the run and hot reload work without losing other blocks.
8. **Do:** Approve the plugin's "Lets workflows run its blocks" grant if prompted.
   **Expect:** The grant is named and audited; denying it prevents only those block calls.

## Variants
- Cloud: a block with `cloud: "none"` is hidden from Cloud, `status` shows a card and `interact` allows actions.

## Known limits
- This increment is not part of the stable release gate; run only when the experimental build is being evaluated.
