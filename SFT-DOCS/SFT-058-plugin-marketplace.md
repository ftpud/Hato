# SFT-058 — Marketplace: install, enable, disable, uninstall

| | |
| --- | --- |
| Covers | INC-004, INC-008 · `settings/marketplace.ts` |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** users can manage plugins from the catalogue without editing source or configuration.

## Preconditions
- Network access to the plugin catalogue; a local folder with a test plugin for "Install from folder".

## Test sequence
1. **Do:** Open Settings → Plugins and review Marketplace, Installed and System tabs.
   **Expect:** Tabs are separated; "Search plugins." filters each list and "Refresh" reloads the catalogue.
2. **Do:** Install a plugin from the Marketplace.
   **Expect:** A receipt is stored, files are pinned to one Git commit, and the plugin appears under Installed, initially disabled.
3. **Do:** Expand the plugin to see its modules and click "Enable plugin".
   **Expect:** Its panels/commands appear in the UI; disabling removes them without removing the plugin.
4. **Do:** Use "Disable all" and choose a preset from "Start from a preset: empty, recommended or everything.".
   **Expect:** "Cancel" aborts; choosing a preset enables/disables the expected set.
5. **Do:** Install from folder using the test plugin folder.
   **Expect:** Validation rejects malformed manifests and accepts a valid one with a clear success state.
6. **Do:** Use "Uninstall" on the test plugin.
   **Expect:** It is removed from Installed; panels/commands disappear and no orphan settings remain.
7. **Do:** "Automatic root" on a plugin and verify it applies to new workspaces.
   **Expect:** The root is set as documented and can be changed again.
8. **Do:** Restart the app.
   **Expect:** Enabled/disabled state and receipts persist.

## Variants
- Offline: tabs show cached state and "Refresh" reports failure without clearing the list.

## Known limits
- A build alone does not activate a plugin; install/enable is the activation path.
