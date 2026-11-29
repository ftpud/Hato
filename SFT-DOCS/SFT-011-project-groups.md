# SFT-011 — Project groups, ordering and assignment

| | |
| --- | --- |
| Covers | INC-002 · `projects/groups.ts`, `projects-panel/groups.ts` |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** users can organize many projects into groups without losing workspace state.

## Preconditions
- At least two projects registered (SFT-010).

## Test sequence
1. **Do:** In the Projects panel create a group with "New group…".
   **Expect:** A new tab appears and can be renamed immediately.
2. **Do:** Rename the group and move it left/right.
   **Expect:** The tab label and position update; the active project stays selected.
3. **Do:** Use "Add projects." to assign one project to the group.
   **Expect:** The project appears in that group only; "Projects in <group>" shows its contents.
4. **Do:** Drag a group tab to a new position and drag a project between groups.
   **Expect:** Both reorder/assignment persist after restart.
5. **Do:** Delete the group while it contains a project.
   **Expect:** A confirmation dialog explains what happens; the project remains registered outside the group.
6. **Do:** In Settings → Projects set "Project order" and "Hide SSH user and host".
   **Expect:** Order changes apply and SSH labels are hidden for screen sharing.

## Variants
- Empty group: deleting it requires no destructive confirmation beyond the standard dialog.

## Known limits
- Group tabs are local UI organization; they do not change the project's location or settings.
