# SFT-060 — First-run presets and retry

| | |
| --- | --- |
| Covers | INC-008 · `settings/setup.ts` |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** a first-time user can choose a sensible plugin set and recover from a failed setup.

## Preconditions
- Fresh test data directory; catalogue reachable.

## Test sequence
1. **Do:** Start with a fresh data directory and read the "Welcome to Hato" modal.
   **Expect:** Provider hints (Anthropic, OpenAI, OpenCode CLI, GitHub Copilot CLI) and "Choose what to start with. Everything can be changed later in Settings → Plugins." are shown.
2. **Do:** Start with the Default preset.
   **Expect:** AI chat, Git, background agents and remote workspaces install; Claude and Codex start selected.
3. **Do:** In a second fresh directory choose the Full preset.
   **Expect:** All packages install, including languages, browser, run/debug and workflow packages.
4. **Do:** Choose no agent and continue.
   **Expect:** "No agent selected: chat stays available…" is shown and the app remains usable.
5. **Do:** Simulate a failed install (offline or bad local folder) and click "Retry failed".
   **Expect:** Failed items are listed and retried; "Back" returns to the preset choice without losing prior selections.
6. **Do:** Click "Skip".
   **Expect:** Setup closes and Settings → Plugins still offers "Run plugin setup".
7. **Do:** Run setup again from Settings.
   **Expect:** Presets are offered again and completing it installs the chosen set.

## Variants
- Re-running setup on an existing dataset should not duplicate plugins or reset user settings.

## Known limits
- Keep Hato open during installation; native approval prompts may appear and must be answered.
