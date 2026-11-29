# SFT-012 — Add and use an SSH project

| | |
| --- | --- |
| Covers | INC-007, INC-015 · `projects-panel/add-project.ts`, SSH host adapter |
| Platforms | All (needs a reachable SSH host) |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** a remote folder works like a local project, including files, Git and terminals.

## Preconditions
- SSH host with a test account; host key present in `known_hosts` for one test, unknown for another.

## Test sequence
1. **Do:** Add project → "SSH host"; enter host, user, port and an absolute remote path; use "Connect & add".
   **Expect:** Connection succeeds and the remote folder becomes a workspace.
2. **Do:** Connect to a host whose key is unknown.
   **Expect:** A native prompt shows the SHA256 fingerprint with accept/reject; rejecting cancels the connection.
3. **Do:** Connect to a host whose key has changed.
   **Expect:** The connection is always rejected with a clear warning; no silent acceptance.
4. **Do:** Use key, agent and password authentication in turn.
   **Expect:** Each method works where configured; password login appears only on a user gesture and otherwise reports `ENEEDAUTH`.
5. **Do:** Open Files, Git changes and a terminal on the SSH project.
   **Expect:** All operate on the remote machine; commands and PTYs go through the daemon socket.
6. **Do:** Disconnect the desktop, keep the daemon running, then reconnect and reopen the terminal.
   **Expect:** The terminal reattaches with its output intact (see SFT-027).
7. **Do:** Open up to 16 connections to one machine and try one more.
   **Expect:** Existing connections work; limits are reported clearly rather than hanging.
8. **Do:** Use local port forwarding to a service on the host.
   **Expect:** The local port reaches the remote service and stops when forwarding is removed.

## Variants
- `~/.ssh/config` aliases and ProxyJump are intentionally not read: use explicit host/user/port/path.

## Known limits
- Host/user certificates are unsupported; passphrase keys work only through an agent.
