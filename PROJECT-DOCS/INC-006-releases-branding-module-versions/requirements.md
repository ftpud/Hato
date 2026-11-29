# INC-006 — Signed releases, branding and module version switching

| | |
| --- | --- |
| Status | Delivered |
| Period | 2026-11-04 → 2026-11-06 |
| Commits | `2c7d4a8` signed macOS/Linux releases · `4264f09`, `26cbd6c` bundle icon, Projects watermark · `9fbdba2` saved-version switching, self-configuration guidance · `29c8e87` bounded rescan memory · `a46c512`…`8e7caad` release runner fixes · `3ff6bf6` wallpapers, module swapping |
| Related docs | `docs/RELEASING.md`, `docs/DEVELOPMENT.md` |

## Goal

Make Hato distributable and personal: signed release builds, app identity, wallpapers, and
safe switching between saved module builds.

## Scope

- Manually dispatched GitHub release workflow producing signed macOS (ARM64) and Linux builds
  on a self-hosted Mac runner.
- macOS bundle icon supplied by a module, also applied to source launches.
- Configurable Projects-panel watermark and wallpapers.
- Switching between Bundled and Updated (saved) module builds; self-configuration guidance for agents.

## Functional requirements

- **FR-1** A maintainer can dispatch a release that builds, signs (certificate chosen by
  fingerprint) and publishes macOS ARM64 and Linux artifacts.
- **FR-2** The app icon and watermark come from module data.
- **FR-3** Users choose wallpapers in settings.
- **FR-4** Users can switch a module between its bundled build and saved updated builds.
- **FR-5** Agents get a self-configuration skill describing how to patch, build and activate modules.

## Non-functional requirements

- **NFR-1** Module rescans keep SHA-256 hashing memory bounded.
- **NFR-2** Release CI skips TypeScript tests and works with Node 22 test discovery.

## Acceptance criteria

- [x] Release workflow produces signed artifacts.
- [x] Module version switch takes effect without rebuilding the app.
