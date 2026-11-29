# SFT-050 — Local daemon install consent and status

| | |
| --- | --- |
| Covers | INC-004, INC-018 · `kernel/src/host/daemon_consent.rs`, `daemon` |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** the background runner is installed only with informed, one-time user consent.

## Preconditions
- Fresh test data directory; no daemon installed for that user.

## Test sequence
1. **Do:** Trigger a feature that needs the daemon, such as "Keep local terminals running" or a background agent.
   **Expect:** A native prompt titled "Install Hato's background runner?" (or "…on {place}?") appears with an explanation that it is user-only, needs no admin rights, and keeps terminals/processes/agents/workflows alive.
2. **Do:** Choose "Not now".
   **Expect:** The feature is not enabled; the choice is remembered for the session with "Restart Hato to be asked again" guidance.
3. **Do:** Restart Hato and trigger the feature again.
   **Expect:** The prompt is shown again.
4. **Do:** Choose "Install".
   **Expect:** The daemon is installed in the user's home (`~/.hato/bin` or `%LOCALAPPDATA%`), starts detached, and the feature works.
5. **Do:** Check `<data>/daemon-consent.json` and the audit log.
   **Expect:** Consent is recorded and `daemon.install` is audited without personal data.
6. **Do:** Restart Hato and run `hato daemon status`.
   **Expect:** No prompt is shown again and the daemon reports running.
7. **Do:** Use `hato daemon stop` and then `hato daemon ensure`.
   **Expect:** Stop and re-ensure work; attached sessions are handled as documented.

## Variants
- SSH host: consent is asked once per machine through the remote runtime flow.

## Known limits
- Hosts with a mismatched daemon version may need "Force upgrade" (SFT-051).
