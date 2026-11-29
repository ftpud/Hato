# SFT-055 — Cloud projects, open, activity and revocation

| | |
| --- | --- |
| Covers | INC-013, INC-016 · `cloud`, `cloud-activity`, `cloud-panel` |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** remote work stays scoped to the project and its activity can be observed.

## Preconditions
- At least one enrolled and connected host (SFT-054); a local project.

## Test sequence
1. **Do:** In the Cloud panel open the hosts/projects inventory.
   **Expect:** Enrolled hosts and their projects are listed with connection state.
2. **Do:** Use "Add project" with an absolute path on a host.
   **Expect:** Validation requires an absolute path; the project registers with the same workspace id as a local project.
3. **Do:** "Open" a Cloud project and work with files, Git and a terminal.
   **Expect:** Files and processes are limited to that project; paths outside it are refused.
4. **Do:** Use "Move to Hato Cloud" on a local project.
   **Expect:** The dialog explains that agents, chats, workflows, tasks and settings stay with the project; the move completes.
5. **Do:** Start a background agent on the Cloud project and view its activity remotely.
   **Expect:** Activity shows coarse state, names and timestamps only — no prompts, output, file contents, paths or environment.
6. **Do:** Queue messages while the host is briefly offline, then reconnect.
   **Expect:** Queued channels are delivered within the documented 32-channel / 60 s queue limits.
7. **Do:** Revoke the device used for the Cloud project.
   **Expect:** The desktop loses access; the host itself keeps running and can be re-enrolled.
8. **Do:** Try to reach a file outside the project from an agent.
   **Expect:** The request is denied and audited on the host.

## Variants
- Remote daemon upgrade from the desktop requires trusted approval; verify it is native and audited.

## Known limits
- Browser sessions on Cloud machines are not supported; see SFT-030.
