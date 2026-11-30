# App update check — design notes

Companion to [requirements.md](requirements.md). Covers the version contract, platform mapping,
check flow, rail wiring and why download/self-update is not in this increment.

Repos: `sdk/` and `kernel/` live in Hato; the service and UI modules live in `Hato-plugins/`.
Commit separately.

## Assumptions taken while designing

The request left two choices open, so this design takes the conservative options:

1. **The button is a deep link, not an installer.** It opens the matching GitHub release page in
   the system browser. Automatic download/install/restart is analysed below and filed as a
   follow-up. This keeps the increment module-only apart from one read-only version field.
2. **Published releases are the only source.** GitHub releases are the "latest deployments"
   produced by `.github/workflows/release.yml`. Source/dev launches use the same feed: local git
   tags have no release page or platform assets (so FR-5/FR-8 cannot apply), and reading them would
   need a `process` grant this increment does not take.

## What exists today

- Releases are created manually (`workflow_dispatch`) and published with assets named
  `Hato-<label>-macos-arm64.dmg`, `Hato-<label>-windows-x86_64.zip` (`…-unsigned.zip` when no
  signing certificate was configured, as in 0.7.0) and `hatod-<label>-linux-<arch>.tar.gz`, plus
  `SHA256SUMS` (`tools/release/version.py`,
  `.github/workflows/release.yml`, `tools/release/package-*.sh`). Prereleases are flagged with
  `--prerelease`; there is no "latest" alias beyond GitHub's own tag-derived one.
- Release labels accept prefixes and suffixes (`0.8.0`, `0.8.0-EXPERIMENTAL`, `beta-0.0.1`);
  `tools/release/version.py:9` holds the regex. `set-build-version.py` rewrites `Cargo.toml` with
  the numeric version before a build, so the compiled binary knows only the numeric core.
- `Contents/Resources/release-version` is written by `tools/release/package-macos.sh:15` but nothing
  reads it today; `package-windows.sh` writes no equivalent. Every release build step in the
  workflow already exports `RELEASE_VERSION` (the full label) before `cargo build`.
- `env.info()` (`kernel/src/ops.rs`, `sdk/types.ts:289`) reports platform, arch, executable and
  `repoRoot`, but no app version.
- `net.fetch` (`sdk/types.ts:158`, `kernel/src/host/http.rs`) supports HTTPS anywhere, headers,
  timeout and `maxBytes` (≤ 8 MiB); redirects are returned, not followed. Use the canonical
  `api.github.com` URL directly.
- Rails are composed entirely from module data (`PLUGIN-DOCS/03-rails.md`). `sdk/activity-sidebar.ts`
  already watches `workspace-layout.moduleUpdates` for a badge and menu item — that is local module
  build state, explicitly *not* app-release state, and must stay distinct.
- `hatod` ships inside the desktop app: the macOS package bundles the Linux x86_64/aarch64 and
  Windows x86_64 daemons (`tools/release/package-macos.sh`), and SSH/WSL installation uploads the
  bundled binary (`kernel/src/host/daemon_link.rs::install`). A daemon is accepted only when its
  `version`, `abi` and feature list equal the app's (`daemon_link.rs`, `daemon::VERSION`/`ABI`), so
  the bundled copy is the source of truth for daemons and updates together with the app. The Windows
  daemon is a workflow artifact only, not a release asset.
- No app-level self-update exists. `fs.installArchive` verifies and extracts into a granted
  directory; `daemon.forceUpgrade` upgrades daemons. Neither replaces the running desktop app.

## Version contract (native change)

Add two read-only fields to `EnvInfo` in `sdk/types.ts` and populate them in
`kernel/src/ops.rs::info()`:

- `appVersion?: string` — numeric build version from `env!("CARGO_PKG_VERSION")`, e.g. `0.8.0`.
  Always present in hosts that implement this increment; optional in the type because older hosts
  omit it.
- `appReleaseLabel?: string` — the full release label (`0.8.0-EXPERIMENTAL`, `beta-0.0.1`),
  compiled in with `option_env!("RELEASE_VERSION")`. Add `cargo:rerun-if-env-changed=RELEASE_VERSION`
  to the root `build.rs` so a cached build never keeps a stale label. Absent in source/dev builds;
  the module then falls back to `appVersion` and treats the build as stable.

The label must be compiled in, not read from a packaged file: `release-version` exists only in the
macOS bundle, and the numeric core cannot tell `0.8.0-EXPERIMENTAL` from `0.8.0` (both build as
`0.8.0`), so a Windows user on the experimental build would never be offered the final release.

