# INC-021 — Cloud remote control host boundary

| | |
| --- | --- |
| Status | In progress |
| Period | 2026-11-30 → |
| Commits | — |
| Tracking | Phase 1 worker `chatbox-2`; cross-repo M6 plan in HatoCloud `TODO-remote-control.md` |
| Related docs | `docs/CLOUD_REMOTE_CONTROL.md` |

## Goal

Let an explicitly approved browser device control existing agents and workflow runs through an
encrypted, host-enforced boundary without giving Cloud or the browser the desktop's raw daemon
access.

## Scope

In scope for the Hato Phase 1 host increment:

- Per-host browser key approvals, short-lived approval codes, CLI and encrypted desktop approval.
- Desktop/browser peer separation and a fixed Rust request allowlist.
- Bounded restricted requests, host audit metadata, live revocation and the web-approval setting.
- Native integration tests with a real daemon, relay switch and Noise channels.

Out of scope:

- `cloud-control`/`cloud-activity` module implementation and desktop panel (Hato-plugins Phase 2).
- Cloud server registration, relay ownership and PWA client (HatoCloud Phases 3–4).
- Deployment, release signing and end-to-end browser verification (Phase 5).

## Functional requirements

- **FR-1 [N]** Users can stage, approve, list and revoke browser keys on a specific host. Unknown
  and revoked keys cannot open a channel; revoked tombstones cannot fall back to desktop access.
- **FR-2 [N]** An authenticated desktop can approve a browser over its existing encrypted channel;
  the audit actor identifies that desktop.
- **FR-3 [N]** Desktop keys retain the daemon bridge. Browser keys can open only control channels
  and only the documented agent/workflow/host methods.
- **FR-4 [N]** Browser requests have size, rate, concurrency and whole-request timeout limits.
- **FR-5 [N]** `cloud-control` receives only allowlisted calls with `meta.caller = "cloud.browser"`;
  response shaping remains in the TypeScript module.
- **FR-6 [N]** Revoking a browser closes its live channels and rejects future handshakes.
- **FR-7 [N]** `allowApprovalsFromWeb` defaults on; turning it off makes permission actions
  read-only/refused while leaving browser reads available.

## Non-functional requirements

- **NFR-1 [N]** Cloud device lists and registration never substitute for host approval.
- **NFR-2 [N]** Credentials, request params, prompts, transcripts and module results are never
  written to logs, audit records or commits.
- **NFR-3 [N]** Browser plaintext is never bridged to the daemon socket. Enforcement stays in Rust;
  application projections stay in hot-swappable modules.
- **NFR-4 [N]** Device state is private to the host user and atomically persisted.

## Acceptance criteria

- [x] Unknown and revoked browser keys are refused by a real hatod/Noise integration test.
- [x] A refused browser request cannot reach the daemon and is audited without request payloads.
- [x] Disabling web approvals refuses `sessions.permission` while reads still work.
- [x] Encrypted desktop approval records the desktop fingerprint; CLI approve/list/revoke round-trip.
- [x] Revocation closes a live browser channel and a desktop channel remains usable.
- [x] First-party grants permit `cloud-control` and `cloud-activity` runner calls.
- [x] `cargo check`, Clippy and tests pass with the Mac Rust toolchain, and a new hatod is built.
