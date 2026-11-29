# SFT-021 — Branch menu, fetch, pull and push

| | |
| --- | --- |
| Covers | INC-003 · `git/branches.ts`, `git-branch` |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** users can navigate branches and synchronize with remotes safely.

## Preconditions
- Git project with a remote, local and remote-tracking branches.

## Test sequence
1. **Do:** Click the "Git branch" item in the top bar.
   **Expect:** The "Branches" dropdown lists local and remote branches with "In another worktree" markers.
2. **Do:** Use "Find a branch." and switch to a remote branch.
   **Expect:** A local branch is created and checked out; files in the editor update to that branch.
3. **Do:** Use "Create a branch" / "Create & checkout" with a new name.
   **Expect:** "New branch name" is validated and the branch is created from the current commit.
4. **Do:** Use "Create local branch from here" from a history commit.
   **Expect:** The new branch points at the selected commit.
5. **Do:** Make a remote commit externally, then click "Fetch from all remotes".
   **Expect:** Ahead/behind counts update; no files change locally.
6. **Do:** Click "Pull (fast-forward only)" with local commits present.
   **Expect:** A non-fast-forward situation is refused with a clear message and no data loss.
7. **Do:** Fast-forward an up-to-date branch, then click "Push".
   **Expect:** Pull succeeds when possible and push updates the remote.
8. **Do:** Try to switch branches with uncommitted changes that would be overwritten.
   **Expect:** Hato refuses unsafe checkout and explains the conflict.

## Variants
- Multiple remotes: "Fetch from all remotes" contacts each and reports failures individually.

## Known limits
- Credentials are those of the workspace machine; SSH keys are never stored beyond a path.
