# SFT-034 — Provider sessions: new, resume, load, fork, close, delete

| | |
| --- | --- |
| Covers | INC-016 · `acp`, `ai-sessions` |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** a user can manage the provider-side sessions behind Hato chats.

## Preconditions
- At least one chat with a real provider session (SFT-032).

## Test sequence
1. **Do:** Open "Provider sessions" from the chat panel.
   **Expect:** The modal shows sessions with search "Search sessions or providers.", "New session", "Reload" and "Resume".
2. **Do:** Use "New session" and send a message.
   **Expect:** A new provider session is created and appears in the list.
3. **Do:** Close Hato, relaunch and use "Resume" on the earlier session.
   **Expect:** Hato prefers `session/resume` and restores the conversation; a fallback to `session/load` is transparent if resume is unsupported.
4. **Do:** Use "Load" on a session that cannot be resumed.
   **Expect:** The transcript is replayed with correct markers and no duplicated messages.
5. **Do:** Use "Fork" on a session and ask a different question in the fork.
   **Expect:** The fork has its own history; the original remains unchanged.
6. **Do:** Use "Close" and then "Delete" on a fork.
   **Expect:** "Delete this provider session?" is shown; after confirming the session is gone from the list.
7. **Do:** Reload the list and switch providers.
   **Expect:** Sessions are grouped/filtered by provider and the search field narrows correctly.

## Variants
- Reconnect after cancelling a turn: pending permission requests settle and no stale session is left.

## Known limits
- Provider-side capabilities vary; see docs/ACP_CAPABILITIES.md before asserting a specific option exists.
