# SFT-026 — Terminal tabs, output, interrupt and restart

| | |
| --- | --- |
| Covers | INC-003, INC-007, INC-015 · `terminals`, `terminal-panel` |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** users can run commands in a real PTY and manage several shells per project.

## Preconditions
- A project open; shell available on the machine.

## Test sequence
1. **Do:** Open the Terminal panel and create a new tab.
   **Expect:** A shell starts in the project root with a prompt; tabs are independent.
2. **Do:** Run a command with ANSI color output and a long output stream.
   **Expect:** Colors and cursor movement render correctly and scrolling stays responsive.
3. **Do:** Start a long-running command and press Ctrl+C.
   **Expect:** The command is interrupted; the shell remains usable.
4. **Do:** Switch to another tab while a command produces output.
   **Expect:** An unread activity marker appears; no output is lost.
5. **Do:** Use "Restart" on a terminal.
   **Expect:** A fresh shell starts in the same working directory; previous output is cleared as documented.
6. **Do:** Close a tab, then close the panel and reopen it.
   **Expect:** Remaining tabs are reattached; "Close terminal" does not kill unrelated shells.
7. **Do:** On Windows open a terminal and verify shell candidates.
   **Expect:** ConPTY works with the available shells (pwsh, powershell, cmd) and UTF-8 code page is used.

## Variants
- SSH terminal: commands run on the remote machine through the daemon socket.

## Known limits
- A terminal MCP command in progress vetoes module swaps; wait for it to finish before SFT-008.
