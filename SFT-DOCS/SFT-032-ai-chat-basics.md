# SFT-032 — AI chat basics: new chat, streaming, stop, history

| | |
| --- | --- |
| Covers | INC-002, INC-016 · `ai`, `ai-sessions`, `acp` |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** a user can hold a working chat with an ACP provider and recover its history.

## Preconditions
- At least one provider profile configured and signed in (SFT-033).

## Test sequence
1. **Do:** Open the AI / ACP panel and start a new chat.
   **Expect:** "AI Chat" opens with an empty composer and a provider/model selector; no stale session is shown.
2. **Do:** Send a simple question.
   **Expect:** The response streams into the transcript; a stop control is available while streaming.
3. **Do:** Press "Stop" mid-response.
   **Expect:** The turn ends cleanly with no partial tool call left pending.
4. **Do:** Send a follow-up and reload the app.
   **Expect:** The conversation and both messages are restored.
5. **Do:** Open "Sessions" and search "Search sessions or providers.".
   **Expect:** The chat appears in the list; unrelated sessions are filtered out.
6. **Do:** Delete a chat from Sessions.
   **Expect:** "Delete this chat and its saved history?" is shown; Cancel keeps it, Delete removes it.
7. **Do:** Send a message with an image attached, then remove an attachment before sending.
   **Expect:** PNG/JPEG/WebP/GIF are accepted; the remove control clears the attachment.
8. **Do:** Drag the composer divider.
   **Expect:** The input area resizes and the size persists for the session.

## Variants
- Offline: the composer reports a connection problem instead of hanging; history remains readable.

## Known limits
- Provider availability varies; a signed-in account is required for a live model turn (see docs/ACP_CAPABILITIES.md).
