# SFT-024 — Latest changes and Task Git Changes panels

| | |
| --- | --- |
| Covers | INC-010, INC-014 · `git-changes`, `git-task-changes` |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** the always-on diff panels report the right scope for a project and for a task.

## Preconditions
- A project with uncommitted changes and a task with changes since creation (SFT-014).

## Test sequence
1. **Do:** Open "Latest changes" and set "Show" to "Only the latest update".
   **Expect:** The diff compares the previous version with HEAD and updates automatically on new commits.
2. **Do:** Switch "Show" to "All uncommitted changes".
   **Expect:** The panel shows all uncommitted work, not just the latest update.
3. **Do:** Toggle "Diff layout" between Unified and Side by side and click "Refresh now".
   **Expect:** Layout changes immediately and refresh picks up external edits.
4. **Do:** Open "Task Git Changes" with a task selected.
   **Expect:** "Select a task to review changes since its creation." is replaced by the task's grouped changes.
5. **Do:** Set a fixed baseline with a full commit ID.
   **Expect:** The diff is computed from that baseline and persists for the task.
6. **Do:** Select a task with no changes.
   **Expect:** "No changes since task creation." is shown, with no stale diff from the previous task.
7. **Do:** Switch between projects and tasks repeatedly.
   **Expect:** Each panel updates its scope; no diff from one workspace leaks into another.

## Variants
- SSH task: baseline and diff are computed on the workspace machine.

## Known limits
- Older tasks without a recorded baseline need a fixed baseline set manually.
