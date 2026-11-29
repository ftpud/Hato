# SFT-056 — Windows installation, native folders and WSL

| | |
| --- | --- |
| Covers | INC-007, INC-018 · `docs/WINDOWS.md`, release packaging |
| Platforms | Windows |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable (native folders Experimental) |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** the Windows build installs and works on supported systems, with clear limits.

## Preconditions
- Windows 10 1903+ or 11 x64 with Direct3D 11; release ZIP downloaded.

## Test sequence
1. **Do:** Unzip `Hato-<version>-windows-x86_64.zip` and run `Hato\hato.exe`.
   **Expect:** The app starts; SmartScreen warning is expected for an unsigned package and is documented.
2. **Do:** Verify data location.
   **Expect:** Data is written under `%APPDATA%\Hato` (including sqlite, plugins, runtime, logs).
3. **Do:** Add a native Windows folder as a project.
   **Expect:** Files, Git, terminal and editor work; native folders are marked experimental, so record any gap separately.
4. **Do:** Install Git for Windows, Node/npm and Python 3, then run a JS and a Java configuration.
   **Expect:** Tool detection works; missing tools produce install hints rather than crashes.
5. **Do:** Add a WSL project (SFT-013) and a WSL SSH project.
   **Expect:** WSL and SSH-to-Linux projects work end to end.
6. **Do:** Start the app from Explorer in a folder and then with `--root <path>`.
   **Expect:** Explorer launch does not auto-add a project; `--root` opens the folder as a workspace.
7. **Do:** Verify ARM64 is refused.
   **Expect:** A clear unsupported-platform message rather than a crash.
8. **Do:** Check the Windows daemon.
   **Expect:** `hatod.exe` runs with a same-user socket check and content-named copies; background agents/workflows are not available there (use WSL/SSH).
9. **Do:** Inspect native exception logging after a deliberate crash test (if permitted).
   **Expect:** Windows fatal exceptions and panics are written with a backtrace to the log.

## Variants
- Cross-build debug binaries cannot render; verify only release builds for visual checks.

## Known limits
- SSH-to-Windows hosts, Cloud connector on the Windows daemon and named-pipe triggers are not verified/supported.
