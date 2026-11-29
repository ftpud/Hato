# SFT-001 — First run and plugin setup

| | |
| --- | --- |
| Covers | INC-004, INC-008 · `settings/setup.ts`, `persistence` |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** a new user can get a working plugin set and understands the one-time permission prompts.

## Preconditions
- Fresh test data directory (`--data-dir`), no existing settings.
- Network access to the plugin catalogue; release build launched normally.

## Test sequence
1. **Do:** Launch Hato with the fresh data directory.
   **Expect:** The "Welcome to Hato" / "Set up plugins" modal appears with catalogue and provider hints, not an empty workspace error.
2. **Do:** Read the preset choice and click "Start using Hato" (or "Skip" to defer).
   **Expect:** The text says everything can be changed later in Settings → Plugins; installation begins and "Keep Hato open while plugins install…" is shown.
3. **Do:** Approve any native permission dialog that appears.
   **Expect:** The dialog is Hato's OS-native prompt with a clear capability description; after approval the install continues.
4. **Do:** Open Settings → Plugins → Installed.
   **Expect:** The default packages are present (AI chat, Git, background agents, remote workspaces); newly installed plugins start disabled until enabled.
5. **Do:** In a second fresh data directory choose the full preset and "Run plugin setup"; use "Retry failed" if anything failed.
   **Expect:** All packages install; failures are listed and retryable without restarting the app.
6. **Do:** Close and reopen Settings.
   **Expect:** Setup state and the installed plugin list persist.

## Variants
- Offline first run: installation fails gracefully, "Retry failed" is available, the app stays usable.

## Known limits
- A plugin build is not an activation; only the install/enable flow turns it on. Native or first-party grant changes still require a rebuild and restart.
