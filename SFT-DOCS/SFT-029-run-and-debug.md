# SFT-029 — Run, debug, breakpoints, stepping and variables

| | |
| --- | --- |
| Covers | INC-012 · `run`, `debug`, `run-bar`, `run-panel`, `debug-panel`, `viewer/debug-gutter.ts` |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** a user can run a configuration and debug it with breakpoints and variable inspection.

## Preconditions
- A saved run configuration (SFT-028); debug adapter installed if prompted.

## Test sequence
1. **Do:** Choose a configuration in the Run bar and press Run.
   **Expect:** The Run panel opens a tab with streamed ANSI output.
2. **Do:** Press Stop, Restart and Run again.
   **Expect:** Each control acts on the correct session; errors show clear toasts ("Could not start…", "Could not stop…").
3. **Do:** Set a breakpoint in the editor gutter, including a conditional and a log-message breakpoint.
   **Expect:** Breakpoints are shown in the Debug panel and persist per workspace after restart.
4. **Do:** Press Debug and wait for the breakpoint.
   **Expect:** Execution pauses; threads/frames, scopes and variables are populated.
5. **Do:** Step over, into and out; use "Step into which call?" when several calls share a line.
   **Expect:** The correct frame is selected; "No calls on this line to step into." appears where appropriate.
6. **Do:** Add a watch expression, copy a value and use the debug console REPL.
   **Expect:** Watches update after stepping; "Expression — Enter to evaluate" works while paused.
7. **Do:** Use "Drop frame (restart from here)" and continue.
   **Expect:** Execution restarts from the selected frame with variables restored to that scope.
8. **Do:** Toggle caught/uncaught exception filters and click a stack frame in Run output.
   **Expect:** Filtering changes pause behavior; frames open the source in the editor.
9. **Do:** Right-click a breakpoint and use Disable/Enable/Remove/Remove all.
   **Expect:** The breakpoint list updates correctly.

## Variants
- Java: JDWP attach and `vscode.java.startDebugSession` work; JS/TS uses js-debug.

## Known limits
- Unimplemented DAP commands report "<command> is not supported by Hato" instead of failing silently.
