# SFT-039 — Agent tools for agents, terminals, tasks and skills

| | |
| --- | --- |
| Covers | INC-004, INC-016 · `internal-remote-mcp`, `persistent-agents` |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** agents can use the workspace-machine tools with readable results and bounded output.

## Preconditions
- A background agent and a terminal on the same workspace (SFT-026, SFT-038).

## Test sequence
1. **Do:** Ask an agent to list background agents with `agents_list` and read history with `agents_history`.
   **Expect:** Names and coarse state are returned; history is bounded to 20 messages / 16k characters with images and reasoning excluded.
2. **Do:** Ask the agent to create a worker with `agents_create` and prompt it with `agents_prompt` including `steer`.
   **Expect:** The worker inherits provider, workspace, instructions, MCP and skills; the steer is queued after any active turn.
3. **Do:** Ask the agent to cancel and stop those workers.
   **Expect:** `agents_cancel` and `agents_stop` act on the intended workers only.
4. **Do:** Ask the agent to list, read and write a terminal with `terminals_list`, `terminals_read` and `terminals_write`.
   **Expect:** Output matches the visible terminal; `\u0003` interrupts a running command.
5. **Do:** Ask the agent to list, create, start and reconcile tasks.
   **Expect:** Task creation/start requires native approval where needed; `tasks_reconcile` never deletes tasks.
6. **Do:** Ask the agent to list and read skills with `skills_list` and `skills_read`.
   **Expect:** Only allowed skills are visible and content matches the Library.
7. **Do:** Request more than the bounded history size.
   **Expect:** Output is truncated with a clear indication, not silently cut or unbounded.

## Variants
- Cloud-hosted workspace: verify tool results are scoped to the enrolled host.

## Known limits
- These tools run on the workspace machine; a tool that requires the desktop (such as local MCP) may be unavailable there.
