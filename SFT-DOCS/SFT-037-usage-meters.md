# SFT-037 — Plan usage meters

| | |
| --- | --- |
| Covers | INC-002, INC-016 · `claude-usage`, `codex-usage`, `opencode-usage`, `sidebar` |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** users can see remaining plan allowance for each provider in the bottom bar and rail.

## Preconditions
- Provider profiles signed in (SFT-033).

## Test sequence
1. **Do:** Look at the bottom bar for Claude and Codex usage meters.
   **Expect:** Each meter shows a value for the configured provider with a tooltip describing the probe command (`/usage`, `/status`).
2. **Do:** For Claude, run a live chat and watch the meter.
   **Expect:** "Live Claude chats also update the meter." holds true after the turn.
3. **Do:** For OpenCode, trigger its usage probe without an ACP session.
   **Expect:** The model-free workspace API probe works and does not start a model request.
4. **Do:** In the right rail's meter display choose to show remaining instead of used.
   **Expect:** The label and tooltip change to "plan usage (remaining shown)" and the value is consistent with the bottom bar.
5. **Do:** Sign out of one provider and refresh.
   **Expect:** That meter stops reporting or shows a clear signed-out state; other meters keep working.
6. **Do:** Restart the app.
   **Expect:** Meters repopulate without a manual refresh.

## Variants
- Offline: meters keep the last known value or show unavailable, without an error toast storm.

## Known limits
- Codex usage parsing may be null; the meter should show that honestly rather than zero.
