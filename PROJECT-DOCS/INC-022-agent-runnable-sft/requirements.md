# INC-022 — Agent-runnable SFT acceptance suite

| | |
| --- | --- |
| Status | In progress — phase 1 (headless tier) piloted on SFT-008, SFT-016, SFT-020 |
| Period | 2026-11-30 → |
| Commits | `76479be` runner, skill, pilot drivers (SFT-008, SFT-016, SFT-020) |
| Tracking | Epic and backlog items not filed yet; reserve label `INC-022`. |
| Related docs | `SFT-DOCS/README.md` (Automated runs), `.agents/skills/hato-sft/SKILL.md`, `docs/TESTING.md`, `kernel/src/headless.rs` |

## Goal

SFT-DOCS has 65 manual acceptance tests (about 500 Do/Expect steps) that a person runs and records
by hand before a release. This increment lets AI agents and CI run them, record evidence, and leave
only the steps that really need a person. Most steps can already be checked through the headless
kernel's UI trees and actions. The remaining steps need native GUI automation or a real person.

## Scope

In scope:
- A tier annotation for every SFT step (`headless` / `live` / `manual`) and a per-file `needs`
  line, both kept in the SFT Markdown, which stays the specification.
- `tests/sft/` drivers that reuse the headless `--headless-script` kernel and its `test.*` ops.
- `tools/sft/sft.mjs`: list, lint, run (fixtures, isolated data dir, per-step JSON results,
  evidence, summary of pending live/manual steps) and probe (UI outlines for writing drivers).
- An agent skill (`hato-sft`) with the workflow and the rules for evidence and honesty.
- Phase 2: a GUI automation tier for `live` steps (see FR-7 to FR-9).
- Phase 3: a release sign-off report that combines automated results with manual results.

Out of scope:
- Replacing the integration suites in `tests/integration/` (SFT drivers sit on top of the same
  harness).
- Automating steps that need real third-party accounts, hardware or release signing keys. They stay
  `manual`.

## Functional requirements

Markers: **[T]** tooling/test code (no app rebuild), **[N]** native Rust (app rebuild and restart).

- **FR-1 [T]** Each SFT step can carry `<!-- sft sN: tier[ — reason] -->`. Each SFT file can carry
  `<!-- sft needs: … -->`. Neither shows when the Markdown is rendered.
- **FR-2 [T]** `npm run sft:lint` reports unannotated steps in annotated files, headless steps
  without a driver step, driver steps without a numbered step, and live/manual steps without a reason.
- **FR-3 [T]** `npm run sft -- <ids|ranges> [--step …]` runs the selected headless steps in a fresh
  data directory with the declared fixtures, and writes `sft-results/<label>/SFT-NNN.json`
  (per-step status, checks, evidence), a log and `summary.md`.
- **FR-4 [T]** Needs the machine doesn't have are reported as Skipped with the reason. They're
  counted as available only when listed in `HATO_SFT_HAVE`.
- **FR-5 [T]** A failing step records its failing checks and an outline of the step's modules'
  UI trees as evidence.
- **FR-6 [T]** `npm run sft:probe` prints module UI outlines after an optional setup script, so
  agents can write drivers without reading module sources.
- **FR-7 [N]** (phase 2) `hato --automation <socket>` exposes `ui.tree`, `ui.click`, `ui.type`,
  `ui.key`, `ui.screenshot` and `approvals.respond` for the running GUI app.
- **FR-8 [T]** (phase 2) An MCP server wraps the automation socket so agents can run `live` steps,
  and the runner records their results in the same JSON format.
- **FR-9 [T]** (phase 3) A sign-off command combines automated and manual results per build and
  gate (Stable / Experimental / Conditional).

## Non-functional requirements

- **NFR-1** The `test.*` and automation operations exist only when the app is launched with the
  explicit flag (`--headless-script` / `--automation`) and an isolated `--data-dir`. Modules in a
  normal GUI run never get them. Trusted approval decisions stay in the kernel. Automation answers
  approvals only through the same flag-gated policy as headless tests.
- **NFR-2** Runs never touch the user's workspace or data directory. Drivers that edit module
  sources work on a disposable checkout copy (`fixture:repo-copy`).
- **NFR-3** A step only counts as passed from runner evidence. Agents report product gaps, and
  don't weaken assertions to make a step pass.
- **NFR-4** The SFT Markdown stays the single specification. Drivers link to it by step number.

## Acceptance criteria

- [x] SFT-016, SFT-020 and SFT-008 are fully annotated, pass `npm run sft:lint`, and run headless
  (2026-11-30: SFT-020 7/7 pass; SFT-016 7/8, s8 fails on a product gap; SFT-008 6/7, s2 fails on
  a spec/product gap).
- [ ] Every Stable SFT is annotated. Lint passes with `--strict`.
- [ ] Headless SFTs run in CI on macOS and Linux.
- [ ] Phase 2: at least one `live` step (for example layout drag in SFT-003) passes through the
  automation tier.
- [ ] Phase 3: a release sign-off report is produced for one build.

## Findings from the pilot

- SFT-016 s8: with "Edit files" off the editor is read-only, but nothing explains how to turn
  editing back on.
- SFT-008 s2: the Modules modal has no expand, description, capabilities or log view for a module.
  Either the product or the SFT text needs to change.
- SFT-008: the text still said "top bar" (the Halo rails replaced it) and quoted the build-error
  message as the success message. Both were corrected.
- SFT-016 s6: "Roll back" in a hunk restores lines immediately. The SFT says "with confirmation";
  this needs to be clarified.
- Existing `tests/integration/settings.js` has two stale checks after the rail change ("Settings
  button is on the top bar", "viewer exports a setting").
