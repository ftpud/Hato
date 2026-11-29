# SFT-064 — Offline, errors, stale daemon and crash logs

| | |
| --- | --- |
| Covers | INC-004, INC-007, INC-015, INC-018 · error handling, native logging |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** failures are understandable and recoverable, and crashes leave useful evidence.

## Preconditions
- Ability to disable network, stop a daemon, and inspect `<data>/logs`.

## Test sequence
1. **Do:** Disable network and open panels that fetch data (marketplace, usage meters, Cloud).
   **Expect:** Cached state is shown with a clear offline indicator; no error dialog storm or freeze.
2. **Do:** Restore network and refresh.
   **Expect:** Panels recover without a restart.
3. **Do:** Stop the SSH daemon while a terminal and a background agent are active.
   **Expect:** Hato reports the lost connection; terminals/agents can be restarted or reattached after `hato daemon ensure`.
4. **Do:** Use a daemon older than the desktop and try to push plugins.
   **Expect:** A clear "Force upgrade" path is offered rather than a cryptic protocol error.
5. **Do:** Trigger a plugin that fails during activation.
   **Expect:** Diagnostics are listed in the Modules modal and the previously active module keeps working.
6. **Do:** Make a Git operation fail (bad remote, credentials).
   **Expect:** The error message names the operation and remote; no partial commit or push occurs.
7. **Do:** Inspect logs after an intentional panic (or from a previously crashed run).
   **Expect:** A panic hook/backtrace is recorded; on Windows, fatal exceptions are logged with a backtrace.
8. **Do:** Relaunch after the crash.
   **Expect:** The app recovers with workspace state intact and offers to reattach daemon sessions.

## Variants
- Offline marketplace should keep the installed list usable; offline chat should keep history readable.

## Known limits
- Machine policy denials are audited but are not a security sandbox (see SFT-052).
