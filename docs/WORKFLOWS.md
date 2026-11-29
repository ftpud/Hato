# Visual workflows

Workflows are graphs of blocks joined by connections, ported from HatoPad/VibeEditor. They are
designed in the **Workflows** panel (right activity sidebar) and run on the workspace machine's
daemon (hatod), including local workspaces, so a run continues when the desktop closes or the SSH
link drops. Definitions use the HatoPad JSON shape; HatoPad definitions import through
**Import workflow JSON** where their block types are supported.

## Runtime tree

```text
workflows-panel (UI: list, runs, designer window/inline canvas)
└── workflows (desktop gateway: daemon install/upgrade, provider + MCP resolution, MCP commands)
    └── local or SSH hatod
        ├── workflow-runner   definitions, durable runs, scripts, Run App processes,
        │                     per-session `hato-workflow` MCP endpoint
        ├── agent-runner      one background agent session per AI Agent / Chatbox block
        └── internal-remote-mcp  workspace tools for Terminal Control / Task controls blocks
```

Shared contract and validation: `sdk/workflows.ts`; templates: `sdk/workflow-templates.ts`.
The designer uses the generic native `canvas` node (`kernel/src/ui/canvas.rs`, `CanvasItem` /
`CanvasEdge` in `sdk/types.ts`): modules supply item boxes, content and edges; native code moves
items, drags new connections from an item's port and paints curves.

## Blocks and connections

See `WORKFLOW_REFERENCE` in `sdk/workflows.ts` (also returned by the `workflows__reference` MCP
command). Connections: **follow** (run the target with the output; converging follows join),
**use** (target is a tool of the source AI Agent/Chatbox via `workflow_use_block`) and **path**
(a named route chosen with `workflow_choose_path`; Yes/No Prompts select `yes`/`no`).

Supported block types: start_button, start_input, ai, chatbox, skill, text, markdown, script,
run_app, timer, user_prompt, yes_no_prompt, meeting, terminal_control, task_controls, mcp.
HatoPad's legacy prompt/task/review/verification blocks are reported as unsupported.

The designer reads advertised model and reasoning options from the selected provider. It reuses
existing session metadata where possible; otherwise it briefly connects a disposable session
without sending a prompt and removes that session afterwards. Provider/model changes clear
incompatible selections. Reasoning is applied after model selection at session startup, and
unsupported values fail explicitly. An older agent runtime is upgraded only when no connected
background agents would be interrupted; the designer reports when an upgrade is still needed.

AI and Chatbox sessions appear in **Background agents** and open in the AI chat ("Open chat"
on a block in a run). Provider permission requests pause the block; **Review permission** uses
the trusted approval UI, or enable Autopilot on the block.

## Plugin blocks

Plugins add their own block types with `contributes.workflowBlocks` (INC-019). Each type is
`<pluginId>.<name>` and has a role:

- **step**: runs through the plugin's `workflowBlock.run` and returns output. A returned `route`
  selects a named path, like Yes/No paths. Connections drawn from a block with routes start as
  paths named after its next unused route.
- **trigger**: armed when the run starts (`workflowBlock.arm`) and disarmed when it ends
  (`workflowBlock.disarm`). Each event the plugin sends with the runner's `fire` method passes to
  its connections. The trigger stays armed until the run ends or an agent disarms it.
- **capability**: connected agents get the plugin's MCP server and/or instructions from
  `workflowBlock.capability`. Failures appear in `workflow_connections`.

The designer lists these types in the Add block menu under each contribution's `group`, with its
color and icon. It builds the settings form from the declared fields. **Secret** fields are
masked and stored by the run machine's `workflow-runner`, keyed by workflow and block. They never
enter the definition, exports, Library entries, logs, block output or agent prompts. Plugins can
set a block's live **card**: status, title, up to 8 fields, progress, a 20-line log tail and
action buttons. The card is data only, so a plugin cannot draw approval UI. Plugins can also ask
the user a text, yes/no or choice question, which uses the same pause and answer path as User
Prompts. Cancelling a run calls `workflowBlock.cancel`; a call that ignores it is abandoned after
5 seconds. Step blocks have a timeout (default 1800 s, at most 30 min per call).

