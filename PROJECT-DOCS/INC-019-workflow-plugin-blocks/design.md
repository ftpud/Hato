# Workflows: custom block types from plugins

Goal: a plugin can add its own workflow block types (palette entry, settings form, runtime
behaviour, live status) for a user's specific needs, without changes to Hato or the built-in
modules. The same block state is shown on the desktop and in Hato Cloud
(see `HatoCloud/TODO-remote-control.md`).

Today the block set is closed: `WorkflowBlockType` in `sdk/workflows.ts`, the `WORKFLOW_BLOCKS`
catalog, and the `switch` in `workflow-runner/src/engine.ts` end with
`Unsupported block type`. The editor (`workflows-panel`) already builds its palette and fields from
the catalog, so most of the work is data plumbing.

Repos: `sdk/` and `kernel/` live here; `workflow-runner`, `workflows-panel` and the example plugin
live in `Hato-plugins/`. Commit separately.

## Design

### Manifest contribution

```json
"contributes": {
  "workflowBlocks": [{
    "type": "jira.create_issue",
    "label": "Create Jira issue",
    "summary": "Creates an issue and returns its key.",
    "group": "Jira",
    "color": "#2f6fd0",
    "iconSvg": "<svg …/>",
    "role": "step",
    "tool": true,
    "settings": [
      { "key": "project", "label": "Project", "type": "text", "template": true },
      { "key": "kind", "label": "Type", "type": "select", "options": ["Bug", "Task"], "default": "Task" },
      { "key": "token", "label": "API token", "type": "secret" }
    ],
    "routes": ["created", "failed"],
    "inputSchema": { "type": "string" },
    "outputSchema": { "type": "object" },
    "cloud": "interact"
  }]
}
```

- `type` is always `<pluginId>.<name>`, so it never clashes with built-ins or other plugins.
- `role`: `step` (runs and returns output), `trigger` (starts or wakes a run), `capability`
  (adds tools or an MCP server to connected agents; never executes on its own).
- `settings` field types are a fixed set: `text`, `textarea`, `number`, `boolean`, `select`,
  `secret`, `template` (`template: true` on text renders `{{input}}` etc. before the call).
- `secret` values go to persistence keyed by workflow and block id; never stored in the definition,
  exported, synced to the cloud, or passed to agents.
- `routes`: named output paths, like the yes/no paths. An empty list means plain follow edges.
- `cloud`: `none` (hidden from the cloud), `status` (card only), `interact` (card and actions).
  Default `status`. Enforced on the host, not by the cloud.

### Module methods (the plugin's service)

```ts
"workflowBlock.run"(args: { type; config; input; run: { id; workflowId; root }; block: { id; label } })
  → { output: string; route?: string }
"workflowBlock.action"(args: { type; run; block; actionId; value? }) → void
"workflowBlock.cancel"(args: { type; run; block }) → void
// capability role only:
"workflowBlock.capability"(args: { type; config; run; block }) → { mcp?: AgentMcp; instructions?: string }
```

### Runner API the plugin may call (`calls: ["workflow-runner"]`)

- `blockUpdate({ run, block, card })`: set the live status card.
- `blockAsk({ run, block, question, kind: "text" | "yesno" | "choice", options? })` → answer.
  Uses the same pause/answer path as `user_prompt`.
- `blockLog({ run, block, kind, text })`.
- `fire({ type, workflowId?, input })` (trigger role): starts armed runs or wakes armed trigger blocks.

### Block card (shared with Hato Cloud)

```ts
interface WorkflowBlockCard {
  status?: string;                       // short, e.g. "Creating issue"
  title?: string;
  fields?: { label: string; value: string }[];   // max 8, values trimmed
  log?: string[];                        // tail, max 20 lines
  progress?: number;                     // 0..1
  actions?: { id: string; label: string; kind: "button" | "text" | "confirm"; danger?: boolean }[];
}
```

Data only: no `UiNode` trees, so a plugin cannot draw fake trusted approval UI. Built-in blocks
produce the same card (agent, prompt, script, timer, trigger…) so one renderer serves both.

### Permission to call plugins (the one native change)

The kernel only allows calls a module declares in `calls`, and `workflow-runner` cannot list plugins
in advance. A plugin that contributes `workflowBlocks` opts in from its own side: the kernel lets
`workflow-runner` call that plugin's `workflowBlock.*` methods only. Shown in the existing plugin
approval prompt as "Lets workflows run its blocks". Keep it generic (a callee-side grant for named
method prefixes) so other extension points can reuse it.

