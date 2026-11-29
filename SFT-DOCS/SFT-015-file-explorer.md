# SFT-015 — Files panel, filter, transfer and reveal

| | |
| --- | --- |
| Covers | INC-002, INC-003, INC-010 · `files`, `explorer` |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** users can browse, search and transfer files in local and remote projects.

## Preconditions
- Project with a nested folder tree, a test image and a text file outside the project.

## Test sequence
1. **Do:** Open the Files panel and expand folders.
   **Expect:** The tree loads lazily with correct icons/colors; "Select a project or task." appears when none is selected.
2. **Do:** Use the filter in path mode, then in content mode.
   **Expect:** "No matching files." and "No files contain this text." appear for empty results; "Clear filter" restores the tree.
3. **Do:** Toggle ignored and hidden files.
   **Expect:** Matching files appear/disappear according to Git ignore rules and settings.
4. **Do:** Upload a file into the workspace root; then download a file.
   **Expect:** "File uploaded"/"File downloaded" toasts appear and the file contents match; remote transfers work over SFTP.
5. **Do:** Right-click a file and use "Reveal in File Explorer" (or OS equivalent).
   **Expect:** The OS file manager opens at the file on local projects; the action is hidden on remote projects.
6. **Do:** Use "Collapse all folders" and "Refresh files".
   **Expect:** Tree state resets and new files created outside Hato appear after refresh.
7. **Do:** Create a folder that Git ignores and observe the watcher warning.
   **Expect:** A warning explains that not every folder is watched and points to Settings → File watching.

## Variants
- Windows: verify case-insensitive ignore rules and CRLF handling; SSH: verify truncated remote output is bounded.

## Known limits
- Very large trees are virtualized; scrolling may briefly show placeholder rows.
