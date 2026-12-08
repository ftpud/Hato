# SFT-022 — Stash, pop, apply and delete

| | |
| --- | --- |
| Covers | INC-003, INC-010 · `git-panel/stashes.ts` |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

<!-- sft needs: fixture:repo -->

**What this proves:** a user can temporarily set aside work and restore it without losing changes.

## Preconditions
- Git project with a modified tracked file and an untracked file.

## Test sequence
1. **Do:** Open the stashes toolbar button in Git changes.
   **Expect:** The "Stashes" modal opens with "No stashes yet" and "Stash local changes"; "Filter stashes…" appears once there are more than five stashes.
   <!-- sft s1: headless -->
2. **Do:** Stash with a message and "Include untracked files" on.
   **Expect:** The working tree becomes clean and the stash appears with its message and metadata.
   <!-- sft s2: headless -->
3. **Do:** Modify the same file, then "Pop (apply and delete)" the stash.
   **Expect:** Conflicts are reported clearly and the stash is deleted only after a successful apply.
   <!-- sft s3: headless -->
4. **Do:** Stash again and use "Apply (keep stash)".
   **Expect:** Changes return and the stash stays in the list.
   <!-- sft s4: headless -->
5. **Do:** Use "New branch from stash." with a conflict on the current branch.
   **Expect:** A branch is created from the stash's base and the changes apply cleanly.
   <!-- sft s5: headless -->
6. **Do:** Delete a stash.
   **Expect:** A "Delete stash" confirmation is shown; after confirming the stash is gone.
   <!-- sft s6: headless -->
7. **Do:** Right-click a stash and double-click it.
   **Expect:** The context menu offers more actions and double-click applies the stash as documented.
   <!-- sft s7: headless -->
8. **Do:** Restart the app and reopen the stash modal.
   **Expect:** Remaining stashes are unchanged.
   <!-- sft s8: headless -->

## Variants
- Remote stash IDs and metadata display correctly on SSH/WSL projects.

## Known limits
- Pop on a conflicting tree leaves the stash intact for recovery.
