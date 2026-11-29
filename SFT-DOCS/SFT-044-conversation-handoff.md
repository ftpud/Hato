# SFT-044 — Switch provider mid-conversation

| | |
| --- | --- |
| Covers | INC-011, INC-016 · `ai-sessions` handoff |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** a user can continue a conversation with a different provider without losing context.

## Preconditions
- Two signed-in providers (SFT-033) and a conversation with several messages (SFT-032).

## Test sequence
1. **Do:** In an active chat, switch the provider to a second configured provider.
   **Expect:** The app prepares a handoff summary rather than starting an empty chat.
2. **Do:** Send a follow-up that depends on earlier context.
   **Expect:** The new provider answers using the handed-off summary; earlier messages remain visible as history.
3. **Do:** Inspect the boundary between old and new messages.
   **Expect:** A clear marker or boundary indicates the provider change; no message is duplicated across providers.
4. **Do:** Switch back to the first provider and continue.
   **Expect:** The original provider session is still available via "Provider sessions" (SFT-034).
5. **Do:** Repeat with a long conversation exceeding the documented limits.
   **Expect:** The handoff is bounded (12 messages / 14k characters / 4k per message) and the user is told it is a summary, not full model state.
6. **Do:** Switch provider while a turn is still streaming.
   **Expect:** Hato waits or stops the turn cleanly; no tool call is left orphaned.

## Variants
- Cross-machine: handoff between a local provider and a provider on an SSH workspace.

## Known limits
- The handoff carries a bounded summary, not provider model state; exact context may differ between models.
