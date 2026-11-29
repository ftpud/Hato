# SFT-018 — Enable language servers and install dependencies

| | |
| --- | --- |
| Covers | INC-009 · `language-service`, `language-tools`, `language-status` |
| Platforms | All (per-OS install hints) |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** a user can turn on language support and install what it needs on the right machine.

## Preconditions
- A TypeScript/JavaScript project; optionally a Java project with a JDK.

## Test sequence
1. **Do:** Open the bottom "lng-srv" item.
   **Expect:** "Languages for this workspace" lists available providers with a ✓ for enabled ones and a phase label.
2. **Do:** Enable a provider from that menu.
   **Expect:** "Treat this workspace as a <name> project" is reflected in the menu and server status changes.
3. **Do:** Open "Language services" from the language status or project settings.
   **Expect:** The modal shows servers, "Choose workspace folder", "Apply and restart", "Restart server", "Rebuild server index" and "Read server log".
4. **Do:** On a machine without the dependency, click "Check dependencies" and then "Install missing dependencies".
   **Expect:** Per-workspace progress is shown; success enables the server, failure gives a clear reason.
5. **Do:** Use "Browse folders." / "Use this folder" to set a project folder for the server.
   **Expect:** The chosen folder is applied after "Apply and restart" and survives a desktop restart.
6. **Do:** Use "Symbols…" with scope Project and Current file.
   **Expect:** "Find a class, method or field." returns results and selecting one jumps to the symbol.
7. **Do:** In Settings → Languages set "Keep recent servers running" and change "Language server executable".
   **Expect:** The setting persists and the executable hint matches the current OS.

## Variants
- SSH workspace: install and restart servers on the workspace machine, not the desktop; note that servers are not persisted in the daemon while disconnected.
- Java: import Maven/Gradle projects from "Java project" settings and verify JDTLS starts.

## Known limits
- Definition for URIs outside the workspace is not supported; editor squiggles, rename and refactoring are not implemented.
