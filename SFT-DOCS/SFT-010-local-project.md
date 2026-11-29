# SFT-010 — Add and use a local project

| | |
| --- | --- |
| Covers | INC-002, INC-004, INC-015 · `projects`, `projects-panel` |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** a user can register a local folder as a workspace and work in it.

## Preconditions
- A scratch Git repository with a few files.

## Test sequence
1. **Do:** In the Projects panel click "Add project" → "Local folder".
   **Expect:** The "Add project" modal offers Local folder, WSL, SSH host and Cloud host.
2. **Do:** Use "Browse." to pick the scratch folder and confirm.
   **Expect:** The folder is added and becomes the active workspace; a path can also be typed directly.
3. **Do:** Type an invalid or relative path and try to add it.
   **Expect:** Validation explains that an absolute path is required; no broken project is created.
4. **Do:** Use the Projects filter "Filter projects".
   **Expect:** Only matching projects remain; clearing the filter restores the list.
5. **Do:** Click "Refresh projects", then restart the app.
   **Expect:** The project is still present, expanded state and selection are preserved.
6. **Do:** Use "Remove project" on the test project.
   **Expect:** A confirmation dialog appears and the project disappears; its files on disk are untouched.
7. **Do:** On Windows, launch Hato from Explorer in a folder.
   **Expect:** No project is auto-added (documented); use `--root` or the Add project flow instead.

## Variants
- Native Windows folders are experimental: verify files, Git, terminal and editor work, and record any gap separately (see SFT-056).

## Known limits
- The first registered root may be auto-added from `--root`/`initialRoot` on first launch.
