# INC-020 — App update check and rail notification

| | |
| --- | --- |
| Status | Planned |
| Period | 2026-11-29 → |
| Commits | — |
| Tracking | Epic and backlog items not filed yet (GitHub CLI unavailable in this session); reserve label `INC-020` and fill this row when the epic is created. |
| Related docs | [design.md](design.md) (version rules, platform mapping, self-update feasibility), `PLUGIN-DOCS/03-rails.md`, `docs/RELEASING.md`, `sdk/types.ts` |

## Goal

Tell users when a newer published Hato build exists for their machine, without leaving the app to
find out. Today the only "updates" surfaced in the UI are local module builds and plugin
marketplace updates; the app has no way to compare its own version with published releases. This
increment adds a bounded, platform-aware check and an "Update available" item in the Halo rails.
The button takes the user to the right release page; automatic download and installation of the
desktop app are deliberately deferred (see [design.md](design.md#self-update-feasibility)).

## Scope

In scope:
- A read-only app version contract in `env.info()` / `sdk/types.ts` (native field, one small
  primitive).
- A module service that checks published GitHub releases, with local git tags as a dev-launch
  supplement, and selects a candidate for the current OS and CPU.
- Version comparison that understands the release labels the release workflow produces.
- Persisted check result, last-check time, manual re-check and an opt-out setting.
- A data-driven "Update available" item and action in the left rail, routed through the existing
  rail event path.
- Unit tests, a live manual check, and docs.

Out of scope:
- Downloading, verifying, installing, replacing or restarting the desktop app. Recorded with
  rationale and a follow-up shape in [design.md](design.md#self-update-feasibility).
- Offering desktop updates on Linux: the release workflow publishes only `hatod` daemon artifacts
  for Linux, not a desktop build.
- A new release channel/index, delta updates, staged rollouts or signed update manifests; releases
  continue to be created by the existing manually dispatched workflow.

## Functional requirements

Markers: **[M]** TypeScript module/SDK work, **[N]** native Rust work (needs an app rebuild and
restart).

- **FR-1 [M]** On activation and on demand, Hato determines whether a newer published release exists,
  using the published GitHub releases as the source of truth, and caches the result.
- **FR-2 [N]** `env.info()` exposes the running app's version as `appVersion` (numeric build version)
  and `appReleaseLabel` (full release label when the package provides one), declared in
  `sdk/types.ts`, so a module can compare the running build with a published release.
- **FR-3 [M]** In source/dev launches where `env.info().repoRoot` is a checkout, local git tags can
  supplement the published feed; packaged launches never read project checkouts or shell out to git.
- **FR-4 [M]** Version comparison handles the labels produced by the release workflow — `0.8.0`,
  `v1.2.3`, `beta-0.0.1`, `0.8.0-EXPERIMENTAL`, `-beta.1` — and skips malformed entries rather than
  throwing.
- **FR-5 [M]** The check considers platform and CPU: only a release with a desktop asset for this
  platform is a candidate (macOS ARM64 `.dmg`, Windows x64 `.zip`). On Linux, where no desktop asset
  is published, no desktop update item appears.
- **FR-6 [M]** Prereleases are hidden by default; users on a prerelease build or who opt in see them,
  based on the release's `prerelease` flag.
- **FR-7 [M]** When a newer matching release exists, the rail shows an "Update available" item with
  the new version, a badge/dot and a tooltip; when none exists, no item is shown. Rail content stays
  module data, not hardcoded UI in Rust.
- **FR-8 [M]** Clicking the item opens the matching release page in the system browser. If no asset
  matches the platform, no update item is shown and the cached state records the reason.
- **FR-9 [M]** Users can trigger a manual re-check and disable automatic checks in settings; the
  last-check time and result are persisted across restarts.
- **FR-10 [M]** Checks are bounded and non-blocking: a cached result is shown immediately, refresh
  happens in the background, and offline or failed requests produce no error UI while recording the
  failure for diagnostics.

## Non-functional requirements

- **NFR-1 [N]** No new capability grant is needed: the check uses the existing `net.fetch` capability
  and `persistence` module calls, and the version fields are read-only. Capability enforcement and
  trusted approval UI stay in the kernel.
- **NFR-2 [M]** Version comparison and platform/asset selection are unit tested against real release
  labels and asset names, plus malformed and missing data.
- **NFR-3 [M]** The rail item does not download, install, replace or restart the app; it only opens a
  URL. Download and self-update are a follow-up, not silently dropped.
- **NFR-4 [N]** The native version field requires an app rebuild and restart. Everything else is
  module/SDK work that can be hot reloaded; no application-specific logic is added to Rust.
- **NFR-5 [M]** Requests are public and unauthenticated, carry no user data or tokens, and are bounded
  by timeout, response size and a conditional request where the endpoint supports it.
- **NFR-6 [M]** State follows the existing rail-state and persistence patterns; no new IPC channel is
  introduced.

## Acceptance criteria

- [ ] Unit tests: comparator handles all labels listed in FR-4, equal versions and malformed input.
- [ ] Unit tests: platform selection for macOS ARM64, Windows x64, Linux (no desktop asset) and
      unknown OS/arch.
- [ ] With a stubbed releases feed older than the running version no rail item appears; with a newer
      one the rail shows "Update available" with the correct version (snapshot or live check).
- [ ] Clicking the rail item opens the matching release page in the system browser (manual check).
- [ ] A manual re-check updates the rail state, and the last-check time survives an app restart.
- [ ] Offline or failed check: no rail item, no error UI, failure recorded.
- [ ] Opt-out stops automatic checks; manual re-check still works.
- [ ] In a rebuilt app `env.info()` reports `appVersion` / optional `appReleaseLabel`, and
      `sdk/types.ts` declares them.
- [ ] `PLUGIN-DOCS/03-rails.md` and `docs/RELEASING.md` are updated, and
      [design.md](design.md#self-update-feasibility) records the self-update follow-up.
