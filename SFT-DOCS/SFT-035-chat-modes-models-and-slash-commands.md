# SFT-035 — Chat modes, models, slash commands, images and skills

| | |
| --- | --- |
| Covers | INC-016 · `ai/commands.ts`, `ai-sessions` |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** the composer's controls change agent behavior predictably.

## Preconditions
- A live chat session (SFT-032).

## Test sequence
1. **Do:** Open the mode picker and try "Ask (default)", "Auto-approve low-risk" and "Autopilot (explicit opt-in)".
   **Expect:** Each mode is selectable; Autopilot requires explicit opt-in and is visibly indicated.
2. **Do:** Open "Model" and search "Search models".
   **Expect:** Available models are listed; "No matching models" appears for an unknown query and selection changes the model for the next turn.
3. **Do:** Type `/` and choose a slash command.
   **Expect:** Matching commands are filtered with descriptions; choosing one inserts a normal prompt token without sending it.
4. **Do:** Press Enter and observe the send behavior after insertion.
   **Expect:** The token is sent only when the user sends the message, not on selection.
5. **Do:** Attach a PNG and a non-image file.
   **Expect:** Only supported image types attach; unsupported files are rejected with a clear message.
6. **Do:** Use the skills insert action.
   **Expect:** Available skills are listed; "No skills here. Add them to .agents/skills or the Library." appears when empty, and inserting adds a reference.
7. **Do:** Use the tool/MCP list and toggle a connected server off.
   **Expect:** "Loading tools." and "This server exposes no tools." are accurate; toggling removes that server's tools from the next turn.

## Variants
- Two-row composer layout: verify it appears where documented and does not clip on narrow windows.

## Known limits
- Slash commands are provider-dependent; only test commands offered in the picker.
