---
name: hato-sft
description: Run, automate and report Hato's SFT-DOCS end-user acceptance tests as an agent. Use when asked to run, verify, sign off, or automate an SFT (SFT-NNN), to write or fix a tests/sft driver, to annotate SFT steps with tiers, or to report acceptance-test results for a build.
---

# Running and automating SFTs

SFT-DOCS holds the release acceptance suite: one Markdown file per user-facing feature, each a list of
numbered **Do / Expect** steps. [SFT-DOCS/README.md](../../../SFT-DOCS/README.md) ("Automated runs") gives the
annotation format and commands. [INC-022](../../../PROJECT-DOCS/INC-022-agent-runnable-sft/requirements.md)
records why it exists and what is still planned.

## Rules

- **The Markdown is the specification.** A driver proves the step's **Expect** line, every clause
  of it. Don't weaken an assertion until it passes. If the product and the text disagree, report it.
  Change the SFT text only when the product changed on purpose (for example the Halo rails replacing
  the bars), and say so.
- **No Pass without evidence.** Only the runner's JSON counts. Never tick the Pass box in an SFT
  header for a step you didn't see pass in `sft-results/`.
- **A failing check is a finding, not a bug in the test.** First check that the driver did what a
  user would do (right module, action and input). If it did, leave the check failing and report the
  product gap with the check's `info`.
- Drive the app the way a user would: `test.render` the module, find the node a user would see
  (by key, text or label), and send **its** action with `ev(module, action, { value, inputs })`.
  Calling a service directly (`ctx.modules.call`) is fine for arranging state (opening a file, making
  a project) but not for the behavior under test.
- Change settings through the Settings modal (`setSetting(module, section, key, value)`), not
  through persistence.
- Each run uses a fresh data directory and fixtures. Never point a run at a real workspace or
  data directory.

## Workflow

1. `npm run sft:list` shows which SFTs are annotated, their tiers and which have drivers.
   `npm run sft:lint` must pass before a run.
2. Build first: `cargo build` (only when native code changed) and `npm run modules:build`. The
   runner warns when module sources are newer than the build.
3. Run with `npm run sft -- 016 020` (ranges and `--step s2,s5` work, and `--keep` keeps the temp work
   dir). Read `sft-results/<label>/SFT-NNN.json` for each failing check's `info` and `evidence`,
   which includes render outlines of the step's modules on failure.
4. Report per SFT: result, which steps passed, failures with the check and what the user would see,
   and the **live/manual steps still pending** from `summary.md`. Say whether the module build that
   ran was the current source.

## Automating a new SFT

1. Read the SFT and assign each step a tier:
   - `headless`: the outcome can be seen in module UI trees, files, Git, PTY screens, approval logs
     or module state. This covers most steps.
   - `live`: needs native pointer gestures (drag, resize), motion and timing, OS windows,
     focus, on-screen pixels or native text editing. It waits for the GUI automation tier.
   - `manual`: real third-party accounts or OAuth, hardware, release signing, subjective judgement.
   Add `<!-- sft needs: … -->` after the header table (`none` if nothing is needed) and one
   `<!-- sft sN: tier[ — reason] -->` line indented under each step. Live and manual steps need a reason.
2. Explore before writing: `npm run sft:probe -- --modules viewer,git-panel [--script setup.js] [--need fixture:remote]`.
   It boots a fixture project, runs the optional script body (inside an async function with `ctx`,
   `ws = {workspaceId, root}` and every helper), and prints the modules' UI outlines and any
   `evidence(...)` values.
3. Write `tests/sft/SFT-NNN.js`:
   ```js
   export default sft(async (ctx, env) => {
     const { workspaceId, root } = await openRootWorkspace(ctx);
     // shared arrangement (fixture files, commits) goes here, before the steps
     await step("s1", async () => {
       await ev("git-panel", "refresh");
       const t = await waitRender("git-panel", (t) => !!byKey(t, "untracked:new.txt"));
       check("new file is listed as untracked", !!t, outline(await render("git-panel")));
     }, { modules: ["git-panel"] });      // rendered into evidence if the step fails
   });
   ```
   Step ids match the Markdown numbers. The runner may run a subset with `--step`, so don't rely on an
   earlier step's assertions; arrange shared state before the steps. Undo changed settings at the
   end of a step.
4. Helpers (in `tests/sft/lib.js` and `tests/integration/lib.js`): `T(op, args)` for the
   headless `test.*` ops (in `kernel/src/headless.rs`), `ev`, `render`, `waitRender`, `until`, `find`,
   `findAll`, `deepFind` (searches nested rail and menu data), `byKey`, `byText`, `allText`,
   `outline`, `check`, `evidence`, `skipStep`, `setSetting`, `sh(cwd, script)`, `readFile`,
   `writeFile`, `openRootWorkspace`. Approvals are auto-allowed and logged; read them with
   `T("test.approvalLog")`, and switch policy with `T("test.approvals", { policy: "deny" })`.
5. Fixtures (`needs`): `fixture:repo` (Git repos alpha/beta plus a plain folder; alpha is the
   `--root` project), `fixture:remote` (a bare `origin` for alpha, already pushed), `fixture:repo-copy`
   (a disposable copy of this checkout, used when a step edits module sources; the path is
   `env.HATO_SFT_REPO_ROOT`), `source-checkout`, `platform:<macos|windows|linux>`. Anything else
   (`sshd`, `acp:claude`, `network`, `cloud`) is skipped unless listed in `HATO_SFT_HAVE`.
6. Known headless limits: simulated edits arrive as the codeViewer's `changeAction`, so the
   native buffer isn't changed. Assert on saved files, module state, or shared document handles.
   Pointer gestures, focus, OS windows and pixels belong to the live tier.
7. `npm run sft:lint` and a run must pass, or fail only on real product gaps that you report.
   Keep the driver and the Markdown annotations in the same commit.
