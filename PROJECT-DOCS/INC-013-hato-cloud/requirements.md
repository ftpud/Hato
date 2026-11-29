# INC-013 — Hato Cloud

| | |
| --- | --- |
| Status | Delivered (v0.1.0) |
| Period | 2026-11-23 → 2026-11-24 |
| Commits | `3561054` pinned Cloud transport · `ee5ff52` host enrollment, Noise device authorization · `8bc48da` desktop routes, host supervision · `6641016`, `705ff5c` activity export · `379fd1c` scoped files and processes · `4f87b0f`, `52f9e9c` daemon force restart and approved upgrade · `b9c3497` queued channel opens · `901cdf2` stable workspace ids · `6682086` hosts online during restarts · `7afa923` concurrent-command crash fix · `2cd198c` Cloud 0.1.0 plugins |

## Goal

Reach workspace machines through a Hato Cloud relay instead of direct SSH, with
end-to-end-authenticated channels and agent activity visible remotely.

## Scope

- Cloud transport for daemon channels with pinned server identity.
- `hatod` host enrollment; Noise-protocol device authorization.
- Desktop Cloud routes; supervised connector (`hato cloud connect`).
- Allowlisted agent activity export (module decides what; connector only transports).
- Scoped file and process brokering over Cloud.
- Approved SSH daemon upgrade; forced restart of same-path daemons.

## Functional requirements

- **FR-1** A host enrolls with Hato Cloud and a desktop device is authorized before it can open channels.
- **FR-2** Projects move to Cloud while keeping their workspace id.
- **FR-3** Files and processes are reachable over Cloud within project scope.
- **FR-4** The connector polls the daemon's activity module (5 s, 2 min resync) and posts changed,
  size-bounded snapshots.
- **FR-5** Channel opens beyond the relay's 32 live channels per host wait in a bounded queue (60 s).
- **FR-6** Hosts stay online while `hatod` restarts; the connector retries the daemon.
- **FR-7** Users can upgrade a remote daemon after trusted confirmation.

## Non-functional requirements

- **NFR-1** Revoked devices are cut off by the relay; confirmed keys are cached for 60 s at most.
- **NFR-2** The daemon survives bursts of 90 concurrent execs (thread-safe `getpwuid_r`).

## Acceptance criteria

- [x] Relay integration test sends 100 concurrent requests through one host.
