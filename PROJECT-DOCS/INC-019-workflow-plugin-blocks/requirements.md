# INC-019 — Plugin-defined workflow blocks

| | |
| --- | --- |
| Status | Planned |
| Period | 2026-11-29 → |
| Commits | — |
| Tracking | Epic [#28](https://github.com/ftpud/Hato/issues/28) · phases #22–#26 (label `INC-019`) |
| Related docs | [design.md](design.md) (full design and phase checklist), `docs/WORKFLOWS.md`, `docs/PLUGINS.md`, `HatoCloud/TODO-remote-control.md` |

## Goal

Let a plugin add its own workflow block types (palette entry, settings form, runtime behavior,
live status) for a user's specific needs, without changing Hato or the built-in modules. The
same block state appears on the desktop and in Hato Cloud.

Today the set of blocks is fixed: `WorkflowBlockType` and `WORKFLOW_BLOCKS` in `sdk/workflows.ts`,
and the `switch` in `workflow-runner/src/engine.ts` fails with `Unsupported block type` for
anything else. The `workflows-panel` palette and settings fields are already built from the
catalog, so most of the work is passing new data through.

## Scope

In scope:
- Manifest contribution `contributes.workflowBlocks` with three roles: `step`, `trigger` and
  `capability`.
- Module methods a plugin implements: `workflowBlock.run`, `workflowBlock.action`,
  `workflowBlock.cancel` and `workflowBlock.capability`.
- Runner methods a plugin can call: `blockUpdate`, `blockAsk`, `blockLog` and `fire`.
- `WorkflowBlockCard`: a data-only status card shared by desktop and Cloud.
- A generic callee-side call grant in the kernel. This is the only native change.
- Generated palette, settings forms and card rendering in `workflows-panel`.
- An example plugin, tests and docs.

Out of scope (open questions in [design.md](design.md#open-questions)):
- Multiple named inputs per block.
- Warnings when the installed plugin version differs from the one a block was saved with.
- A "workflow blocks" category in the marketplace.

## Functional requirements

- **FR-1** A plugin declares blocks in its manifest. Each type is namespaced `<pluginId>.<name>`
  and has a label, summary, group, color, icon, role, settings, routes, and input and output
  schemas.
- **FR-2** Contributions are validated (id pattern, namespace matches the plugin, setting types,
  routes, size limits). Malformed entries are skipped and never thrown.
- **FR-3** Settings fields come from a fixed set: `text`, `textarea`, `number`, `boolean`,
  `select`, `secret` and `template`. Template text is filled in (for example `{{input}}`) before
  the call.
- **FR-4** Built-in and plugin blocks share one merged catalog for the palette, block info and
  `validateWorkflow`.
- **FR-5** A workflow that uses a plugin which isn't installed on the run's machine fails
  validation with "Plugin <id> is not installed on this machine", not at run time.
- **FR-6** A **step** block runs through `workflowBlock.run` with the block's timeout. A returned
  `route` selects a named output path, the same way yes/no paths work.
- **FR-7** Cancelling a run or a block calls `workflowBlock.cancel`. A call that ignores the
  cancel is abandoned after a grace period.
- **FR-8** A plugin can update its block's live card, ask the user a text, yes/no or choice
  question (using the same pause and answer path as `user_prompt`), and append to the log. The
  runner checks that the caller owns the block type and that the run and block exist.
- **FR-9** **Trigger** blocks are armed when the workflow starts and disarmed when it stops.
  `fire` starts armed runs or wakes armed trigger blocks.
- **FR-10** **Capability** blocks give connected agents MCP tools or instructions through
  `workflowBlock.capability`. Failures appear in `workflow_connections`.
- **FR-11** Agents call plugin blocks through `workflow_use_block`, just like built-in blocks.
- **FR-12** The desktop panel groups the palette by `group`, generates settings forms (secret
  fields masked), renders cards (status, fields, progress, log tail, actions), and shows clear
  states for missing, disabled, not-on-this-machine and version-mismatched plugins.
- **FR-13** Card action buttons reach the plugin through `workflow-runner` → `workflowBlock.action`.
- **FR-14** A block's `cloud` setting controls what Hato Cloud sees: `none`, `status` (the
  default) or `interact`. It is enforced on the host.

## Non-functional requirements

- **NFR-1** Secret settings are stored in persistence, keyed by workflow and block id. They are
  never kept in the workflow definition, exported, synced to Cloud, logged, put in block output,
  or passed to agents.
- **NFR-2** Cards are data only (no `UiNode` trees), so a plugin can't draw fake trusted approval
  UI. Card fields and log tail are size-limited.
- **NFR-3** The kernel grant is generic: a plugin opts in to being called by `workflow-runner`,
  and only for named method prefixes (`workflowBlock.*`), checked on every call. The existing
  plugin approval prompt shows it as "Lets workflows run its blocks".
- **NFR-4** Blocks run on the machine that runs the workflow (the workspace daemon), where the
  plugin must be installed and enabled.
- **NFR-5** Disabling or hot-reloading a plugin mid-run fails only that block, with a clear
  message, and never loses the run.
- **NFR-6** Bump `WORKFLOW_RUNNER_VERSION`.
- **NFR-7** The kernel grant needs an app rebuild and restart, and a new `hatod` on remote and
  Cloud hosts. Everything else is module work that can be hot reloaded.

## Delivery phases

The detailed checklists are in [design.md](design.md).

| Phase | Repo | Content |
| --- | --- | --- |
| 1 Contract (#22) | Hato `sdk/` | Contribution, setting and card types; `collectWorkflowBlocks`, `blockCatalog`, validation |
| 2 Kernel grant (#23) | Hato `kernel/` | Callee-side call grant, approval text, tests, docs |
| 3 Runner (#24) | Hato-plugins `workflow-runner` | Plugin block execution, cancel, runner API, card storage, roles, secrets |
| 4 Desktop UI (#25) | Hato-plugins `workflows-panel` | Palette, generated forms, card renderer, actions, plugin states |
| 5 Example and tests (#26) | Hato-plugins `example-blocks`, both repos' tests | Example plugin, unit and runner tests, hot-reload check, docs |

## Acceptance criteria

- [ ] Unit tests: contribution validation, catalog merge, workflow validation with plugin types.
- [ ] Kernel tests: `workflow-runner` may call only `workflowBlock.*` on an opted-in plugin.
- [ ] Runner tests: run, routes, cancel, ask/answer, card updates, missing plugin, timeout.
- [ ] The `example-blocks` plugin's step, ask, trigger and capability blocks work in a live workflow.
- [ ] Editing the example plugin while a run is open hot-reloads it without losing the run.
- [ ] Secret values don't appear in exports, logs, block output or Cloud sync.
- [ ] `docs/WORKFLOWS.md` section and a hato-plugins skill page on writing blocks.
