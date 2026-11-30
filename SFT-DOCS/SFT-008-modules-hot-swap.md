# SFT-008 — Modules panel and hot swap

| | |
| --- | --- |
| Covers | INC-001, INC-006 · `module-dev`, `workspace-layout` Modules modal |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

<!-- sft needs: fixture:repo, fixture:repo-copy, source-checkout -->

**What this proves:** a user can inspect, rebuild, activate and roll back a module without restarting the app.

## Preconditions
- Source/dev checkout with module sources available, or a build that ships saved module builds.

## Test sequence
1. **Do:** Open Modules from the left rail's account menu.
   **Expect:** The "Modules (hot-swappable TypeScript)" modal lists modules with build numbers and a Rescan action.
   <!-- sft s1: headless -->
2. **Do:** Expand a module and read its description and logs.
   **Expect:** Build number, capabilities and recent logs are shown; an error dropdown appears for failing modules.
   <!-- sft s2: headless -->
3. **Do:** Change one module's source in a dev checkout (for example a panel title), then click "Build & activate" in the modal.
   **Expect:** A success status appears and the change shows in the UI without an app restart.
   <!-- sft s3: headless -->
4. **Do:** Open an editor tab and a terminal, then activate the module again.
   **Expect:** Kernel-owned resources such as editor state and terminals survive the swap.
   <!-- sft s4: headless -->
5. **Do:** Click "Rollback" for that module.
   **Expect:** The previous build is restored and the UI returns to its prior behavior.
   <!-- sft s5: headless -->
6. **Do:** Use "Rescan" and then "Force" on a module with a running call.
   **Expect:** Rescan reports differences; Force warns that it interrupts active calls before proceeding.
   <!-- sft s6: headless -->
7. **Do:** Switch a module between Bundled and Updated (saved) build in the version selector.
   **Expect:** The selected build takes effect without rebuilding the app.
   <!-- sft s7: headless -->

## Variants
- Compiler error: activation is refused, "Active modules were kept. Compiler diagnostics are listed below." appears with the diagnostics, and the active module keeps working.

## Known limits
- A build alone does not activate anything. Native/first-party grant changes require an app rebuild and restart.
