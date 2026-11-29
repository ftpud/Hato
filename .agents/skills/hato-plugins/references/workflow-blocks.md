# Writing workflow blocks

A plugin adds workflow block types without changing Hato (INC-019). The working example is
`Hato-plugins/modules/services/example-blocks`. Its tests are the last test in
`tests/ts/workflow-plugin-blocks.test.mjs`.

## Manifest

```json
"calls": ["workflow-runner"],
"callableBy": { "workflow-runner": ["workflowBlock."] },
"runsOn": "either",
"contributes": { "workflowBlocks": [{
  "type": "<pluginId>.<name>", "label": "…", "summary": "…", "group": "Palette group",
  "color": "#rrggbb", "iconSvg": "<svg …>", "role": "step | trigger | capability", "tool": true,
  "settings": [{ "key": "project", "label": "Project", "type": "text", "template": true, "required": true },
               { "key": "token", "label": "API token", "type": "secret" }],
  "routes": ["created", "failed"], "cloud": "none | status | interact", "timeoutSeconds": 300
}] }
```

- `callableBy` opts the plugin in to `workflow-runner` calling its `workflowBlock.*` methods. The
  kernel enforces this on every call, and the user approves it as "Lets workflows run its blocks".
- `calls: ["workflow-runner"]` is needed only to use the runner API below (it also needs approval).
- Setting types: `text`, `textarea`, `number`, `boolean`, `select` (with `options`), `secret` and
  `template`. Text with `template: true` and `template` fields are rendered (`{{input}}`,
  `{{blocks.ID.output}}`) before the call. Secret values reach only the plugin, at call time.
- Contributions are validated by `collectWorkflowBlocks` (`sdk/workflows.ts`). Malformed entries
  are skipped silently: a namespace other than your plugin id, an unknown setting type, a select
  without options or an invalid route name.
- The plugin must be installed and enabled on the machine that runs the workflow. Local workspaces
  mirror enabled workflow-block plugins to the local daemon; SSH workspaces include them in the
  policy-controlled workspace auto-push set.

## Methods the plugin implements

All are called by `workflow-runner`. Check `meta.caller === "workflow-runner"`.
`run = { id, workflowId, root }`, `block = { id, label }`.

| Method | Args | Returns |
| --- | --- | --- |
| `workflowBlock.run` | `type, config, input, run, block` | `{ output: string, route?: string }` |
| `workflowBlock.cancel` | `type, run, block` | — (stop work; abandoned after 5 s) |
| `workflowBlock.action` | `type, run, block, actionId, value?` | — (a card button was used) |
| `workflowBlock.arm` / `disarm` | `type, config, run, block` / `type, run, block` | — (trigger role; optional) |
| `workflowBlock.capability` | `type, config, run, block` | `{ mcp?: AgentMcp, instructions?: string }` |

## Runner API (call `workflow-runner`)

Calls are accepted only for blocks whose type starts with your plugin id, in live runs.

- `blockUpdate({ run, block, card })`: replace the live card (`WorkflowBlockCard`: status, title,
  fields ≤ 8, log ≤ 20 lines, progress 0..1, actions `{id, label, kind: button|text|confirm, danger?}`).
- `blockLog({ run, block, text, kind? })`: append to the block log and the card's log tail.
- `blockAsk({ run, block, question, kind: "text" | "yesno" | "choice", options? })` → `{ answer }`.
  This works only while the block runs. Yes/no answers are `yes` or `no`.
- `fire({ type, input, workflowId?, run?, block? })` → `{ delivered }`: deliver an event to
  armed trigger blocks of your type.

## Hot reload

Plugin calls in flight fail with a clear message when the plugin reloads or is disabled. The run
is kept. Keep long-lived trigger state in `snapshot()` and restart it in
`activate(ctx, previousState)`, as the example's ticker does.

## Checks

`node --test tests/ts/workflow-plugin-blocks.test.mjs` covers the contract, runner and designer.
Build the plugin with `npm run build -- <id>` in `Hato-plugins/`. Install it through
Settings → Plugins, then approve its permissions.
