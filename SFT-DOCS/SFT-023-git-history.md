# SFT-023 — Commit graph, refs and history diffs

| | |
| --- | --- |
| Covers | INC-003, INC-010 · `git-history` |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** users can explore history, including merges and tags, and inspect patches.

## Preconditions
- Git project with several commits, a merge, a tag and a renamed file.

## Test sequence
1. **Do:** Open "Git history".
   **Expect:** A commit graph with lanes shows commits, decorations (`HEAD -> main, tag: …`) and dates.
2. **Do:** Switch between "All branches" and "Current branch" and filter refs with "Find a ref.".
   **Expect:** The graph updates and "Branches & tags" lists the correct refs.
3. **Do:** Use "Search loaded commits." and "Load older commits".
   **Expect:** Search works within loaded commits and older commits load without duplicating entries.
4. **Do:** Select a merge commit and follow both parents.
   **Expect:** Merge-following shows the combined history without losing lanes.
5. **Do:** Open a patch and toggle between Side by side and Unified layout.
   **Expect:** Both layouts render the same patch correctly; "Wrap long lines" and collapsed previews work as named.
6. **Do:** Follow a renamed file's history.
   **Expect:** The rename is followed across commits (see also SFT-016 selection history).
7. **Do:** Click "Refresh" after an external commit.
   **Expect:** The new commit appears at the head of the graph.

## Variants
- Large repositories: verify "Load older commits" stays responsive and search is bounded.

## Known limits
- Decorations from unrelated refs may be collapsed; expand before asserting absence.
