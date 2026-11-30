# SFT-065 — Update-available notice in the rail

| | |
| --- | --- |
| Covers | INC-020 · `app-updates` service, `env.info().appVersion` / `appReleaseLabel`, `HaloModel.notices` (`sdk/halo-rail.ts`, `sdk/activity-sidebar.ts`) |
| Platforms | macOS ARM64, Windows x64 (Linux: step 6 only) |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Experimental (INC-020 on `experimental`) |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** a user is told when a newer desktop build for their computer is published and
can reach its release page, without the app downloading or installing anything.

## Preconditions
- A release-workflow build that includes INC-020 (a plain `cargo build` reports no release label).
- Network access to `api.github.com`. To see an offer you need a build that includes INC-020 and is
  older than the newest published release with this platform's asset: the first INC-020 release once
  a newer one is out, or a source build with `Cargo.toml` `version` temporarily lowered (e.g. `0.6.0`
  is offered `0.7.0` while 0.7.0 is the newest stable release).
- A fresh `--data-dir`, so no earlier check result is cached.

## Test sequence
1. **Do:** Open Settings → Workspace → App updates.
   **Expect:** "This build:" shows the full release label for a release build (e.g.
   `0.8.0-EXPERIMENTAL`, from `env.info().appReleaseLabel`) and the numeric version (`appVersion`)
   for a source build.
2. **Do:** Launch the newest published build for this platform and wait about 10 seconds.
   **Expect:** No "Update available" notice above the account in the left rail. Settings → Workspace
   → App updates shows "Last checked … · up to date".
3. **Do:** Launch an older published build.
   **Expect:** Within about 10 seconds the left rail shows an icon with an orange dot above the account
   (collapsed) or an "Update available" row with the new version (expanded). Hovering shows "Hato
   <version> is available · Open the release page".
4. **Do:** Click the notice.
   **Expect:** The matching GitHub release page opens in the system browser. No file is downloaded
   and nothing in the app installation changes.
5. **Do:** Restart the app with the network disconnected.
   **Expect:** The notice reappears immediately from the cached result, and the last-check time in
   settings is unchanged.
6. **Do:** On Linux (or with a Linux SSH workspace only), open Settings → Workspace → App updates.
   **Expect:** No desktop notice; the last result reads "No desktop build is published for Linux".
   Daemons on SSH hosts keep being installed from the app bundle.
7. **Do:** With the network still disconnected, press **Check now**.
   **Expect:** No error dialog or rail error; the settings line shows "last attempt failed: …" and
   any earlier notice stays.
8. **Do:** Turn off **Check automatically**, restart with the network connected, and wait a minute.
   **Expect:** No automatic request is made (the last-check time does not change). **Check now**
   still runs and updates the last-check time and the notice.
9. **Do:** On a stable build, turn **Include prereleases** on, then off.
   **Expect:** A newer prerelease with this platform's asset appears only while it is on. On a
   prerelease build (e.g. `0.8.0-EXPERIMENTAL`) prereleases are always considered.
10. **Do:** Compare the notice with the **Modules** item in the account menu.
    **Expect:** They are separate: "Update available" is the desktop app; the Modules badge counts
    local module builds.

## Variants
- Windows: a release whose ZIP is named `Hato-<label>-windows-x86_64-unsigned.zip` is still offered.
- A release that has only `hatod-*` archives (or another platform's asset) is never offered.
- A prerelease build is offered the final release of its own version (`0.8.0-EXPERIMENTAL` →
  `0.8.0`); two prereleases of the same version are ordered by publish date.

## Known limits
- The notice only links to the release page; downloading and installing the app is a follow-up.
- Unauthenticated GitHub API requests are rate limited per IP; a rate-limited check fails quietly
  and keeps the previous result.
