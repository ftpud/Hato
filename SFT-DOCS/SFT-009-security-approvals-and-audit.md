# SFT-009 — Native approvals, auto-approve and audit log

| | |
| --- | --- |
| Covers | INC-001, INC-012, INC-018 · kernel grants, `grants/first-party.json` |
| Platforms | All (Windows policy details are Experimental) |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** capability requests are shown in trusted native UI and are auditable.

## Preconditions
- A plugin or action that requests a new grant (for example installing a plugin or starting a background agent).

## Test sequence
1. **Do:** Trigger an action that needs a new capability, such as starting a background agent.
   **Expect:** An OS-native Hato dialog appears with the requesting module, the capability and an allow/deny choice. No fake in-app prompt imitates it.
2. **Do:** Deny the request.
   **Expect:** The action fails with a clear "permission denied" message; no partial work is left behind.
3. **Do:** Trigger the same action again and approve it.
   **Expect:** The action proceeds; the grant is remembered according to its scope.
4. **Do:** Open `<data>/logs/audit.log` and find the two decisions.
   **Expect:** Both are recorded with timestamp, requester, capability and outcome; no secrets or prompt content are logged.
5. **Do:** In Settings → Security enable "Automatically approve all security requests".
   **Expect:** A native confirmation is required; the window chrome shows a visible indicator while it is on.
6. **Do:** Trigger another new grant with auto-approve on, then turn the setting off again.
   **Expect:** The grant is approved and audited; the chrome indicator clears when the setting is off.
7. **Do:** Try to make a module draw a UI node that resembles an approval dialog.
   **Expect:** Module UI cannot impersonate the trusted prompt; restrictions are enforced by the kernel.

## Variants
- Windows: denied path names and DOS device names are rejected by the kernel even if a module asks.

## Known limits
- Autopilot mode affects agent tool permissions only, never native approvals.
