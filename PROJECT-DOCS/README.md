# Hato — Project documentation

This folder tracks Hato's development as a sequence of **Product Increments (PIs)**. Each
increment is one shippable milestone with its goal, scope, requirements, acceptance criteria and
the commits that delivered it.

INC-001 to INC-018 were reconstructed from the Git history (2026-11-02 → 2026-11-28, 160 commits).
From now on, increments are written **before** the work starts and kept current while it is
under way (see [Maintaining these docs](#maintaining-these-docs)).

## What Hato is

Hato is a native desktop workspace for projects, files, Git, terminals and AI agents. Projects
can be local, on an SSH host, in WSL, or reached through Hato Cloud. A small Rust kernel owns
rendering, operating-system access, resource handles and security. Product features live in
TypeScript plugins that can be rebuilt and swapped while the app runs. Background agents and
workflows run in a workspace daemon (`hatod`), so they keep going when the desktop disconnects.

## What is implemented

### Platform and architecture
- **Rust kernel with plugins you can swap at runtime.** Modules describe UI as data, and the
  kernel renders it natively. Kernel-owned resources, such as terminals and processes, survive a
  module reload.
  ([INC-001](INC-001-microkernel-hot-swappable-modules/requirements.md))
- **Security.** Modules get only the capabilities they're granted. The kernel shows trusted
  approval prompts and writes an audit log. Users can opt in to auto-approve.
  ([INC-001](INC-001-microkernel-hot-swappable-modules/requirements.md),
  [INC-012](INC-012-run-configurations-debugger-security/requirements.md))
- **Plugin platform and marketplace.** Plugins have manifests and permissions and are grouped into
  versioned packages in the separate `Hato-plugins` repo. Users install them from Settings →
  Plugins. Development checkouts reload live.
  ([INC-004](INC-004-plugin-platform-daemon-background-agents/requirements.md),
  [INC-008](INC-008-plugin-marketplace-repository/requirements.md))
- **Workspace daemon (`hatod`).** It runs on the local machine, SSH hosts, WSL and native Windows.
  It asks for consent before its first install on a machine, and machine owners can set limits
  on what plugins may do there.
  ([INC-004](INC-004-plugin-platform-daemon-background-agents/requirements.md),
  [INC-018](INC-018-native-windows-platform-machine-policy/requirements.md))
- **Builds.** Signed macOS ARM64 and Linux releases, plus a Windows x64 build. You can switch a
  module between its bundled build and saved updated builds.
  ([INC-006](INC-006-releases-branding-module-versions/requirements.md))

### Where projects can run
- **SSH.** Key, agent and password sign-in. Commands and terminals go through the daemon socket.
  Supports port forwarding and up to 16 connections per machine.
  ([INC-007](INC-007-windows-wsl-ssh/requirements.md))
- **Windows.** WSL distributions and native Windows folders. Native Windows folders are still
  experimental.
  ([INC-007](INC-007-windows-wsl-ssh/requirements.md),
  [INC-018](INC-018-native-windows-platform-machine-policy/requirements.md))
- **Hato Cloud.** A relay to enrolled hosts, with device authorization. Files and processes are
  limited to the project, and agent activity can be viewed remotely.
  ([INC-013](INC-013-hato-cloud/requirements.md))

### Workspace and developer tools
- **Interface.** Docking layout, settings that can be set per workspace, wallpapers and themes.
  The Halo shell has floating rails, animations, and respects the system reduce-motion setting.
  ([INC-002](INC-002-workspace-shell-acp-chat/requirements.md),
  [INC-014](INC-014-motion-browser-halo-shell/requirements.md))
- **Terminals, Git and files.** Terminals, Git changes and changesets, live diffs, a branch menu,
  file trees, and file transfers.
  ([INC-003](INC-003-terminals-git-module-mcp/requirements.md),
  [INC-010](INC-010-native-ui-primitives-visual-review/requirements.md))
- **Code editor.** Plugins supply language features such as hover, completion and go-to-definition,
  plus color schemes, semantic highlighting and editor fonts.
  ([INC-009](INC-009-code-editor-language-seams/requirements.md))
- **Run and debug.** Run configurations and a debugger with breakpoints, stepping and variable
  inspection. Java is supported.
  ([INC-012](INC-012-run-configurations-debugger-security/requirements.md))
- **Browser.** A built-in browser that keeps sign-ins between sessions and that agents can control.
  ([INC-014](INC-014-motion-browser-halo-shell/requirements.md))

### AI agents
- **Chat with coding agents.** Uses the Agent Client Protocol (ACP) with Codex, GitHub Copilot,
  OpenCode and Claude. Supported features are tracked per provider in `docs/ACP_CAPABILITIES.md`.
  ([INC-002](INC-002-workspace-shell-acp-chat/requirements.md),
  [INC-016](INC-016-acp-capabilities-subagents/requirements.md))
- **Background agents.** They run in the daemon and keep working after the desktop disconnects.
  Their subagents appear nested under them, and the files they change are recorded for review.
  ([INC-004](INC-004-plugin-platform-daemon-background-agents/requirements.md),
  [INC-016](INC-016-acp-capabilities-subagents/requirements.md))
- **MCP.** Plugins can expose their features as tools for agents, and MCP servers that need
  sign-in are supported.
  ([INC-003](INC-003-terminals-git-module-mcp/requirements.md),
  [INC-005](INC-005-visual-workflows-mcp-auth/requirements.md))
- **Library.** Stores skills and agent instruction templates, editable as tabs in the editor. When
  you switch provider mid-conversation, Hato hands over a summary.
  ([INC-011](INC-011-library-conversation-continuity/requirements.md))
- **Visual workflows.** Graphs of agents, scripts and tools that keep running in the daemon. Runs
  can be started by HTTP, socket or file triggers, use queues between steps, and take text input.
  ([INC-005](INC-005-visual-workflows-mcp-auth/requirements.md),
  [INC-017](INC-017-workflow-triggers-queues/requirements.md))

### Performance
- Rendering, SSH and SFTP were tuned so the app stays responsive on remote projects and uses
  little CPU and GPU when idle. ([INC-015](INC-015-rendering-remote-performance/requirements.md))

## Increment index

| PI | Feature | Period (2026) | Status |
| --- | --- | --- | --- |
| [INC-001](INC-001-microkernel-hot-swappable-modules/requirements.md) | Rust kernel and swappable TypeScript modules | 11-02 | Delivered |
| [INC-002](INC-002-workspace-shell-acp-chat/requirements.md) | Workspace shell and AI chat over ACP | 11-02 → 11-03 | Delivered |
| [INC-003](INC-003-terminals-git-module-mcp/requirements.md) | Terminals, Git and module MCP tools | 11-03 → 11-05 | Delivered |
| [INC-004](INC-004-plugin-platform-daemon-background-agents/requirements.md) | Plugin platform, workspace daemon, background agents | 11-03 | Delivered |
| [INC-005](INC-005-visual-workflows-mcp-auth/requirements.md) | Visual workflows and MCP sign-in | 11-04 → 11-05 | Delivered |
| [INC-006](INC-006-releases-branding-module-versions/requirements.md) | Signed releases, branding, module version switching | 11-04 → 11-06 | Delivered |
| [INC-007](INC-007-windows-wsl-ssh/requirements.md) | Windows, WSL and SSH hardening | 11-06 → 11-12 | Delivered |
| [INC-008](INC-008-plugin-marketplace-repository/requirements.md) | Plugin marketplace and separate plugin repo | 11-10 | Delivered |
| [INC-009](INC-009-code-editor-language-seams/requirements.md) | Code editor and language features | 11-11 → 11-12 | Delivered |
| [INC-010](INC-010-native-ui-primitives-visual-review/requirements.md) | Native UI controls and visual review | 11-10 → 11-17 | Delivered |
| [INC-011](INC-011-library-conversation-continuity/requirements.md) | Library and conversation handoff | 11-13 → 11-20 | Delivered |
| [INC-012](INC-012-run-configurations-debugger-security/requirements.md) | Run configurations, debugger, security approvals | 11-21 → 11-23 | Delivered |
| [INC-013](INC-013-hato-cloud/requirements.md) | Hato Cloud | 11-23 → 11-24 | Delivered |
| [INC-014](INC-014-motion-browser-halo-shell/requirements.md) | Animations, browser sessions, Halo shell | 11-24 → 11-25 | Delivered |
| [INC-015](INC-015-rendering-remote-performance/requirements.md) | Rendering and remote performance | 11-25 → 11-26 | Delivered |
| [INC-016](INC-016-acp-capabilities-subagents/requirements.md) | ACP features and subagents | 11-26 | Delivered |
| [INC-017](INC-017-workflow-triggers-queues/requirements.md) | Workflow triggers, queues, Text Input | 11-27 | Delivered |
| [INC-018](INC-018-native-windows-platform-machine-policy/requirements.md) | Native Windows, OS-neutral SDK, machine limits | 11-27 → 11-28 | In progress · epic [#27](https://github.com/ftpud/Hato/issues/27) |
| [INC-019](INC-019-workflow-plugin-blocks/requirements.md) | Plugin-defined workflow blocks | 11-29 | Delivered · epic [#28](https://github.com/ftpud/Hato/issues/28) |
| [INC-020](INC-020-app-update-check/requirements.md) | App update check and rail notification | 11-29 → | In progress |
| [INC-021](INC-021-cloud-remote-control/requirements.md) | Cloud remote control host boundary | 11-30 → | In progress |
| [INC-022](INC-022-agent-runnable-sft/requirements.md) | Agent-runnable SFT acceptance suite | 11-30 → | In progress |
| [INC-023](INC-023-tool-check/requirements.md) | Tool check: required programs on every machine | 12-08 → | In progress |

## Maintaining these docs

### What belongs here

- **`PROJECT-DOCS/`** records *what* we are building, *why*, and when it's done. It is organized
  by increment and is the history of the product.
- **`docs/`, `ARCHITECTURE.md` and `PLUGIN-DOCS/`** describe *how* things currently work. Keep
  them as reference material and link to them from increments rather than copying their content.
- **Plugin work** in the `Hato-plugins/` repo belongs to the same increment as the Hato work it
  goes with. Name its commits or its `plugins.lock.json` pin in the increment's Commits row.

### GitHub issues and labels

Docs and issues split the work like this. `requirements.md` says **what** done means. GitHub
issues on [ftpud/Hato](https://github.com/ftpud/Hato/issues) track the **remaining work** and
who is doing it.

- **Every open increment (Planned or In progress) has one epic issue.** It has type `Feature`
  and the increment label (for example `INC-019`). Its body links to the spec and has a task list
  of its child issues, and the children are attached as GitHub sub-issues. The spec's `Tracking`
  row links back to the epic.
- **Each backlog item is one issue.** Examples: a phase, an open checklist line from a plan, or a
  bug found during the work. Give it the increment label and link the spec and plan in its body.
  In the plan file, add the issue link to that line, as in
  [windows-plan.md](INC-018-native-windows-platform-machine-policy/windows-plan.md). Once an item
  has an issue, the issue is the source of truth for its status.
- **Delivered increments (INC-001 to INC-017) have no issues.** Only open them for follow-up
  bugs, and give those the increment label.
- **Don't keep loose TODO files in the repo root.** Move a plan into its increment folder and file
  its open items as issues.

Classify each issue with GitHub's built-in fields, plus a few labels:

| What | Values | Rule |
| --- | --- | --- |
| **Type** (issue type) | `Feature`, `Bug`, `Task` | Exactly one. `Task` covers tests, releases, CI and docs. Epics are `Feature` |
| **Priority** (issue field) | `Urgent`, `High`, `Medium`, `Low` | Set during triage. Leave unset if untriaged |
| **Effort** (issue field) | `High`, `Medium`, `Low` | Optional estimate |
| Label `INC-NNN` | one per open increment | Every issue, including the epic |
| Label `UI` / `Functional` | one of the two | `UI` for panels, controls and presentation; `Functional` for behavior, runtime, platform and tooling. Epics don't get one |
| Label `Security` / `Usability` | optional, either or both | Add only when the issue is mainly about permissions, isolation, secrets or trust, or about ease of use, setup or hints |

Dependencies use GitHub's built-in **blocked by** relationship. Keep a "Blocked by #N" line in
the body too. Whether a change is native, module or SDK work belongs in the issue body (and the
`[N]` / `[M]` / `[S]` markers in plans), not in a label.

Issue templates are in `.github/ISSUE_TEMPLATE/`. To create a label for a new increment:
`gh label create INC-NNN -R ftpud/Hato --color 5319e7 --description "<feature>"`.

### When to start a new increment

Start one for a user-visible feature or a platform capability that is planned, built and shipped
as a unit, such as a new panel, a new place projects can run, or a new agent capability.

Don't start one for bug fixes, plugin lock pins, CI tweaks, README edits or small polish. Add
those to the Commits row of the increment they belong to. Once that increment is Delivered, list
them under a `## Follow-ups` section in its file instead.

If one piece of work grows past one goal, split it into two increments.

### Creating an increment

1. Take the next free number. Numbers are never reused or renumbered.
2. Create `INC-NNN-<short-kebab-feature>/requirements.md` using the template below.
3. Add a row to the [increment index](#increment-index) with status **Planned**.
4. Create the `INC-NNN` label and the epic issue, file the backlog items as sub-issues, and fill
   in the `Tracking` row.
5. Commit the spec before or together with the first implementation commit.

You can add more files to the folder, such as `design.md`, `decisions.md`, screenshots or test
notes. `requirements.md` is the only required file.

### Keeping it up to date during the work

- Set **Status** to **In progress** when work starts.
- Add commit hashes to the Commits row as they land. Hato and `Hato-plugins` commits stay in
  separate repos, so name the repo for plugin commits.
- Tick an acceptance criterion (`- [x]`) only once it has been verified, for example by a passing
  test, a snapshot, or a manual check in the running app.
- If scope changes, edit the Scope and FR lists, and briefly note what was dropped and why under
  **Out of scope**.
- Requirement IDs (`FR-n`, `NFR-n`) are stable. Don't renumber them. Remove one by striking it
  through and noting why.

### Closing an increment

1. Every acceptance criterion is ticked, or moved to a later increment with a link to it. All
   child issues are closed or moved to another epic, and the epic issue is closed.
2. Set **Status** to **Delivered** and fill in the end date of the Period.
3. Update the index row and the [What is implemented](#what-is-implemented) section in this
   README. That section must always describe the current product.
4. Update the reference docs in `docs/` that the increment changed.

### Status values

| Status | Meaning |
| --- | --- |
| Planned | Spec written, work not started |
| In progress | Commits are landing; some acceptance criteria are still open |
| Delivered | All acceptance criteria met and merged to `main` |
| Superseded | Replaced by a later increment; link to it |
| Dropped | Abandoned; give the reason |

### Template

```markdown
# INC-NNN — <Feature title>

| | |
| --- | --- |
| Status | Planned |
| Period | YYYY-MM-DD → |
| Commits | `<hash>` <summary> · Hato-plugins `<hash>` <summary> |
| Tracking | Epic #<n> · items #<a>–#<b> (label `INC-NNN`) |
| Related docs | `docs/<FILE>.md` |

## Goal

One paragraph: the user or platform outcome and why it matters.

## Scope

In scope:
- ...

Out of scope:
- ...

## Functional requirements

- **FR-1** <What the user or system can do; one testable behavior per line.>

## Non-functional requirements

- **NFR-1** <Security, performance, architecture, or compatibility constraint.>

## Acceptance criteria

- [ ] <How we verify it: a test, a snapshot, or a manual check.>
```

### Conventions

- Write requirements as observable behavior ("Users can…", "The daemon refuses…"), not as
  implementation steps.
- Follow `AGENTS.md`: for each requirement, say whether it lives in a TypeScript module or needs
  native Rust work. Security and capability rules always stay in the kernel.
- Use absolute dates (`2026-11-28`), not relative ones.
- Keep each increment's `requirements.md` short enough to read in a few minutes. Put long design
  material in a separate file in the same folder.