A block whose plugin is missing or disabled on the run machine fails validation. The designer
shows why on the block. Enabled workflow-block plugins are mirrored to the local daemon and, when
workspace auto-push is allowed, to SSH daemons. An open designer refreshes its palette after plugin
changes. A different plugin version than the one the block was configured with is a warning. If a
plugin is disabled or reloads during a run, only that block fails; the run continues. A
contribution's `cloud` setting (`none`, `status` or `interact`) controls what Hato Cloud may see or
do. The desktop gateway applies it to `cloud` callers.

The plugin must opt in to being called with `"callableBy": {"workflow-runner": ["workflowBlock."]}`
(approved as "Lets workflows run its blocks"). To use the runner API it lists `workflow-runner` in
`calls`. See `Hato-plugins/modules/services/example-blocks` and the hato-plugins skill page
[workflow blocks](../.agents/skills/hato-plugins/references/workflow-blocks.md).

## Self-configuration

- **Ask the configurator** (designer, no selection) starts a background agent with the
  `hato-workflow` configurator endpoint (`workflows_list/read/write/validate/reference`) and opens
  it in the AI chat. Writes are revision-checked; the panel reloads saved changes.
- Desktop chats get `workflows__*` commands (list, read, write, validate, reference, catalog,
  run, run_status) from the `workflows` service. Like every module command they start denied:
  enable them under Settings → **Workflows MCP**.

Connection sparks represent recorded payload boundaries, not block activity. A workflow tool
request pulses toward its target; its result (or error) pulses back on the same connection.
Follow/path handoffs pulse forward once. Multiple calls on one edge play in order; polling may
delay their display. Waiting blocks do not keep connections animating. Terminal Control calls through `workflow_use_block` (actions list/read/write) are logged and
pulse on their connection. Direct external MCP/task tools are not observed by the workflow
runner and do not generate a synthetic pulse. Older runs have no transfer records.

Activity logs are separate cards below block details, collapsed by default. Expand a log to
scroll its entries within a fixed-height area. Expanded workflow cards keep their own scrolling
body so reports, chat history and logs stay inside the panel. Chatboxes show live session
status and recent agent activity, including after a run finishes. Meetings use a consistent
participant color for each author label and message-side bar. They also show their attributed transcript,
including when they are used only as tools and remain idle. Terminal Control logs begin with
new calls routed through the block; older direct workspace-tool calls cannot be reconstructed.

Block deletion is confirmed inside the designer, including when it is in a separate window.
The titleless designer has a toolbar drag handle and its own Close button.

Meeting participants automatically publish attributed status messages when they start activity,
go idle, wait for permission/input, fail or stop. These notices are durable room messages,
available through `diff` and `wait`; status polling is not required. They wake only waiters in
the affected room and do not consume any participant's unread cursor. A participant waiting
in the room receives the notice; idle agents are not automatically prompted by announcements.

Meeting `shake` requires `peer_block_id` and a specific nonempty `message` (up to 10,000
characters). The supplied message is delivered to that participant; there is no generic fallback.

Saving never starts a run. Unsaved designer drafts and their undo/redo history stay scoped to
the workspace and are retained when switching workspaces or hot reloading the panel. They are
in-memory state; save a draft to retain it across an application restart.

## Limits and maintenance

- Runs do not survive a daemon restart; interrupted runs are marked failed and keep their
  outputs and sessions. Chatboxes stay usable after a run finishes.
- The gateway pushes a newer `workflow-runner` (by `WORKFLOW_RUNNER_VERSION`) only while it has
  no active runs or Run App processes.
- New install bounds (`grants/first-party.json`) and the canvas primitive need a desktop rebuild
  and restart. Daemons receive `workflow-runner` with its approved permissions on first use.
