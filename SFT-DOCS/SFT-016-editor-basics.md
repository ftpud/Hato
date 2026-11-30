# SFT-016 — Editor tabs, autosave, Markdown and diffs

| | |
| --- | --- |
| Covers | INC-009, INC-010, INC-011 · `viewer`, `files` |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

<!-- sft needs: fixture:repo -->

**What this proves:** a user can open, edit, save and review files without losing work.

## Preconditions
- Project with a text file and a Markdown file (SFT-010).

## Test sequence
1. **Do:** Open a file from Files and edit it.
   **Expect:** The first save asks for write access; after granting it the file saves and "Saving."/"Save failed" status is accurate.
   <!-- sft s1: headless -->
2. **Do:** Enable "Autosave" and an autosave delay, then edit again.
   **Expect:** The file saves after the delay without a manual save; disabling autosave restores manual saves.
   <!-- sft s2: headless -->
3. **Do:** Open several tabs and use middle-click, "Close", "Close others", "Close all to the right" and "Close all".
   **Expect:** Exactly the expected tabs close; unsaved changes are not silently discarded.
   <!-- sft s3: headless -->
4. **Do:** Open a Markdown file and toggle Preview/Source.
   **Expect:** Preview renders the Markdown; edits in Source appear in Preview.
   <!-- sft s4: headless -->
5. **Do:** Change a file externally while it is open.
   **Expect:** "Overwrite"/"Reload" is offered and choosing either leaves a consistent file.
   <!-- sft s5: headless -->
6. **Do:** Open a diff for a changed file and use "Previous"/"Next"/"Roll back"/"Close".
   **Expect:** Hunks navigate correctly and rollback restores the previous content with confirmation.
   <!-- sft s6: headless -->
7. **Do:** Right-click a file and use "View file history" / "View selection history".
   **Expect:** History opens with the correct file and line range.
   <!-- sft s7: headless -->
8. **Do:** Verify "Edit files" off: open a file and try to type.
   **Expect:** The editor is read-only and explains how to enable editing.
   <!-- sft s8: headless -->

## Variants
- Virtual documents (for example prompt-history diffs) open as read-only tabs with an explanation.

## Known limits
- Very large files may be truncated; check the documented size limit before testing.
