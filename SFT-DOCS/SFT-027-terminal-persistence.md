# SFT-027 — Persistent local and SSH terminals

| | |
| --- | --- |
| Covers | INC-004, INC-007, INC-015 · `terminals`, `remote-runtime` |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** shells survive disconnects and app restarts when the user opts in.

## Preconditions
- Local daemon installed (SFT-050); an SSH project with a remote daemon (SFT-012).

## Test sequence
1. **Do:** In Settings → Terminals enable "Keep local terminals running after quitting".
   **Expect:** The setting is described as daemon-local reattach and persists across restart.
2. **Do:** Open a local terminal, start a long-running command, quit Hato and relaunch it.
   **Expect:** Reopening the terminal reattaches to the same shell and command output.
3. **Do:** Enable "Keep SSH terminals running on the server".
   **Expect:** The description explains shells run in the daemon on the remote machine and survive disconnects.
4. **Do:** Open an SSH terminal, disconnect the desktop, reconnect and reopen the terminal.
   **Expect:** The shell reattaches with its state intact.
5. **Do:** Run `hato daemon status` (or the Remote runtime panel) while shells are active.
   **Expect:** The daemon reports running and the attached sessions are listed.
6. **Do:** Stop the daemon intentionally and reopen the terminal.
   **Expect:** Hato reports that the shell is gone and offers to start a fresh one; no silent hang.

## Variants
- WSL: an idle distribution can end persistent shells; verify the error is clear rather than a frozen terminal.

## Known limits
- Windows native daemon does not host background agents or workflows; use WSL/SSH for those.
