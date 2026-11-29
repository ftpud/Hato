# SFT-030 — Create and use a browser session

| | |
| --- | --- |
| Covers | INC-014 · `browser`, `browser-panel` |
| Platforms | macOS, Windows |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** a user can create a persistent browser session and work in it directly in Hato.

## Preconditions
- Browser plugin installed from the marketplace (SFT-058).

## Test sequence
1. **Do:** Open the Browser panel and create a "New session" on "This computer".
   **Expect:** The create modal offers name, start URL, dimensions, executable and toggles; `about:blank` is the default start URL.
2. **Do:** Name it "QA browser", keep cookies enabled, and start it.
   **Expect:** A live surface appears with pointer, wheel and keyboard input working.
3. **Do:** Use the address bar "Search or enter address" for a known HTTP site.
   **Expect:** The page loads; tabs can be opened/closed and history works forward/back/reload.
4. **Do:** Sign in to a site, stop the session and start it again.
   **Expect:** With "Keep cookies and logins between launches" on, the sign-in persists.
5. **Do:** Turn on "Also show a real browser window" and start a second session.
   **Expect:** A visible browser window appears and shares the session state.
6. **Do:** Create a session from an "Existing DevTools endpoint" with a `ws://` endpoint.
   **Expect:** Validation accepts ws/wss/http/https endpoints and rejects malformed input.
7. **Do:** Toggle "Agents and workflows may use this session" and reopen settings.
   **Expect:** The toggle persists and is reflected in the agent tool list.

## Variants
- Workspace-machine session over SSH: verify the panel connects through the daemon.

## Known limits
- Browser sessions on Cloud machines are not supported yet; do not test there.
