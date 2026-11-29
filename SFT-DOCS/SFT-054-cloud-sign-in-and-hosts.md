# SFT-054 — Cloud sign-in, enrollment and host approval

| | |
| --- | --- |
| Covers | INC-013 · `cloud`, `cloud-panel`, kernel Cloud CLI |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** a user can connect Hato to a Cloud server and approve a host safely.

## Preconditions
- A Hato Cloud server; a Unix host that can run `hato cloud enroll`.

## Test sequence
1. **Do:** Open the Cloud panel and inspect the server setting.
   **Expect:** A default server is shown and can be changed with "Save"/"Cancel"; invalid URLs are rejected.
2. **Do:** Sign in.
   **Expect:** "Finish signing in in your browser." with "Opens your browser" and "Cancel" is shown; completing the device authorization signs the desktop in.
3. **Do:** On a host run `hato cloud enroll --server <url>` with output to a claim file.
   **Expect:** The command prints a device code / claim that the desktop can enter.
4. **Do:** In the Cloud panel use "Enter code" and approve the pending enrollment.
   **Expect:** "Approve a machine that ran `hato cloud enroll`" accepts the code; a fingerprint tooltip is available and the host appears in inventory.
5. **Do:** Deny a second enrollment.
   **Expect:** The host is not added and the denial is audited.
6. **Do:** Run `hato cloud connect` under `supervise` on the host.
   **Expect:** The host stays online across a `hatod` restart and shows as connected.
7. **Do:** Revoke a device from the server and reconnect.
   **Expect:** The revoked device is cut off with a clear signed-out state.
8. **Do:** Use "Via SSH" to add a host by SSH profile.
   **Expect:** "Install Hato on a machine you reach over SSH and connect it" completes and the host is enrolled.

## Variants
- Windows desktop uploads its own `hato.exe` to the host; enroll/connect commands are Unix-only on the host.

## Known limits
- The relay identity is pinned; a certificate change is refused, not silently trusted.
