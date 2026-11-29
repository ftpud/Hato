# SFT-065 — Update-available button in the rail

| | |
| --- | --- |
| Covers | INC-020 · `app-updates` service, `sdk/activity-sidebar.ts` |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Conditional (INC-020 planned) |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** a user is told when a newer build for their platform exists and can reach its release page.

## Preconditions
- A build that includes INC-020; a test release feed that can report an older and a newer version.

## Test sequence
1. **Do:** Launch with a feed whose newest release is older than the running version.
   **Expect:** No "Update available" item appears in the rail.
2. **Do:** Launch with a newer non-prerelease that has the right asset for this platform.
   **Expect:** The rail shows "Update available" with the new version, a badge/dot and a tooltip.
3. **Do:** Click the rail item.
   **Expect:** The matching GitHub release page opens in the system browser, not a direct asset download.
4. **Do:** Switch to a platform with no desktop asset (Linux).
   **Expect:** No desktop update item appears; the cached state records "no desktop asset".
5. **Do:** Run on a prerelease build with a newer prerelease.
   **Expect:** The prerelease is visible; on a stable build the same prerelease is hidden.
6. **Do:** Trigger a manual re-check and disconnect the network.
   **Expect:** The check fails quietly: no rail item and no error UI; the failure is recorded.
7. **Do:** Opt out of automatic checks in settings, restart, and then use the manual check.
   **Expect:** No automatic request is made; the manual check still updates the rail and the last-check time persists.
8. **Do:** Verify the rail item is clearly distinct from "N module updates".
   **Expect:** Labels differ; the Modules modal note about local module builds remains accurate.
9. **Do:** Confirm the button does not download, install, replace or restart the app.
   **Expect:** Only the browser opens; no files in the app installation change.

## Variants
- Version labels such as `beta-0.0.1` and `0.8.0-EXPERIMENTAL` compare correctly; malformed releases are skipped.

## Known limits
- INC-020 is planned, not shipped. If the feature is absent from the build, mark this Skipped with reason "INC-020 not implemented".
