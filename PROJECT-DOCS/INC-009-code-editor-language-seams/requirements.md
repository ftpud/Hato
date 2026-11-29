# INC-009 — Code editor and language seams

| | |
| --- | --- |
| Status | Delivered |
| Period | 2026-11-11 → 2026-11-12 |
| Commits | `5ad53f8` schemes, assists, language seams · `56879a9` modifier-click definition · `dd6715e` highlight queries, semantic names, brackets, fonts, completion UI · `f51af8a` slow hover, build-file contract · `7ad9237`, `06df4bf` search, hover, parameter hints · `3a27b00`, `6c40383` shared file presentation, file colors · `cf571df`, `de87e55` selection colors · `ab7e42b` occurrence highlights · `8b60476` context menu items, line annotations |
| Related docs | `.agents/skills/hato-editor/SKILL.md` |

## Goal

Make the built-in editor a real code editor whose language intelligence and look are
supplied by modules (language servers, schemes) through small native seams.

## Scope

- Theme `syntax` schemes per appearance, with token backgrounds (overlay-aware incremental
  tree-sitter highlighter).
- `codeViewer` seams: soft wrap, line markers (Git change bars), definition, hover, completion,
  signature help, auto-import edits, highlight query override, semantic name captures,
  bracket-depth colors, font settings, completion menu presentation, context menu items,
  line annotations, occurrence highlighting.
- SDK: `syntax-schemes`, `languages`, `lsp` (semantic token decoding), build-file contract.
- Shared file presentation (icons, colors) for explorer rows and editor tabs.

## Functional requirements

- **FR-1** Modules supply color schemes per light/dark appearance, including bracket palettes.
- **FR-2** Modules provide definition (modifier-click), hover, completion and parameter hints
  from language servers.
- **FR-3** A module can replace a bundled grammar's highlights query (validated, restorable).
- **FR-4** Tokens can be restyled by LSP semantic classes that survive edits.
- **FR-5** Users configure editor font family, weight, size and line height.
- **FR-6** Other occurrences of the selection are highlighted.
- **FR-7** Modules append items to the editor context menu and paint dim end-of-line annotations.
- **FR-8** Users set file color priorities shared by explorer and tabs.

## Non-functional requirements

- **NFR-1** Slow hover requests aren't cancelled by pointer jitter inside the same word.
- **NFR-2** Language policy stays in plugins; Rust only exposes seams.

## Acceptance criteria

- [x] A language plugin delivers highlighting, hover, completion and go-to-definition.
