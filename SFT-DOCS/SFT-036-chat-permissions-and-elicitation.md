# SFT-036 — Tool permissions, elicitation and MCP reconnect

| | |
| --- | --- |
| Covers | INC-001, INC-016 · `ai/elicitation.ts`, `acp` |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** agent requests for tools and structured input are handled safely and clearly.

## Preconditions
- A live chat with a provider that requests tool permissions.

## Test sequence
1. **Do:** Ask the agent to run a command that needs permission while in Ask mode.
   **Expect:** Hato's native approval prompt appears with the command and working directory; Autopilot does not bypass this native prompt.
2. **Do:** Approve, then deny a similar request.
   **Expect:** The approved action runs; the denied action is reported to the agent and no further work is attempted.
3. **Do:** Trigger an elicitation request with a simple JSON Schema form.
   **Expect:** A modal titled from the schema (or "Agent requests input") shows Accept/Decline/Cancel and validated fields.
4. **Do:** Submit invalid values (out-of-range, wrong enum) in the elicitation form.
   **Expect:** Validation blocks submission with a clear message; no malformed value reaches the agent.
5. **Do:** Trigger a schema with unsupported constructs.
   **Expect:** It is rejected with an explanatory error rather than rendering a broken form.
6. **Do:** Add or change an MCP server while a chat is open.
   **Expect:** "Reconnect to apply MCP changes" / "Reconnect" is shown; after reconnect the new tools appear.
7. **Do:** Click "Hato tools not responding after a restart?" → "Reconnect MCPs".
   **Expect:** MCP reconnects and the tool list reloads without losing the conversation.

## Variants
- Background agents have an "unsupported" approval fallback; verify it reports clearly rather than hanging.

## Known limits
- Elicitation supports a safe subset of JSON Schema; patterns and types outside it are rejected by design.
