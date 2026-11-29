# SFT-008 — Modules panel and hot swap

| | |
| --- | --- |
| Covers | INC-001, INC-006 · `module-dev`, `workspace-layout` Modules modal |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** a user can inspect, rebuild, activate and roll back a module without restarting the app.

## Preconditions
- Source/dev checkout with module sources available, or a build that ships saved module builds.

## Test sequence
1. **Do:** Open the Modules button in the top bar.
   **Expect:** The "Modules (hot-swappable TypeScript)" modal lists modules with build numbers and a Rescan action.
2. **Do:** Expand a module and read its description and logs.
   **Expect:** Build number, capabilities and recent logs are shown; an error dropdown appears for failing modules.
3. **Do:** Change one module's source in a dev checkout (for example a panel title), then click "Build & activate" in the modal.
   **Expect:** "Active modules were kept. Compiler diagnostics are listed below." appears and the change shows in the UI without an app restart.
4. **Do:** Open an editor tab and a terminal, then activate the module again.
   **Expect:** Kernel-owned resources such as editor state and terminals survive the swap.
5. **Do:** Click "Rollback" for that module.
   **Expect:** The previous build is restored and the UI returns to its prior behavior.
6. **Do:** Use "Rescan" and then "Force" on a module with a running call.
   **Expect:** Rescan reports differences; Force warns that it interrupts active calls before proceeding.
7. **Do:** Switch a module between Bundled and Updated (saved) build in the version selector.
   **Expect:** The selected build takes effect without rebuilding the app.

## Variants
- Compiler error: activation is refused, diagnostics are listed, the active module keeps working.

## Known limits
- A build alone does not activate anything. Native/first-party grant changes require an app rebuild and restart.