This is a read-only host primitive, not application logic, so it fits the small-kernel rule. It
does require an app rebuild and restart; everything downstream is hot-reloadable module work.
Reading a version file through an `fs` grant was rejected: it would need packaging work on every
OS plus a new grant, and would not be reusable by other modules.

### Comparison rules

Normalise with the release label shape from `tools/release/version.py:9`:

```text
^(?:v|[A-Za-z][A-Za-z0-9]*-)?(\d+)\.(\d+)\.(\d+)(?:-([A-Za-z0-9][A-Za-z0-9.-]*))?$
```

- Compare numeric major/minor/patch first.
- If equal, a final release outranks any prerelease of the same core.
- Two different prereleases of the same core (`0.8.0-EXPERIMENTAL` vs `0.8.0-beta.1`) are ordered by
  the release's `published_at`, not by suffix text: suffixes are free-form labels and lexical order
  (where `EXPERIMENTAL` < `beta` by ASCII case) carries no meaning. The running build's publish date
  comes from its own release in the feed; if that release is missing, same-core prereleases are not
  offered.
- The prefix (`v`, `beta-`) is dropped for ordering; it only affects prerelease detection below.
- Identical labels mean "no update".
- Malformed, empty or unparsable labels are skipped, never thrown.
- Reuse the shape of the marketplace `isNewer()` helper but extend it for labels; its current
  numeric-only form cannot express `beta-0.0.1` or `-EXPERIMENTAL`.

### Channel policy

Fetch the releases list (not `/releases/latest`, which hides prereleases) and filter each entry by
its `prerelease` flag:

- Stable build and no opt-in: only non-prereleases. The running build is a prerelease when its label,
  without a leading `v`, differs from its numeric core — the same rule `tools/release/version.py`
  uses to set the GitHub `prerelease` flag, so `beta-0.0.1` (prefix) and `0.8.0-EXPERIMENTAL`
  (suffix) both count. With `appReleaseLabel` absent the build is treated as stable.
- Prerelease build or opted-in user: include prereleases too.

## Platform mapping

`env.info().platform` / `.arch` use `macos`/`windows`/`linux` and `aarch64`/`x86_64`; asset names
use `arm64`, so map explicitly (the same mapping already exists in `kernel/src/config.rs:188` and
`sdk/platform.ts`).

| Platform | Arch | Matching desktop asset | Behaviour |
| --- | --- | --- | --- |
| `macos` | `aarch64` | `Hato-<label>-macos-arm64.dmg` | Update item; link to release page |
| `windows` | `x86_64` | `Hato-<label>-windows-x86_64.zip` or `Hato-<label>-windows-x86_64-unsigned.zip` | Update item; link to release page |
| `linux` | `x86_64` / `aarch64` | only `hatod-<label>-linux-<arch>.tar.gz` (daemon) | No desktop update item; record "no desktop asset" |
| other / unknown | — | none | No item |

A release counts as a candidate only when its assets include a name matching the current platform's
pattern. Match the `Hato-` prefix exactly: `hatod-*` archives are daemon assets and never make a
release a desktop candidate. Releases can be partial (`0.8.0-EXPERIMENTAL` published only the
Windows ZIP), so a release without this platform's asset is skipped, not treated as an error. The
link is the release HTML page, not a direct asset URL, so the browser handles the
OS-specific download and the user sees the notes.

## Check flow and state

New service module `modules/services/app-updates` (manifest: `net.fetch`, calls `persistence`; no
other grants):

1. On activation, read the cached result from persistence and publish rail state immediately.
2. If automatic checks are enabled and the last check is older than the interval, fetch
   `https://api.github.com/repos/ftpud/Hato/releases?per_page=20` in the background with a timeout,
   `maxBytes` and, on later checks, an `If-None-Match` header from the cached ETag.
3. Parse, filter by platform asset and channel, pick the highest version, compare with the running
   one, and persist `{ latest, url, checkedAt, etag?, reason? }`.
4. Publish `appUpdates.status` as data for the rails; a manual re-check bypasses the interval.
5. Failure, timeout, rate limit or offline: keep the previous result, publish no new item and
   record a diagnostic reason. No error UI in the rail.

Settings and last-check state live in persistence under a versioned key (for example
`app-updates.v1`), following `sdk/settings.ts` and the existing scoped-settings pattern. No new IPC
channel: the service emits state; the rail watches it.

