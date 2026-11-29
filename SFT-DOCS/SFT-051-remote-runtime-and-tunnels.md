# SFT-051 — Remote daemon, plugin push and port forwarding

| | |
| --- | --- |
| Covers | INC-004, INC-007, INC-015 · `remote-runtime`, `remote-panel` |
| Platforms | SSH, WSL |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** users can install, update and control the daemon on a remote machine and forward ports.

## Preconditions
- SSH or WSL project with a reachable machine (SFT-012/SFT-013).

## Test sequence
1. **Do:** In Settings → Remote runtime enable "Start the Hato daemon when an SSH workspace is selected".
   **Expect:** The description explains a small copy installs in `~/.hato`; selecting the workspace installs/connects it.
2. **Do:** Open the "Remote runtime" panel and read daemon status.
   **Expect:** "The Hato daemon is not running on this machine…" appears before install; after install it shows running with a version.
3. **Do:** Use "Start daemon" / "Stop" and verify with `hato daemon status` on the host.
   **Expect:** Panel and host agree about the daemon state.
4. **Do:** Use "Update"/"Send" to push plugins, then "Force update" with its confirmation.
   **Expect:** The tooltip warns that running agents and workflow runs stop and must reconnect; the push completes and plugins match the desktop.
5. **Do:** Look at "Plugins on the server" and "Stop them" for disallowed plugins.
   **Expect:** Denied plugins are listed with reasons (for example `not supported on <OS>`) and can be stopped.
6. **Do:** Use "Forward port" / "Quick forward" for a service on the host.
   **Expect:** "Reach a service running on the server … as if it were on this computer." holds and the tunnel stops when removed.
7. **Do:** Inspect "Recently refused" after a denied action.
   **Expect:** Refusals are listed with reasons and can be cleared.
8. **Do:** Restart the desktop and reopen the panel.
   **Expect:** Tunnels and machine settings are restored or explicitly reported as stopped.

## Variants
- Older daemon: "Force upgrade" upgrades the remote copy; verify agents reconnect afterward.

## Known limits
- Replacing the daemon interrupts active agents and workflows; schedule this test accordingly.