### Placement

Blocks run on the machine that runs the workflow (the workspace daemon). The plugin must be
installed and enabled there. A missing plugin is a validation issue, not a crash at run time.

## Phase 1: contract (sdk)

- [x] `WorkflowBlockContribution`, `WorkflowBlockSetting`, `WorkflowBlockCard` types in
      `sdk/workflows.ts`; document `contributes.workflowBlocks` in `sdk/plugins.ts`.
- [x] `WorkflowBlock.type` accepts `WorkflowBlockType | \`${string}.${string}\``; add
      `config?: Record<string, Json>` for plugin settings.
- [x] `collectWorkflowBlocks(plugins)`: validate contributions (id pattern, namespace matches the
      plugin id, settings types, routes, size limits); malformed entries skipped, never thrown.
- [x] One merged catalog helper (`blockCatalog(contributions)`) used by `blockInfo` callers instead
      of the static `WORKFLOW_BLOCKS` array.
- [x] `validateWorkflow` with the merged catalog: unknown plugin type → "Plugin <id> is not installed
      on this machine"; required settings; route labels against `routes`; `path` edges allowed from
      blocks with routes.
- [x] Bump `WORKFLOW_RUNNER_VERSION`.

## Phase 2: kernel grant

- [x] Callee-side call grant in `kernel/src/grants.rs`: manifest contribution → allow
      `workflow-runner` to call `workflowBlock.*` on the plugin. Method-prefix check on every call.
- [x] Plugin approval prompt text; tests next to the existing `call:` escalation tests.
- [x] Note in `docs/PLUGINS.md` and `sdk/types.ts` comments.
- [x] Requires an app rebuild and restart (and a new hatod for remote/Cloud hosts).

## Phase 3: workflow-runner

- [x] `default:` branch in `engine.ts`: look up the contribution, render template settings, call
      `workflowBlock.run` with the block timeout; apply `route` like yes/no paths.
- [x] Cancellation: run cancel and block cancel call `workflowBlock.cancel`; a call that ignores
      cancel is abandoned after a grace period.
- [x] `blockUpdate`, `blockAsk`, `blockLog`, `fire` methods; verify the caller owns the block
      type (`<callerId>.*`) and the run/block exist.
- [x] Store the card in `WorkflowBlockState.card` (bounded); emit run updates as today.
- [x] Capability role: collect `workflowBlock.capability` for connected agents next to the
      built-in MCP/browser capability blocks; surface failures in `workflow_connections`.
- [x] Tool role: agents call plugin blocks through `workflow_use_block` like built-ins.
- [x] Trigger role: arm/disarm on workflow start/stop; `fire` delivers input to armed blocks.
- [x] Secrets: read from persistence at call time, never logged or put in block output.
- [x] Plugin disabled or reloaded mid-run: block fails with a clear message; hot reload of the
      plugin does not lose the run.

## Phase 4: workflows-panel (desktop UI)

- [x] Palette groups from `group`; icon and colour from the contribution.
- [x] Settings form generated from `settings` (secret fields masked, saved to persistence).
- [x] Canvas card and run view render `WorkflowBlockCard` (status, fields, progress, log tail,
      action buttons). Built-in blocks move to the same renderer where it fits.
- [x] Action buttons call `workflow-runner` → `workflowBlock.action`.
- [x] States: plugin missing, disabled, not on this machine, version mismatch.

## Phase 5: example plugin and tests

- [x] `Hato-plugins/modules/services/example-blocks`: a step block with routes, a block that asks
      the user and updates its card, a trigger block, a capability block.
- [x] Unit tests: contribution validation, catalog merge, workflow validation with plugin types.
- [x] Runner tests: run, routes, cancel, ask/answer, card updates, plugin missing, timeout.
- [x] Hot reload: edit the example plugin while a run is open (`tests/integration/workflow-plugin-blocks.js`).
- [x] Docs: `docs/WORKFLOWS.md` section and a hato-plugins skill reference page on writing blocks.

## Open questions

- Should blocks be able to declare multiple named inputs, or keep one input string/JSON?
- ~~Versioning~~: resolved. Blocks store `pluginVersion`, and a mismatch is a validation warning.
- Marketplace: a "workflow blocks" plugin category?
