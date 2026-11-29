# SFT-045 — Create, import, export and delete workflows

| | |
| --- | --- |
| Covers | INC-005, INC-017 · `workflows`, `workflows-panel` |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** users can manage the workflow library and move workflows between projects.

## Preconditions
- Workflows panel installed; at least one project.

## Test sequence
1. **Do:** Open "Workflows" in the left rail.
   **Expect:** A workflow list with "Create new workflow…", "Filter workflows", templates/catalog and a run list.
2. **Do:** Create a new workflow and save it.
   **Expect:** It appears in the list with a default start block and can be opened in the designer.
3. **Do:** Use "Import workflow JSON" with a valid exported workflow.
   **Expect:** The workflow is imported with blocks and connections intact; invalid JSON shows a clear error and imports nothing.
4. **Do:** Use "Copy workflow JSON" and "Export"/"Save to the global Library".
   **Expect:** The JSON matches the workflow; saving to the Library makes it available in other projects.
5. **Do:** Open the "Global workflow Library" modal from another project.
   **Expect:** The saved workflow is listed and can be imported into that project.
6. **Do:** Filter workflows and delete one.
   **Expect:** "Confirm" is required; after deletion the workflow is gone and its runs are still accessible or explicitly removed.
7. **Do:** Use "Ask the configurator" on a workflow.
   **Expect:** A configurator agent opens with the workflow format context.

## Variants
- HatoPad legacy blocks (prompt/task/review/verification) are unsupported; verify a clear validation message.

## Known limits
- Unsaved drafts are in-memory only; reload the app before asserting persistence.
