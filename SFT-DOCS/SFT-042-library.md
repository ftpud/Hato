# SFT-042 — Library: skills and agent instructions

| | |
| --- | --- |
| Covers | INC-011 · `library`, `library-panel` |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** users can create, edit and share reusable skills and agent instructions.

## Preconditions
- Library plugin installed from the marketplace (SFT-058).

## Test sequence
1. **Do:** Open the Library from the book button in the left activity bar.
   **Expect:** The panel shows Global and Project scopes with Skill (`SKILL.md`) and Agent instructions (`AGENT.md`) kinds.
2. **Do:** Create a skill with a name and "When should this be used?" description.
   **Expect:** A `SKILL.md` entry appears with a Markdown editor and autosave.
3. **Do:** Use "Add file…" to add a nested `references/guide.md` and a `scripts/check.sh`.
   **Expect:** Both files are listed; the shell script is never auto-executed.
4. **Do:** Use right-click actions "Add file", "Details", "Remove" and "Delete file".
   **Expect:** Each acts on the selected entry; root pages cannot be deleted.
5. **Do:** Toggle Preview/Source and edit while another editor has the file open.
   **Expect:** "Changed elsewhere" offers Overwrite/Reload and no edit is silently lost.
6. **Do:** Set "Available on" to specific machines, then back to "All machines".
   **Expect:** Machine allow-list changes are reflected for agents; "Library links must point to files in the same entry" is enforced.
7. **Do:** Ask an agent to use `library__list`, `library__read`, `library__write` and `library__remove`.
   **Expect:** Tools respect scope and machine allow-list; `remove` requires the last read revision.
8. **Do:** Switch project and verify project-scoped vs global entries.
   **Expect:** Project entries are shared with tasks and stay out of other projects.

## Variants
- SSH project: the Library collection is not copied to the remote host; verify behavior matches the documented limitation.

## Known limits
- Files are limited to 128 KiB and entries to 200 files / 1 MiB.
