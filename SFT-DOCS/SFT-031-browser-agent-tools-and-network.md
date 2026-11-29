# SFT-031 — Agent browser tools and network log

| | |
| --- | --- |
| Covers | INC-014 · `browser/tools.ts`, `browser-panel` Network tab |
| Platforms | macOS, Windows |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** agents can drive a browser session and the user can review what happened and what was fetched.

## Preconditions
- A browser session created in SFT-030 and enabled for agents.

## Test sequence
1. **Do:** Ask an agent to list browser sessions, navigate to a test page and read visible text.
   **Expect:** `browser_sessions`, `browser_navigate` and `browser_text` return correct results and the panel shows the page.
2. **Do:** Ask the agent to list elements, click a control, type text and choose a dropdown option.
   **Expect:** `browser_elements`, `browser_click`, `browser_type` and `browser_select` act on the intended targets; a `dryRun` target check reports failures without clicking.
3. **Do:** Ask for a screenshot and inspect the returned image.
   **Expect:** `browser_screenshot` shows the current page; image budget warnings appear when too large.
4. **Do:** Ask for tabs management, history, hover, key press, scroll and wait.
   **Expect:** Each command changes the session as named; `browser_wait` returns when content appears or times out.
5. **Do:** Run a `browser_batch` with several ordered steps.
   **Expect:** Steps execute in order and a failing step stops the batch with a clear message.
6. **Do:** Open the panel's "Network" tab and filter with "Filter: URL, xhr, fetch, POST.".
   **Expect:** Requests appear with status and timing; selecting one shows request details and response body.
7. **Do:** Check the console log after a page error and use "Review in Settings" → "Open commands".
   **Expect:** `browser_console` reports the error and the command allow-list opens in Settings.

## Variants
- Use a session on an SSH workspace machine; verify commands run on that machine.

## Known limits
- Screenshot quality may be reduced by macOS Screen Recording permission; note it if skipped.
