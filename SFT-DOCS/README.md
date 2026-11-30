# SFT-DOCS — end-user acceptance suite

Manual test sequence for the first stable release of Hato. Every `SFT-NNN-*.md` file tests one
functionality from the point of view of a person using the app. Run the files in numeric order and
record the result in the header of each file.

## Scope and gates

- **Stable** — capabilities from INC-001 to INC-017, merged to `main`. Every Stable test must Pass
  before the release can be signed off.
- **Experimental** — INC-018 (native Windows / machine policy) and INC-019 (plugin workflow blocks)
  are on `experimental`. Run only when those changes are in the build; report results separately.
- **Conditional** — INC-020 (app update check) is implemented on `experimental`. Run it with the
  Experimental suites when the build includes it.
- Platform column: **All** = macOS ARM64 and Windows x64 desktop, plus Linux where a daemon or SSH
  project is involved. Hato publishes no Linux desktop build, so Linux applies to `hatod` and SSH
  workspaces only.

## Prerequisites

1. A built release of the app on each target platform (not a source-only build unless noted).
2. A scratch Git repository with a few text files, one file to edit, and a remote to push to.
3. A small TypeScript or JavaScript sample project, and a Java sample project if Java tests run.
4. A test image (PNG) and one text file for upload/download.
5. An SSH host with a test account, and a WSL distribution on Windows, for remote tests.
6. Signed-in test accounts for the ACP providers present in the build (Claude, Codex, Copilot or
   OpenCode) and an MCP server that needs OAuth if SFT-040 runs.
7. A Hato Cloud server with an enrolled host if SFT-054/SFT-055 run; otherwise mark those Skipped
   with the reason "no server available".
8. A separate test data directory (`--data-dir`) so the suite does not touch a real workspace.

## How to run and record

- Run the suites in order; a later suite may assume state created by an earlier one (noted in
  **Preconditions**).
- For each file tick Pass, Fail or Skipped, and add the tester, date, platform and build version.
- **Any Fail in a Stable test blocks the release.** A Skipped test needs a reason; too many skips
  mean the release is not verified. Experimental and Conditional results are reported separately.
- Use a fresh test data directory when you need to repeat first-run behavior.
- Screenshots or short recordings are useful evidence for UI and motion tests.

## Automated runs (agents and CI)

Steps can be run by AI agents and CI instead of by hand ([INC-022](../PROJECT-DOCS/INC-022-agent-runnable-sft/requirements.md)).
Each annotated step names its **tier** in an HTML comment that does not show when the Markdown is rendered:

| Tier | Who runs it | How |
| --- | --- | --- |
| `headless` | `npm run sft` | `tests/sft/SFT-NNN.js` drives the real kernel and modules without a window, through the UI trees and actions |
| `live` | an agent with the GUI automation tier (planned) | needs native pointer, motion, OS windows or on-screen rendering |
| `manual` | a person | real accounts, hardware, signatures or subjective judgement |

```md
<!-- sft needs: fixture:repo, fixture:remote -->      once per file, after the header table
3. **Do:** …
   **Expect:** …
   <!-- sft s3: headless -->                          one per step; live/manual add "— reason"
```

```sh
cargo build && npm run modules:build     # the runner uses target/debug/hato and the built modules
npm run sft:list                         # coverage of every SFT by tier
npm run sft:lint                         # annotations ↔ drivers agree
npm run sft -- 016 020                   # run; also ranges (020-023) and --step s2,s5
npm run sft:probe -- --modules git-panel # outline a module's UI tree, for writing drivers
```

