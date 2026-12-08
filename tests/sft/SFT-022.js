// SFT-022 — Git stashes (headless tier). s8 restarts the app (phase 2) on the same data dir.

export default sft(async (ctx, env) => {
  const { root } = await openRootWorkspace(ctx);
  const git = async (args) => (await sh(root, `git ${args}`)).stdout.trim();
  const commit = (msg) => sh(root, `git add -A && git -c user.email=t@t -c user.name=t commit -qm '${msg}'`);
  const modalOf = (t) => find(t, (n) => n.type === "modal" && n.key === "stashes");
  const modal = async () => modalOf(await render("git-panel"));
  const rows = async () => byKey(await modal(), "stash-list")?.rows || [];
  const status = async () => byKey(await modal(), "stash-status");
  const stashCount = async () => (await git("stash list")).split("\n").filter(Boolean).length;
  const open = async () => { if (!(await modal())) await ev("git-panel", "stash.open"); return waitRender("git-panel", (t) => !!modalOf(t) && !byKey(t, "stash-busy"), 10000); };
  const idle = () => waitRender("git-panel", (t) => !byKey(t, "stash-busy"), 30000);
  const refreshPanel = async () => { await ev("git-panel", "refresh"); await sleep(300); };
  /** Stash all changes through the dialog (message optional, untracked on/off). */
  async function stashAll(message, untracked) {
    await open();
    const sw = byKey(await modal(), "untracked");
    if (sw && sw.checked !== untracked) await ev("git-panel", "stash.untracked");
    const input = find(await modal(), (n) => /^stash-message:/.test(n.key || ""));
    await ev("git-panel", "stash.save", { inputs: { [input.key]: message } });
    await idle();
  }

  if (phase() === 2) {
    await step("s8", async () => {
      const before = JSON.parse(await readFile(`${root}/.git/sft-stashes.json`));
      await refreshPanel();
      await open();
      const after = (await rows()).map((r) => r.label);
      check("stashes are listed after restart", after.length === before.length && after.length > 0, { before, after });
      check("remaining stashes are unchanged", JSON.stringify(after) === JSON.stringify(before), { before, after });
    }, { modules: ["git-panel"] });
    return;
  }

  await sh(root, "echo base > shared.txt");
  await commit("shared base");

  await step("s1", async () => {
    await refreshPanel();
    const button = find(byKey(await render("git-panel"), "tools"), (n) => n.action === "stash.open");
    check("Git changes has a Stashes toolbar button", button?.tooltip === "Stashes", button);
    await ev("git-panel", button.action);
    const m = await open();
    check('the "Stashes" modal opens', !!m && modalOf(m)?.title === "Stashes");
    check('empty list says "No stashes yet"', !!byText(await modal(), "No stashes yet"), outline(await modal()));
    check('"Stash local changes" is offered', !!byText(await modal(), "Stash local changes"));
    // The filter appears once the list is long enough to need it (more than five stashes).
    for (let i = 1; i <= 6; i++) await sh(root, `echo f${i} > filter${i}.txt && git stash push -q -u -m 'filter stash ${i}'`);
    await ev("git-panel", "stash.refresh"); await idle();
    const filter = byKey(await modal(), "stash-filter");
    check('"Filter stashes…" appears for a long list', filter?.placeholder === "Filter stashes…", outline(await modal()));
    await ev("git-panel", "stash.query", { value: "stash 3" });
    const shown = (await rows()).map((r) => r.label);
    check("the filter narrows the list", shown.length === 1 && /stash 3/.test(shown[0]), shown);
    await ev("git-panel", "stash.query", { value: "" });
    await sh(root, "git stash clear");
    await ev("git-panel", "stash.refresh"); await idle();
  }, { modules: ["git-panel"] });

  await step("s2", async () => {
    await sh(root, "echo mine >> shared.txt; echo new > untracked.txt");
    await refreshPanel();
    await stashAll("SFT work in progress", true);
    check("the working tree becomes clean", (await git("status --porcelain")) === "", await git("status --porcelain"));
    const r = (await rows())[0];
    evidence("stash row", r);
    check("the stash appears with its message", r && /SFT work in progress/.test(r.label), r);
    check("the stash shows metadata (branch, untracked)", r && /on main/.test(r.detail || "") && /untracked/.test(r.detail || ""), r && r.detail);
  }, { modules: ["git-panel"] });

  await step("s3", async () => {
    await open();
    const id = (await rows())[0]?.key;
    await sh(root, "echo conflicting > shared.txt");
    await commit("conflicting change");
    await ev("git-panel", "stash.pop", { value: id });
    await idle();
    const st = await status();
    evidence("status", st);
    check("a conflicting pop is reported clearly", st && st.level === "warn" && /conflict/i.test(st.text), st);
    check("the stash is kept after a failed pop", (await rows()).some((r) => r.key === id) && (await stashCount()) === 1, await git("stash list"));
    await sh(root, "git reset -q --hard HEAD~1 && git clean -fdq");
    await ev("git-panel", "stash.pop", { value: id });
    await idle();
    check("a clean pop reports success", /Popped/.test((await status())?.text || ""), await status());
    check("the stash is deleted after a successful pop", (await stashCount()) === 0 && !(await rows()).some((r) => r.key === id), await git("stash list"));
    check("the changes are back", (await readFile(`${root}/shared.txt`)).includes("mine") && !!(await readFile(`${root}/untracked.txt`)), await git("status --porcelain"));
  }, { modules: ["git-panel"] });

  await step("s4", async () => {
    await refreshPanel();
    await stashAll("SFT apply", true);
    const id = (await rows())[0]?.key;
    await ev("git-panel", "stash.apply", { value: id });
    await idle();
    check("Apply brings the changes back", (await readFile(`${root}/shared.txt`)).includes("mine"), await git("status --porcelain"));
    check("Apply keeps the stash", (await rows()).some((r) => r.key === id) && (await stashCount()) === 1);
    await sh(root, "git checkout -q -- . && git clean -fdq");
  }, { modules: ["git-panel"] });

  await step("s5", async () => {
    await open();
    const id = (await rows())[0]?.key;
    await sh(root, "echo diverged > shared.txt");
    await commit("diverged on main");
    await ev("git-panel", "stash.askBranch", { value: id });
    check("New branch asks for a name", !!byKey(await modal(), "stash-branch"), outline(await modal()));
    await ev("git-panel", "stash.branch", { inputs: { "stash-branch": "sft-from-stash" } });
    await idle();
    check("switched to the new branch", (await git("branch --show-current")) === "sft-from-stash", await git("branch --show-current"));
    check("the branch starts at the stash's base", (await git("log -1 --format=%s")) === "shared base", await git("log -1 --format=%s"));
    check("the changes apply cleanly", (await readFile(`${root}/shared.txt`)).includes("mine") && !/^(UU|AA) /m.test(await git("status --porcelain")), await git("status --porcelain"));
    check("the stash is removed after a clean apply", (await stashCount()) === 0, await git("stash list"));
    await sh(root, "git checkout -q -- . && git clean -fdq && git checkout -q main");
  }, { modules: ["git-panel"] });

  await step("s6", async () => {
    await sh(root, "echo drop >> shared.txt");
    await refreshPanel();
    await stashAll("SFT to delete", false);
    const id = (await rows())[0]?.key;
    await ev("git-panel", "stash.askDrop", { value: id });
    const m = await modal();
    check('a "Delete stash" confirmation is shown', !!byKey(m, "confirm-drop") && !!byText(m, "Delete stash"), outline(m));
    check("nothing is deleted before confirming", (await stashCount()) === 1);
    await ev("git-panel", "stash.drop");
    await idle();
    check("after confirming the stash is gone", (await stashCount()) === 0 && !(await rows()).some((r) => r.key === id), await git("stash list"));
  }, { modules: ["git-panel"] });

  await step("s7", async () => {
    await sh(root, "echo menu >> shared.txt");
    await refreshPanel();
    await stashAll("SFT menu", false);
    const row = (await rows())[0];
    const menu = (row?.contextMenu || []).map((i) => i.text).filter(Boolean);
    check("the context menu offers Pop, Apply, New branch and Delete", ["Pop (apply and delete)", "Apply (keep stash)", "New branch from stash…", "Delete…"].every((t) => menu.includes(t)), menu);
    const tree = byKey(await modal(), "stash-list");
    check("double-click is wired to apply (as the list hint says)", tree?.activateAction === "stash.apply" && !!byText(await modal(), /double-click to apply/));
    await ev("git-panel", tree.activateAction, { rowKey: row.key });
    await idle();
    check("double-click applies and keeps the stash", (await readFile(`${root}/shared.txt`)).includes("menu") && (await stashCount()) === 1, await git("status --porcelain"));
    await sh(root, "git checkout -q -- .");
  }, { modules: ["git-panel"] });

  // Leave two stashes behind for the restart check.
  if (!sftSelected || sftSelected.includes("s8")) {
    await sh(root, "echo keep1 >> shared.txt && git stash push -q -m 'kept one' && echo keep2 >> shared.txt && git stash push -q -m 'kept two'");
    await refreshPanel(); await open(); await ev("git-panel", "stash.refresh"); await idle();
    await writeFile(`${root}/.git/sft-stashes.json`, JSON.stringify((await rows()).map((r) => r.label)));
    restartApp();
  }
});
