# SFT-033 — ACP adapters, provider profiles and authentication

| | |
| --- | --- |
| Covers | INC-002, INC-016 · `acp`, Settings → ACP adapters |
| Platforms | All (Windows adapters marked untested) |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** users can install and authenticate the agent adapters for their providers.

## Preconditions
- Network access and the provider CLI available or installable.

## Test sequence
1. **Do:** Open Settings → ACP adapters.
   **Expect:** Claude, Codex, OpenCode and Copilot adapters are listed with Install/Update/Reinstall buttons and "Check versions".
2. **Do:** Install or update one adapter.
   **Expect:** Progress is shown and the installed version is reported; no app restart is required for the adapter itself.
3. **Do:** Create or edit a provider profile (name, executable/command, environment).
   **Expect:** The profile is saved and selectable in the chat provider picker.
4. **Do:** On Windows, read the adapter support note.
   **Expect:** "not supported … — use a WSL project" or "untested" is shown where applicable, not silently allowed.
5. **Do:** Start authentication through "Manage agents." when prompted.
   **Expect:** The "Agent authentication" modal appears with a method choice and "Launch authentication".
6. **Do:** Follow a terminal-based auth flow and type the response.
   **Expect:** "Type a response and press Enter" guidance works; "Choose another method" and "Cancel authentication" behave as named, with "Authentication cancelled." on cancel.
7. **Do:** Open the auth settings for Claude with "Use Claude subscription" on.
   **Expect:** `ANTHROPIC_API_KEY`/`ANTHROPIC_AUTH_TOKEN` are not applied; reconnecting uses subscription auth.
8. **Do:** Check plan usage for each configured provider.
   **Expect:** Claude `/usage`, Codex `/status` and OpenCode's model-free probe produce a meter value (see SFT-037).

## Variants
- Terminal auth requires a native host rebuild in some builds; if unavailable, mark Skipped with the reason.

## Known limits
- Live authenticated model sessions are not verified for every provider; record which provider was actually tested.
