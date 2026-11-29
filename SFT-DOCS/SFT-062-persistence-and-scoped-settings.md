# SFT-062 — Settings and scopes survive restart

| | |
| --- | --- |
| Covers | INC-004, INC-006 · `persistence`, `sdk/scoped-settings.ts` |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** user preferences and workspace/machine data are durable and correctly scoped.

## Preconditions
- Two projects, one SSH/remote machine, and changed settings from earlier suites.

## Test sequence
1. **Do:** Change a setting in the user scope (for example theme, rail order, terminal shell).
   **Expect:** It applies to every project and survives an app restart.
2. **Do:** Change a setting in the workspace scope for project A.
   **Expect:** Project B keeps its own value; switching projects changes the effective value.
3. **Do:** Change a setting in the machine scope for an SSH host.
   **Expect:** Only that host uses it; local and other hosts are unaffected.
4. **Do:** Use a scoped `get`/`set` with a stale `expectedRev` through a tool or test action.
   **Expect:** The write is rejected as a conflict rather than overwriting another writer.
5. **Do:** Restart the app and reopen Settings.
   **Expect:** All three scopes report the same values as before; `persistence.settingChanged` consumers updated live.
6. **Do:** Delete a project and re-add it with the same root.
   **Expect:** Workspace settings follow the documented behavior; user settings remain intact.
7. **Do:** Inspect the data directory.
   **Expect:** sqlite and artifacts are under `<dataDir>`; no protected directory was granted to a module.
8. **Do:** Launch with a different `--data-dir`.
   **Expect:** The second dataset is independent; no settings leak between them.

## Variants
- Cloud projects: verify settings stay with the project when moved to Cloud (SFT-055).

## Known limits
- Snapshots are for state transferred during a module reload; persistence is for records that survive restarts.
