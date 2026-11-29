# SFT-028 — Run configurations, detect, import and export

| | |
| --- | --- |
| Covers | INC-012 · `run-configurations`, `run-configurations-panel` |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** users can create, detect and share run configurations for a project.

## Preconditions
- TypeScript/JavaScript sample project; optionally Java project.

## Test sequence
1. **Do:** Open "Run Configurations" and use "Add configuration".
   **Expect:** The modal shows General, Environment, Profiles and Before launch sections.
2. **Do:** Fill in command/arguments/working directory and use "Browse folders.".
   **Expect:** Values are accepted; "Working directory" resolves to a real folder.
3. **Do:** Add an `.env` file and inline KEY/Value rows.
   **Expect:** "Environment" preview shows the merged values; inline values stay local as documented.
4. **Do:** Add a profile and a "Before launch" step of each kind (Build project, Run npm script, Run config, Shell command).
   **Expect:** Each step is created, ordered and editable.
5. **Do:** Use "Detect" / "Scanning." on a JS project.
   **Expect:** Detected targets are listed; choosing one creates a config and shows the "Running detected target…" toast.
6. **Do:** Save a config with "Store in .hato/run.json (shared)" and "Export .hato/run.json".
   **Expect:** A confirmation appears before replacing the shared file; the exported file contains the config.
7. **Do:** Use "Import .hato/run.json" in a second project.
   **Expect:** The config is imported with the same fields; no values are lost.
8. **Do:** Delete, duplicate and drag-reorder configurations.
   **Expect:** Each action updates the list and persists after restart.

## Variants
- Java: run configurations are detected from `pom.xml`/`build.gradle` by the Java provider.

## Known limits
- If the runner service is not installed, configs can be edited but Run/Debug stay disabled with an explanation.
