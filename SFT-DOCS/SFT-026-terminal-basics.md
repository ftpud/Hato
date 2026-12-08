# SFT-026 — Terminal tabs, output, interrupt and restart

| | |
| --- | --- |
| Covers | INC-003, INC-007, INC-015 · `terminals`, `terminal-panel` |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

<!-- sft needs: fixture:repo -->

**What this proves:** users can run commands in a real PTY and manage several shells per project.

## Preconditions
- A project open; shell available on the machine.

## Test sequence
1. **Do:** Open the Terminal panel and create a new tab.
   **Expect:** A shell starts in the project root with a prompt; tabs are independent.
   <!-- sft s1: headless -->
2. **Do:** Run a command with ANSI color output and a long output stream.
   **Expect:** Colors and cursor movement render correctly and scrolling stays responsive.
   <!-- sft s2: live — color, cursor rendering and scroll responsiveness are native drawing -->
3. **Do:** Start a long-running command and press Ctrl+C.
   **Expect:** The command is interrupted; the shell remains usable.
   <!-- sft s3: headless -->
4. **Do:** Switch to another tab while a command produces output.
   **Expect:** An unread activity marker appears; no output is lost.
   <!-- sft s4: headless -->
5. **Do:** Use "Restart" on a terminal.
   **Expect:** A fresh shell starts in the same working directory; previous output is cleared as documented.
   <!-- sft s5: headless -->
6. **Do:** Close a tab, then close the panel and reopen it.
   **Expect:** Remaining tabs are reattached; "Close terminal" does not kill unrelated shells.
   <!-- sft s6: headless -->
7. **Do:** On Windows open a terminal and verify shell candidates.
   **Expect:** ConPTY works with the available shells (pwsh, powershell, cmd) and UTF-8 code page is used.
   <!-- sft s7: headless -->

## Variants
- SSH terminal: commands run on the remote machine through the daemon socket.

## Known limits
- A terminal MCP command in progress vetoes module swaps; wait for it to finish before SFT-008.
