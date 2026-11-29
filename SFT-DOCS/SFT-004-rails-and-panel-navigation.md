# SFT-004 — Halo rails and panel navigation

| | |
| --- | --- |
| Covers | INC-014 · `sdk/activity-sidebar.ts`, `sdk/halo-rail.ts`, `left-sidebar`, `sidebar` |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** the left "Workspace" and right "Assistant" rails let the user reach every panel and see its state.

## Preconditions
- Default plugin set installed (SFT-001).

## Test sequence
1. **Do:** Look at the left rail, then the right rail.
   **Expect:** Left shows projects/tasks, files, Git, workflows and run controls; right shows new chat, recent chats, agents, MCP servers and usage.
2. **Do:** Click each rail icon and observe the panel it opens.
   **Expect:** The correct panel opens on the correct side; clicking again toggles it closed.
3. **Do:** Enable a panel badge (for example pending module updates) and a large count.
   **Expect:** A badge appears on the rail item and caps at "99+"; child/task counts cap at their documented limits.
4. **Do:** In Settings → Sidebar order & spacers, move a rail item and add a spacer.
   **Expect:** Order and spacer persist after restart; moving an item does not change its action.
5. **Do:** Use the left rail account menu (Modules, Settings, Plugins, Layout).
   **Expect:** Each entry opens the right modal; the module-updates badge is clearly about local module builds, not app releases.
6. **Do:** Switch the color mode to Light and Dark while the rails are open.
   **Expect:** Rail icons, badges and tooltips remain legible in both modes.

## Variants
- Reduce-motion mode enabled: rails render without animation (see SFT-006).

## Known limits
- Custom icon SVG must be 24×24 `currentColor`; malformed icons render as a placeholder.
