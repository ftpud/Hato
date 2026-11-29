---
name: hato-project-docs
description: Maintain PROJECT-DOCS, Hato's Product Increment (INC-NNN) specs, and their GitHub epics, backlog issues and labels. Use when planning or starting a feature, landing commits for one, ticking acceptance criteria, closing or splitting an increment, turning a TODO/plan file into an increment, or answering "what is implemented / what is planned".
---

# Maintaining PROJECT-DOCS

Read [AGENTS.md](../../../AGENTS.md) first. The rules live in
[PROJECT-DOCS/README.md](../../../PROJECT-DOCS/README.md) under "Maintaining these docs", along
with the template and status values. This skill is the agent workflow on top of those rules. If
the two disagree, the README wins, so fix this skill.

## Layout

```text
PROJECT-DOCS/
├── README.md                         what is implemented + increment index + maintenance rules
└── INC-NNN-<short-kebab-feature>/
    ├── requirements.md               required: goal, scope, FR/NFR, acceptance, commits
    └── design.md, *-plan.md, …       optional: design, plans (open lines link issues), notes
```

Remaining work is tracked as GitHub issues on `ftpud/Hato`: one epic issue (Type `Feature`) per open
increment, with backlog items attached as sub-issues and labelled with `INC-NNN`. The label
scheme is in the README under "GitHub issues and labels".

- `PROJECT-DOCS/` records **what** is built, **why**, and whether it's done. `docs/`,
  `ARCHITECTURE.md` and `PLUGIN-DOCS/` describe **how** things work now. Link to them; don't copy
  them.
- INC-001 to INC-018 were reconstructed from Git history. INC-019 onward are written before the
  work starts.

## Before starting work

1. Check the increment index in `PROJECT-DOCS/README.md` for an increment that already covers the
   task. If one does, read its `requirements.md` and `design.md` and work against its FR list.
2. A new user-visible feature or platform capability gets a new increment. Fixes, plugin lock
   pins, CI changes and small polish don't. Those go in the Commits row of the increment they
   belong to, or under `## Follow-ups` if that increment is Delivered.
3. Look at the open issues: `gh issue list -R ftpud/Hato --label INC-NNN`. Work against an issue
   if one exists.
4. When the user hands you a TODO or plan file to track, move it into the increment folder (use
   `git mv` if it's tracked) as `design.md` or `<topic>-plan.md`. Write `requirements.md` as a summary in the template format that links to it.
   Search for references to the old path (`grep -rn <old-name> PROJECT-DOCS docs *.md`) and update
   them.

## Creating an increment

1. Next number = highest existing `INC-NNN` + 1. Never reuse or renumber.
2. Folder: `INC-NNN-<short-kebab-feature>`, a few words.
3. Copy the template from the README. Set Status `Planned` and the Period start to today's
   absolute date (`YYYY-MM-DD →`).
4. Write requirements as observable behavior, one testable line each (`**FR-n**`, `**NFR-n**`).
   Following AGENTS.md, say which parts are TypeScript module work and which need native Rust
   (plus an app rebuild and restart, or a new `hatod`). Capability enforcement, ownership checks
   and trusted approvals stay in the kernel; record that as an NFR when relevant.
5. Make every acceptance criterion verifiable: a named test, a snapshot, or a specific manual
   check in the running app.
6. Add a row to the README index.
7. On GitHub, but only when the user asks or has approved it:
   - Create the `INC-NNN` label.
   - Create the epic issue (Type `Feature`, label `INC-NNN`).
   - File one issue per backlog item. Set its Type (`Feature` / `Bug` / `Task`), the `INC-NNN`
     label, one of `UI` / `Functional`, and optionally `Security` and/or `Usability`. Leave the
     Priority field unset unless the user triaged it. Record dependencies with the built-in
     blocked-by link:
     `gh api -X POST repos/ftpud/Hato/issues/<n>/dependencies/blocked_by -F issue_id=<blocker id>`.
     Use `issue_write` with `type` / `issue_fields`, or GraphQL `updateIssue(issueTypeId)`.
   - Attach each item to the epic:
     `gh api -X POST repos/ftpud/Hato/issues/<epic>/sub_issues -F sub_issue_id=$(gh api repos/ftpud/Hato/issues/<n> -q .id)`.
   - Add the `Tracking` row to `requirements.md`, and add `([#n](…))` to the matching plan lines.

   Write issue bodies with the `gh issue create --body-file` heredoc pattern, keep them free of
   personal data, and check the number-to-title mapping afterwards before cross-referencing.

## While the work is under way

- When the first commit lands, set Status to `In progress` and update the index row.
- Reference issues in commits (`Fixes #n` only when the commit fully completes the issue).
  When you finish an item, tick its line in the plan file, and close the issue or leave it for
  the user, depending on what they asked. An issue whose work is built but not yet checked live
  stays open until it has been checked.
- New bugs or work found along the way get a new issue under the same epic. Don't add them to
  the plan file only.
- Add commits to the Commits row as `` `<hash>` short summary ``. Hato and `Hato-plugins` are
  separate repos: prefix plugin commits with `Hato-plugins` or reference the `plugins.lock.json`
  pin. Never mix the two repos in one commit.
- Tick `- [x]` only after verifying it in this session (tests passed, snapshot reviewed, behavior
  observed). A built but not activated module doesn't count as verified. Say which in your reply.
- Scope changes: edit Scope and the FRs, and record what was dropped and why under **Out of scope**.
  Never renumber FR/NFR IDs. Retire one with ~~strikethrough~~ and a reason.
- When doc changes go with code changes, commit them together in the same repo. `PROJECT-DOCS/`
  belongs to the Hato repo.

## Closing an increment

1. All acceptance criteria are ticked, or moved to a later increment with a link. All child
   issues are closed or moved to another epic; close the epic.
2. Set Status to `Delivered` and set the Period end date.
3. Update the README: the index row, **and** the "What is implemented" section (add or adjust the
   bullet and link the increment). That section must always describe the current product.
   Planned and in-progress work doesn't go there.
4. Update the reference docs in `docs/` that the increment changed.
5. If the work is superseded or abandoned, use `Superseded` (link the replacement) or `Dropped`
   (give the reason). Don't delete the folder.

## Reconstructing from history

When asked to backfill increments from commits:

- `git log --reverse --format='--- %h %ad %s%n%b' --date=short`. Commit bodies carry most of the
  detail. Group by feature, not strictly by date, since milestones overlap.
- Fold lock pins, README image edits and CI runner fixes into the feature they supported.
- Pull requirements from the commit bodies and the matching `docs/*.md`. Mark them Delivered only
  when the code is on the branch, and say in the README that they were reconstructed.

## Checks before finishing

- Links resolve: `requirements.md` ↔ README index ↔ `design.md` and plans ↔ epic and issues.
- No relative dates, no personal data, no secrets.
- Report what you changed in `PROJECT-DOCS/` and on GitHub (issue numbers), and that nothing
  was committed unless the user asked.