## Rail integration

- `haloIcons.update` and a reusable `HaloModel.notices` entry (`HaloNotice` in `sdk/halo-rail.ts`)
  pinned above the account: an icon tile with a dot and tooltip when collapsed, a labelled row with
  the version when expanded. `sdk/activity-sidebar.ts` fills it from `app-updates.status` on the
  left rail only. A notice rather than a panel button, because it is not a panel and should stay
  visible in both widths.
- Rails hold no call grants. The notice emits `left-sidebar.open` with target `appUpdate`;
  `workspace-layout.openFromRail` calls `app-updates.openRelease`, which calls
  `ctx.host.ui.openUrl(url)`. This adds `app-updates` to `workspace-layout`'s compiled call grant,
  and the new module's own grant (`net.fetch`, `ui.openUrl`, calls `persistence`) — both in
  `grants/first-party.json`, so they ship with the same rebuild as the version fields.
- Label it "Update available" (not "N module updates") and keep the existing Modules modal note
  about local module builds accurate.
- SDK helpers are bundled into their consumers, so rebuild and reload `left-sidebar`, `sidebar` and
  `workspace-layout` after changing the shared rail code.

## Self-update feasibility

This section covers the follow-up, not this increment.

What is reusable today:

- `fs.installArchive` downloads over HTTPS, verifies SHA-256 and extracts into a granted directory —
  suitable for tools and daemons, not for replacing the running desktop app.
- `daemon.forceUpgrade` upgrades `hatod` on hosts; it does not touch the desktop binary.
- Release assets already publish `SHA256SUMS`, so integrity data exists.

Why full self-update is a separate, native piece of work:

- The macOS asset is a signed and notarised `.app` bundle in a DMG; replacing a running bundle must
  preserve signing and relaunch cleanly. The Windows asset is a ZIP with no in-place updater and may
  need elevation. Both need OS-specific installer logic, rollback on failure and a trusted approval
  path in the kernel.
- The app has no update channel/index beyond manually dispatched GitHub releases, no staged rollout
  and no delta updates; an updater would need at minimum staging, verification against
  `SHA256SUMS`, install, relaunch and recovery from a partial install.
- This is native Rust work plus an app rebuild/restart, so it does not fit the "no rebuild" goal of
  this increment.

A follow-up increment should own: native updater primitives, approval UI, platform installers,
rollback and tests on all three OSes. This increment deliberately stops at the deep link.

### Daemon distribution

Keep `hatod` bundled in the app; do not switch to installing the latest daemon from GitHub:

- The daemon must equal the app's version and ABI, so "latest release" is usually the wrong binary
  (older for a prerelease user, newer than an app that has not updated yet).
- Source, dev and experimental builds have no matching published daemon; bundled or locally built
  binaries (`binary_for`) cover them.
- SSH installation stays offline-capable and free of GitHub proxy, rate-limit and outage failures.
- Bundled daemons are covered by the app's signature; a downloaded one is verified only against a
  `SHA256SUMS` from the same source unless a signed manifest exists.

A possible follow-up fallback, for host platforms the bundle lacks: fetch the archive from
`/releases/tags/<appReleaseLabel>` (never `/releases/latest`), verify it with `fs.installArchive`
against `SHA256SUMS`, cache it under the app data directory that `binary_for` already searches, and
upload it over SFTP as today. Remote hosts never download from GitHub themselves. Daemon updates
therefore need no separate rail item: updating the app updates its daemons, and the existing
version check and `daemon.forceUpgrade` move hosts over.

## Open questions

- Default automatic-check interval and whether to skip checks on metered connections.
- Whether to surface a "running a prerelease" hint next to the version.
- How to handle GitHub API rate limits for many installs (ETag caching reduces but does not remove
  this).

## Delivery phases

| Phase | Repo | Content |
| --- | --- | --- |
| 1 | Hato `kernel/`, `sdk/`, `build.rs` | `appVersion` / `appReleaseLabel` (compiled from `RELEASE_VERSION`) in `env.info()` and types, plus tests; requires app rebuild |
| 2 | Hato-plugins `app-updates` | Fetch, parse, compare, platform selection, persistence, published state |
| 3 | Hato `sdk/` + Hato-plugins rails modules | Rail item and icon, action routing, settings toggle, rebuild/reload affected modules |
| 4 | Both repos | Unit tests, live manual check, docs and follow-up issue for self-update |
