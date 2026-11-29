# SFT-052 — Machine policy limits and denied capabilities

| | |
| --- | --- |
| Covers | INC-018 · `kernel/src/host_policy.rs`, `remote-runtime/policy.ts` |
| Platforms | SSH, WSL |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Experimental |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** a machine owner can limit what plugins and agents may do on that machine.

## Preconditions
- Remote daemon installed (SFT-051) with admin capability on the test machine.

## Test sequence
1. **Do:** Open the machine policy controls in the Remote runtime panel; choose "Unlimited".
   **Expect:** All capabilities are allowed and the panel says policy is enforced by the daemon.
2. **Do:** Set "Read-only" and try to edit a file from an agent.
   **Expect:** The edit is denied and audited; "Recently refused" records the reason.
3. **Do:** Set an allowed-plugin list and try to use a plugin not on it.
   **Expect:** The plugin is stopped or cannot run on that machine with a clear reason.
4. **Do:** Set "Max processes" and "Max terminals" to low values and try to exceed them.
   **Expect:** New processes/terminals are refused with an explicit limit message; existing ones keep running.
5. **Do:** Set "Idle terminal timeout" to 15 min and leave a terminal idle.
   **Expect:** The terminal is cleaned up at the timeout; "Never" disables cleanup.
6. **Do:** Set "Agent concurrency" to 1 and start two agents.
   **Expect:** The second waits or is refused according to the policy, not silently started.
7. **Do:** Deny capability kinds such as "Run commands", "Edit files", "Fetch from the web" and try each from an agent.
   **Expect:** Each action is refused on the workspace machine and audited.
8. **Do:** Set a memory limit from "Take away from every plugin".
   **Expect:** Limits apply on Linux/Windows; on macOS the UI says "Not available on macOS".
9. **Do:** Make the policy file unreadable and restart the daemon.
   **Expect:** Policy fails closed rather than silently allowing everything.

## Variants
- Tightening policy is not retroactive to already-connected desktops; verify with a fresh connection.

## Known limits
- This is not a sandbox: agent shell commands run as the same user and can read the policy file or reach the daemon socket.
