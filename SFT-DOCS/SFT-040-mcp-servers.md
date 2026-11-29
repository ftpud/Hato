# SFT-040 — Add MCP servers, sign in and use tools

| | |
| --- | --- |
| Covers | INC-004, INC-005, INC-016 · `mcp-auth`, `mcp-panel` |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** users can extend agents with MCP servers, including OAuth sign-in.

## Preconditions
- A test OAuth MCP server (or a preset such as Linear/Notion) and a local command server.

## Test sequence
1. **Do:** Open the "MCP servers" panel and read the intro.
   **Expect:** "Give your agents more tools" and presets Linear, Notion, Sentry, Context7, GitHub and Filesystem are shown with their auth hints.
2. **Do:** Add a local command server via "Add MCP server" → "Local command".
   **Expect:** The command is accepted and the server appears in the list with its tools.
3. **Do:** Add a remote HTTPS server with "OAuth - sign in with browser".
   **Expect:** "Save & sign in" opens the browser; PKCE + loopback redirect complete and state shows "Signed in".
4. **Do:** Use "Copy sign-in link" when no browser opens.
   **Expect:** The link can be pasted into a browser and completes sign-in.
5. **Do:** Open "Tools · <name>" and filter tools.
   **Expect:** The tool list is accurate; "Server is reachable and accepts requests without signing in." appears for servers without auth.
6. **Do:** Sign out, then sign in again.
   **Expect:** Tokens are cleared on sign out and refreshed correctly on the next sign-in.
7. **Do:** Use "Import"/"Paste config" with Claude, Cursor and VS Code format snippets.
   **Expect:** Several servers are added at once with their commands and env preserved.
8. **Do:** Duplicate and remove a server.
   **Expect:** "Remove MCP server?" confirms; other servers keep their settings.
9. **Do:** Connect to a legacy SSE server and try to list tools.
   **Expect:** A clear message says listing tools is not supported for legacy SSE (documented limitation).

## Variants
- Bearer-token auth and "Available to agents" toggle behave as named.

## Known limits
- Only servers that are online can list tools; offline servers report their state without blocking the panel.
