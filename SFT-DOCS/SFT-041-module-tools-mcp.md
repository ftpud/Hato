# SFT-041 — Module tools MCP and self-configuration

| | |
| --- | --- |
| Covers | INC-001, INC-006 · `internal-mcp`, `internal-local-mcp` |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** users control which internal module commands agents may call and can safely self-configure modules.

## Preconditions
- A dev checkout with module sources; an agent connected to internal MCP.

## Test sequence
1. **Do:** Open Settings → "Module tools MCP" (and any per-owner section).
   **Expect:** Each contributed command has a toggle and a title; the text says new module commands start denied.
2. **Do:** Call a denied command from an agent.
   **Expect:** "MCP command is denied or unavailable: … Enable it in Settings." is returned; nothing is changed.
3. **Do:** Enable `modules.list`, `modules.describe` and `modules.read_source` and call them.
   **Expect:** Results list modules, descriptions and source without requiring a native prompt.
4. **Do:** Enable `modules.apply_patch` and ask the agent to patch a module source.
   **Expect:** Hato's native approval prompt shows the kernel-computed diff before the write.
5. **Do:** Decline the patch, then approve an identical one.
   **Expect:** Decline leaves source untouched; approval applies it and the change is visible in the module.
6. **Do:** Use the self-configuration skill flow: patch, build, activate and verify a module.
   **Expect:** "modules_build", "modules_activate" and "modules_rollback" work and the UI reflects the active build (see SFT-008).
7. **Do:** Read skills and resources through `skills_get` and `hato://skills/*`.
   **Expect:** The six self-configuration guides are available to the agent.
8. **Do:** Disable a command again and call it.
   **Expect:** It is denied immediately; existing native capability checks still apply.

## Variants
- SSH workspace: local-only internal MCP is unavailable there; the remote endpoint should be used instead.

## Known limits
- A module updating `internal-mcp` over its own MCP connection cannot activate mid-call; use the Modules panel.
