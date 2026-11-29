# SFT-038 — Create, steer, stop and remove background agents

| | |
| --- | --- |
| Covers | INC-004, INC-016 · `persistent-agents`, `agent-runner`, `agents-panel` |
| Platforms | All (SSH/WSL for remote runtime) |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** users can launch agents that keep working after the desktop disconnects.

## Preconditions
- A provider profile, a project, and a local or remote daemon (SFT-050/SFT-051).

## Test sequence
1. **Do:** Open "Background agents" in the right rail and click "New agent".
   **Expect:** "New background agent" offers name, provider, agent instructions, skills and MCP servers.
2. **Do:** Choose a provider, an instruction file and skills, then "Save changes" and "Connect and choose model".
   **Expect:** The agent is created and shows a connected state with a chosen model.
3. **Do:** Send a prompt in the agent's bound chatbox and then a steering follow-up.
   **Expect:** The follow-up is queued after the current turn and processed without a new agent.
4. **Do:** Close Hato while the agent is running, relaunch, and reopen the panel.
   **Expect:** The agent is still running or has completed; its history is intact.
5. **Do:** Use "Stop agent" mid-turn.
   **Expect:** The turn stops cleanly and the agent can be prompted again.
6. **Do:** Use "Clear session" and verify history.
   **Expect:** Only that agent's session is cleared; other agents are unaffected.
7. **Do:** Multi-select two agents and use "Delete (N)".
   **Expect:** "Remove agents" explains that history is deleted but changed files are kept; confirmation removes both.
8. **Do:** Enable the toggle to show workflow agents.
   **Expect:** Workflow-owned agents appear and can be distinguished from manually created ones.

## Variants
- Remote daemon: agents run on the SSH/WSL machine and keep running after disconnect.

## Known limits
- Windows native daemon does not host background agents; use a WSL or SSH project.
