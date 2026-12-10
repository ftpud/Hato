# INC-008 — Plugin marketplace and independent plugin repository

| | |
| --- | --- |
| Status | Delivered |
| Period | 2026-11-10 |
| Commits | `9a68200` package marketplace, bundled updates · `a2d4e58` repo rename · `ec935b9` independent repo with live dev reload · `b6a67fb` system plugin bootstrap, optional provider discovery |
| Related docs | `docs/PLUGIN-MARKETPLACE.md`, `docs/PLUGINS.md` |

## Goal

Move module sources into their own repository (`Hato-plugins`) and distribute them as
versioned packages through an in-app marketplace.

## Scope

- `Hato-plugins` repository with `catalogue.json`, packages of prebuilt JS and manifests.
- Settings → Plugins: Installed, Marketplace, Check for updates, download, per-module enable/disable/remove.
- Dependency planning (exact, caret, tilde semver; cycle and Hato-version checks).
- `plugins.lock.json` pinning; `npm run plugins:setup`; live reload of the dev checkout.
- Bootstrap of system plugins; discovery of optional provider packages.

## Functional requirements

- **FR-1** Fetches pin all files of a package to one Git commit.
- **FR-2** Dependency resolution rejects cycles and incompatible Hato versions before download.
- **FR-3** New modules install disabled; enabled modules keep their preference on update.
- **FR-4** Install receipts are written after success.
- **FR-5** Updates to enabled modules load immediately; an update to the requesting manager
  reports that a restart is needed.
- **FR-6** In development mode, edits in `Hato-plugins/` rebuild and activate live.
- **FR-7** First launch bootstraps the required system plugins.

## Non-functional requirements

- **NFR-1** Native installation and permission approval remain enforced by the kernel.
- **NFR-2** Package installs are sequential; partial failure is retryable.

## Acceptance criteria

- [x] A package installs from the marketplace and activates without restart.
- [x] App builds from source pin plugins through `plugins.lock.json`.

## Follow-ups

- 2026-12-10: Updated the Windows distribution's bootstrap pin from foundation 0.1.75
  to the published experimental plugin set at `5e2d342` (foundation 0.1.84).
  Verified all 30 module manifest and bundle hashes before packaging. This updates the
  bootstrap baseline; existing installed plugin runtimes retain their persisted versions.

- Hato-plugins `f081614` (foundation 0.1.85): Installed runtimes skip local source
  compilation for downloaded bundles. The Modules panel keeps saved build switching
  and directs plugin updates through Settings → Plugins.
