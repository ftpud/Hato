# SFT-013 — Add and use a WSL project

| | |
| --- | --- |
| Covers | INC-007, INC-018 · `projects/wslDistributions.ts`, WSL daemon |
| Platforms | Windows |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** a Windows user can work inside a WSL distribution as easily as a local folder.

## Preconditions
- Windows 10 1903+/11 x64, WSL distribution with `git` and `openssh-sftp-server`.

## Test sequence
1. **Do:** Add project → "WSL" and choose a distribution.
   **Expect:** Installed distributions are listed; an absolute Linux path is required.
2. **Do:** Add an absolute path inside the distribution and confirm.
   **Expect:** The project opens with files, Git and terminal operating inside WSL.
3. **Do:** Start a terminal and run a Linux command.
   **Expect:** Output is Linux output with correct UTF-8 and line endings; Ctrl+C interrupts.
4. **Do:** Edit a file in the editor and save it.
   **Expect:** The file is written in WSL and visible from a WSL shell.
5. **Do:** Let the WSL distribution go idle, then reattach a persistent terminal.
   **Expect:** Hato reattaches or reports clearly that the idle distribution ended the shell.
6. **Do:** Restart Hato and reopen the project.
   **Expect:** The distribution selection and path persist.

## Variants
- Native Windows folder project: tested separately in SFT-056.

## Known limits
- Windows ARM64 is not supported; the Windows daemon does not run background agents or workflows — use a WSL/SSH project for those.
