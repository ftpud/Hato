# SFT-059 — Plugin updates and dependency resolution

| | |
| --- | --- |
| Covers | INC-008 · `settings/marketplace.ts`, `plugins.lock.json` |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** users can keep plugins current and Hato resolves what each plugin needs.

## Preconditions
- Installed plugins from SFT-058; a newer catalogue revision available.

## Test sequence
1. **Do:** In Settings → Plugins click "Check for updates".
   **Expect:** "Checking marketplace…" is shown and plugins with newer versions are marked.
2. **Do:** Click "Update" on one plugin.
   **Expect:** Its files and version update; settings and scoped data survive the update.
3. **Do:** Click "Update all".
   **Expect:** All eligible plugins update in one pass and failures are reported per plugin.
4. **Do:** Use "Roll back update" on an updated plugin.
   **Expect:** The previous version is restored and the plugin stays enabled.
5. **Do:** Install a plugin that depends on another plugin/package.
   **Expect:** A dependency plan is shown and missing dependencies are installed or explicitly listed.
6. **Do:** Disable a dependency of an enabled plugin.
   **Expect:** Cascading disable is applied or warned about, with a clear recovery path.
7. **Do:** Inspect the received artifacts after an update.
   **Expect:** Downloaded artifacts are validated (manifest, hashes, dependency ranges, host compatibility) before activation.
8. **Do:** Restart the app.
   **Expect:** Updated versions and the resolved dependency set persist.

## Variants
- Dev checkout: live reload from `Hato-plugins` should update without an app restart; a plain build does not activate.

## Known limits
- Provider packages may be marketplace-only; missing providers disable only their features, not the app.
