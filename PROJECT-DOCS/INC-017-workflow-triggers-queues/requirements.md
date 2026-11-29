# INC-017 — Workflow triggers, queues and Text Input

| | |
| --- | --- |
| Status | Delivered (plugin-defined blocks continue in [INC-019](../INC-019-workflow-plugin-blocks/requirements.md)) |
| Period | 2026-11-27 |
| Commits | `fd70409` |
| Related docs | `docs/WORKFLOWS.md`, `sdk/workflows.ts` |

## Goal

Let workflows wait for outside events and user input, and buffer work between blocks.

## Scope

- HTTP, Socket and File/Pipe trigger blocks.
- FIFO `queue` connection type with per-connection limits.
- Text Input block.
- `waiting_trigger` / `waiting_input` statuses; `WorkflowActiveRun` summary.
- Activity rail integration; workflow runner runtime version 13.

## Functional requirements

- **FR-1** Triggers arm when a run starts; a run fails to start if a trigger can't bind.
- **FR-2** Queue connections deliver items in order and enforce their limit.
- **FR-3** Users type into a Text Input block while the run is open.
- **FR-4** Open runs appear in the Working rail as one row with their agents and pending
  questions/approvals as children; listening runs show idle; closed runs show "Ended" briefly.

## Acceptance criteria

- [x] Trigger, queue and input blocks validated by the workflow SDK tests.