Results go to `sft-results/<label>/`: `SFT-NNN.json` (each step's status, checks and evidence),
`SFT-NNN.log` and `summary.md`, which lists the live and manual steps still to do. A
headless pass counts as the recorded result for that step. Fill in the file header only for steps
that a person ran. Needs beyond fixtures (`sshd`, `acp:claude`, `network`, …) are skipped unless
they are declared available in `HATO_SFT_HAVE`, for example `HATO_SFT_HAVE=network,acp:claude`.

## Index

### A. Foundation and shell

| SFT | Functionality | Platform | Gate |
| --- | --- | --- | --- |
| [001](SFT-001-first-run-setup.md) | First run and plugin setup | All | Stable |
| [002](SFT-002-app-shell-and-bars.md) | App shell, top/bottom bars, execution machine | All | Stable |
| [003](SFT-003-layout-docking-and-reset.md) | Layout, docking, panel sharing, reset | All | Stable |
| [004](SFT-004-rails-and-panel-navigation.md) | Halo rails, badges, panel navigation | All | Stable |
| [005](SFT-005-settings-basics.md) | Settings modal, search, field types | All | Stable |
| [006](SFT-006-appearance-and-motion.md) | Themes, wallpapers, motion, panel effects | All | Stable |
| [007](SFT-007-typography-and-table-density.md) | Typography and table/list density | All | Stable |
| [008](SFT-008-modules-hot-swap.md) | Modules panel, build/activate/rollback | All | Stable |
| [009](SFT-009-security-approvals-and-audit.md) | Native approvals, auto-approve, audit log | All | Stable |

### B. Projects and files

| SFT | Functionality | Platform | Gate |
| --- | --- | --- | --- |
| [010](SFT-010-local-project.md) | Add and use a local project | All | Stable |
| [011](SFT-011-project-groups.md) | Project groups, ordering, assignment | All | Stable |
| [012](SFT-012-ssh-project.md) | Add and use an SSH project | All | Stable |
| [013](SFT-013-wsl-project.md) | Add and use a WSL project | Windows | Stable |
| [014](SFT-014-git-task-worktree.md) | Git tasks and worktrees | All | Stable |
| [015](SFT-015-file-explorer.md) | Files panel, filter, upload/download, reveal | All | Stable |
| [016](SFT-016-editor-basics.md) | Editor tabs, autosave, Markdown, diffs | All | Stable |
| [017](SFT-017-path-highlights-and-file-colors.md) | Path highlights and file colors | All | Stable |

### C. Languages and Git

| SFT | Functionality | Platform | Gate |
| --- | --- | --- | --- |
| [018](SFT-018-language-server-setup.md) | Enable language servers, install dependencies | All | Stable |
| [019](SFT-019-editor-language-features.md) | Hover, completion, definition, symbols | All | Stable |
| [020](SFT-020-git-status-and-commit.md) | Git status, changesets, commit and push | All | Stable |
| [021](SFT-021-git-branch-and-remote-ops.md) | Branch menu, fetch, pull, push | All | Stable |
| [022](SFT-022-git-stashes.md) | Stash, pop, apply, delete | All | Stable |
| [023](SFT-023-git-history.md) | Commit graph, refs, history diffs | All | Stable |
| [024](SFT-024-latest-changes-and-task-changes.md) | Latest changes and task changes panels | All | Stable |
| [025](SFT-025-change-capture-and-inline-diffs.md) | Change capture and inline diffs in chat | All | Stable |

### D. Terminals, run/debug and browser

| SFT | Functionality | Platform | Gate |
| --- | --- | --- | --- |
| [026](SFT-026-terminal-basics.md) | Terminal tabs, output, interrupt, restart | All | Stable |
| [027](SFT-027-terminal-persistence.md) | Persistent local and SSH terminals | All | Stable |
| [028](SFT-028-run-configurations.md) | Run configurations, detect, import/export | All | Stable |
| [029](SFT-029-run-and-debug.md) | Run, debug, breakpoints, stepping, variables | All | Stable |
| [030](SFT-030-browser-sessions.md) | Create and use a browser session | macOS/Windows | Stable |
| [031](SFT-031-browser-agent-tools-and-network.md) | Agent browser tools and network log | macOS/Windows | Stable |

### E. AI chat, agents and MCP

| SFT | Functionality | Platform | Gate |
| --- | --- | --- | --- |
| [032](SFT-032-ai-chat-basics.md) | New chat, streaming, stop, history, delete | All | Stable |
| [033](SFT-033-acp-adapters-and-profiles.md) | Install adapters, provider profiles, auth | All | Stable |
| [034](SFT-034-provider-sessions.md) | New, resume, load, fork, close, delete | All | Stable |
| [035](SFT-035-chat-modes-models-and-slash-commands.md) | Modes, models, slash commands, images, skills | All | Stable |
| [036](SFT-036-chat-permissions-and-elicitation.md) | Tool permissions, elicitation, MCP reconnect | All | Stable |
| [037](SFT-037-usage-meters.md) | Plan usage meters and remaining display | All | Stable |
| [038](SFT-038-background-agents.md) | Create, steer, stop and remove background agents | All | Stable |
| [039](SFT-039-agent-mcp-tools.md) | Agent tools for agents, terminals, tasks, skills | All | Stable |
| [040](SFT-040-mcp-servers.md) | Add MCP servers, OAuth sign-in, tools, import | All | Stable |
| [041](SFT-041-module-tools-mcp.md) | Allow/deny module MCP commands, self-config | All | Stable |
| [042](SFT-042-library.md) | Skills and agent instructions in the Library | All | Stable |
| [043](SFT-043-prompt-history.md) | Prompt history and change review | All | Stable |
| [044](SFT-044-conversation-handoff.md) | Switch provider mid-conversation | All | Stable |

### F. Workflows

| SFT | Functionality | Platform | Gate |
| --- | --- | --- | --- |
| [045](SFT-045-workflow-library-and-import.md) | Create, import, export, delete workflows | All | Stable |
| [046](SFT-046-workflow-designer.md) | Designer blocks, fields, connections | All | Stable |
| [047](SFT-047-workflow-runs-and-prompts.md) | Start, stop, answer, text input, output | All | Stable |
| [048](SFT-048-workflow-triggers-and-queues.md) | HTTP/socket/file triggers and queues | All | Stable |
| [049](SFT-049-workflow-plugin-blocks.md) | Plugin-defined blocks and secret settings | All | Experimental |

### G. Remote runtime, Cloud and platforms

| SFT | Functionality | Platform | Gate |
| --- | --- | --- | --- |
| [050](SFT-050-local-daemon-consent.md) | Daemon install consent and status | All | Stable |
| [051](SFT-051-remote-runtime-and-tunnels.md) | Remote daemon, plugin push, port forwarding | SSH/WSL | Stable |
| [052](SFT-052-machine-policy.md) | Machine limits, denied capabilities | SSH/WSL | Experimental |
| [053](SFT-053-ssh-hardening.md) | Host keys, password login, connections | All | Stable |
| [054](SFT-054-cloud-sign-in-and-hosts.md) | Cloud sign-in, enroll, approve hosts | All | Stable |
| [055](SFT-055-cloud-projects-and-activity.md) | Cloud projects, open, activity, revoke | All | Stable |
| [056](SFT-056-platform-windows-and-wsl.md) | Windows install, native folders, WSL | Windows | Stable |
| [057](SFT-057-platform-macos-and-linux.md) | macOS install and Linux daemon artifacts | macOS/Linux | Stable |

### H. Plugins, release and reliability

| SFT | Functionality | Platform | Gate |
| --- | --- | --- | --- |
| [058](SFT-058-plugin-marketplace.md) | Marketplace install, enable, disable, uninstall | All | Stable |
| [059](SFT-059-plugin-updates-and-dependencies.md) | Plugin updates and dependency resolution | All | Stable |
| [060](SFT-060-setup-wizard-presets.md) | First-run presets and retry | All | Stable |
| [061](SFT-061-release-artifact-verification.md) | Release assets, signatures, SHA256SUMS | All | Stable |
| [062](SFT-062-persistence-and-scoped-settings.md) | Settings and scopes survive restart | All | Stable |
| [063](SFT-063-performance-and-idle.md) | Responsiveness, idle usage, large lists | All | Stable |
| [064](SFT-064-error-recovery-and-crash-logging.md) | Offline, errors, stale daemon, crash logs | All | Stable |
| [065](SFT-065-app-update-check.md) | Update-available notice in the rail | macOS, Windows | Experimental |

## Coverage map

- **INC-001–017** → SFT-001 to SFT-064 (each file names its increment in the header).
- **INC-018** → SFT-013, SFT-052, SFT-056. **INC-019** → SFT-049. **INC-020** → SFT-065.
- Hato-plugins service modules → SFT-018 to SFT-055; UI modules → SFT-001 to SFT-043 and
  SFT-045 to SFT-055.
- Native kernel behavior (grants, daemon, SSH, Cloud, PTY, policy) → SFT-009, SFT-026, SFT-027,
  SFT-050 to SFT-057.
