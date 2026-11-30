# SFT-020 — Git status, changesets and commit

| | |
| --- | --- |
| Covers | INC-003, INC-010 · `git`, `git-panel` |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

<!-- sft needs: fixture:repo, fixture:remote -->

**What this proves:** a user can review, group and commit changes without leaving the app.

## Preconditions
- Git project with uncommitted modifications and a new untracked file.

## Test sequence
1. **Do:** Open "Git changes" and inspect the group tree.
   **Expect:** Changes and Untracked groups show correct M/A/D/R/U/!/C/T badges and a filter "Filter changed files…".
   <!-- sft s1: headless -->
2. **Do:** Click a changed file and double-click another.
   **Expect:** Single-click shows a diff; double-click opens the file in the editor.
   <!-- sft s2: headless -->
3. **Do:** Create a changeset with "+" / "New changeset", name it, and use "Move selected to…".
   **Expect:** Selected files move into the changeset; "Changes" still shows the rest.
   <!-- sft s3: headless -->
4. **Do:** Select two files, type a message and click "Commit selected".
   **Expect:** Only selected files are committed with that message; status becomes clean for them.
   <!-- sft s4: headless -->
5. **Do:** Repeat with "Commit & push".
   **Expect:** The complete contents of selected files are committed and pushed; the remote receives the commit.
   <!-- sft s5: headless -->
6. **Do:** Try to commit with an empty message or no selection.
   **Expect:** The action is blocked or explained; no empty commit is created.
   <!-- sft s6: headless -->
7. **Do:** Turn "Automatic refresh" off and on and make an external change.
   **Expect:** Status updates only when refreshed with "Refresh Git status" while auto is off.
   <!-- sft s7: headless -->

## Variants
- SSH/WSL: staged-commit safety and renames behave the same on the remote machine.

## Known limits
- Commit and push require a configured remote and credentials for the workspace machine.
