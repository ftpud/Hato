# SFT-020 — Git status, changesets and commit

| | |
| --- | --- |
| Covers | INC-003, INC-010 · `git`, `git-panel` |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** a user can review, group and commit changes without leaving the app.

## Preconditions
- Git project with uncommitted modifications and a new untracked file.

## Test sequence
1. **Do:** Open "Git changes" and inspect the group tree.
   **Expect:** Changes and Untracked groups show correct M/A/D/R/U/!/C/T badges and a filter "Filter changed files…".
2. **Do:** Click a changed file and double-click another.
   **Expect:** Single-click shows a diff; double-click opens the file in the editor.
3. **Do:** Create a changeset with "+" / "New changeset", name it, and use "Move selected to…".
   **Expect:** Selected files move into the changeset; "Changes" still shows the rest.
4. **Do:** Select two files, type a message and click "Commit selected".
   **Expect:** Only selected files are committed with that message; status becomes clean for them.
5. **Do:** Repeat with "Commit & push".
   **Expect:** The complete contents of selected files are committed and pushed; the remote receives the commit.
6. **Do:** Try to commit with an empty message or no selection.
   **Expect:** The action is blocked or explained; no empty commit is created.
7. **Do:** Turn "Automatic refresh" off and on and make an external change.
   **Expect:** Status updates only when refreshed with "Refresh Git status" while auto is off.

## Variants
- SSH/WSL: staged-commit safety and renames behave the same on the remote machine.

## Known limits
- Commit and push require a configured remote and credentials for the workspace machine.
