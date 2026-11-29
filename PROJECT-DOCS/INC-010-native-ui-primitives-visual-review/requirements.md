# INC-010 — Native UI primitives and visual review

| | |
| --- | --- |
| Status | Delivered |
| Period | 2026-11-10 → 2026-11-17 |
| Commits | `d32a973` tree and tab primitives · `7584d0c` panel screenshots, context menus · `6276548` filter input sizing, markdown code style · `12b44a0` Git review panels, layout defaults · `4f4c1fc` idle CPU, virtualized trees · `2511073` tree icon box, tooltips, hover · `8b60476` lazy tree paging · `e91a297` slider, color picker · `4990e30` offscreen snapshots · `a50910e` older host support · `bb38b08` virtualized lazy lists · `c42b2b5` scoped file transfers |
| Related docs | `docs/GIT_PANELS.md`, `docs/DEVELOPMENT.md`, `PLUGIN-DOCS/11-primitives.md` |

## Goal

Grow the set of reusable native controls modules can compose, and give developers and
agents a way to review UI visually without a visible window.

## Scope

- Tree: row actions, badges, context menus, icon box, tooltips, hover events, lazy paging,
  virtualization.
- Tabs and native context menus.
- Slider and color picker nodes; `range` and `color` settings fields.
- Virtualized lazy lists (`itemHeight`, stream updates).
- Panel screenshot helper and `--snapshot` offscreen PNG rendering.
- Git review panels (changes, changesets) and captured layout defaults.
- Scoped file uploads/downloads from the Files panel.

## Functional requirements

- **FR-1** Trees and lists render only visible rows and request more pages at the end.
- **FR-2** Settings can declare range and color fields, validated in `exportSettings`.
- **FR-3** `--snapshot` renders the root layout, a module panel or a node tree to PNG using
  the real renderer; setup scripts can drive test ops first.
- **FR-4** Git changes panel: select files, commit, commit and push, fetch, pull (ff-only), push;
  changesets group files into named tabs.
- **FR-5** Users transfer files to and from a project within its scope.
- **FR-6** New controls are advertised so plugins degrade on older hosts.

## Non-functional requirements

- **NFR-1** Idle CPU stays low; large trees don't rebuild eagerly.

## Acceptance criteria

- [x] UI regression tests cover tree and tab interactions.
- [x] Snapshots render headlessly.
