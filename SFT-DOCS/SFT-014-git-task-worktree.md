# SFT-014 — Git tasks and worktrees

| | |
| --- | --- |
| Covers | INC-003, INC-008 · `git-tasks`, `projects-panel/task-dialog.ts` |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** a user can branch off into a separate task workspace and merge or delete it safely.

## Preconditions
- Local Git project with a clean working tree (SFT-010).

## Test sequence
1. **Do:** In the Projects panel click "New task" and enter a branch name.
   **Expect:** The "Create Task" modal asks for a branch name and explains "A separate workspace copy will be created for this branch."
2. **Do:** Confirm creation.
   **Expect:** A `task/<name>-<id>` branch and a linked worktree are created; the task appears as a workspace with its own files.
3. **Do:** Edit and commit a file in the task, then switch back to the main project.
   **Expect:** The main project does not contain the task's uncommitted change; "Task Git Changes" shows the diff since creation.
4. **Do:** Use "Merge task" and choose Squash merge.
   **Expect:** The merge completes; the optional "Delete the task and its merged branch afterwards" works as selected.
5. **Do:** Create a second task with uncommitted changes and use "Delete task" with "Also delete its branch".
   **Expect:** A warning about "Discard uncommitted changes and unmerged commits" is shown before deletion.
6. **Do:** Run the MCP tools `list`, `create`, `merge`, `delete` and `reconcile` for Git tasks through an agent.
   **Expect:** Results match the UI state; `reconcile` never deletes tasks.
7. **Do:** Restart the app.
   **Expect:** Task worktrees, status and baseline are preserved.

## Variants
- SSH/WSL task: worktree creation and merge run on the remote machine.

## Known limits
- Legacy tasks without a recorded baseline show "No changes since task creation." until a baseline is set.
