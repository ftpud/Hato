// SFT-008 — Modules panel and hot swap (headless tier). Runs against a disposable copy of the
// checkout (fixture:repo-copy) because it edits module sources and rebuilds them.

export default sft(async (ctx, env) => {
  await openRootWorkspace(ctx);
  const copy = env.HATO_SFT_REPO_ROOT;
  const gitPanelSrc = `${copy}/Hato-plugins/modules/ui/git-panel/src/index.ts`;
  const modal = async () => byKey(await render("workspace-layout"), "modules-modal");
  const row = async (id) => byKey(await modal(), `m-${id}`);
  const commitText = async () => byKey(await render("git-panel"), "commit")?.text;
  const patchSource = async (from, to) => { const src = await readFile(gitPanelSrc); if (!src.includes(from)) throw new Error(`source has no ${from}`); await writeFile(gitPanelSrc, src.replace(from, to)); };
  const diag = async () => byKey(await modal(), "diag");
  const waitIdle = () => until(async () => { const m = await modal(); return m && !byKey(m, "busy") ? m : null; }, 180000, 250);
  const ORIGINAL = 'button("commit", "Commit selected"', PATCHED = 'button("commit", "Commit selected (SFT)"';

  await step("s1", async () => {
    // Halo shell: Modules lives in the left rail's account menu (the bottom bar item is hidden by default).
    // Open the account menu like a user: expand the rail if needed, then click the account row.
    let rail = null, item = null;
    for (let i = 0; i < 3 && !item; i++) {
      rail = await render("left-sidebar");
      item = deepFind(rail, (n) => n.value === "modules" && typeof n.action === "string" && /Modules/.test(allText(n) + (n.label || "")));
      if (!item) await ev("left-sidebar", byKey(rail, "account")?.action || "expand", { value: byKey(rail, "account")?.value });
    }
    evidence("rail item", item);
    check("the left rail offers Modules", !!item, outline(rail));
    if (item) await ev("left-sidebar", item.action, { value: item.value });
    if (!(await modal())) await ev("workspace-layout", "toggleModules");
    const m = await modal();
    check('the "Modules (hot-swappable TypeScript)" modal opens', m && m.title === "Modules (hot-swappable TypeScript)");
    const rows = m ? findAll(m, (n) => /^m-/.test(n.key || "")) : [];
    check("modules are listed", rows.length > 10, rows.length);
    const gp = await row("git-panel");
    check("rows show a build number", gp && /\d/.test(byKey(gp, "n")?.text || ""), gp && outline(gp));
    check("a Rescan action is offered", m && byKey(m, "upd-scan")?.action === "rescan");
  }, { modules: ["workspace-layout"] });

  await step("s2", async () => {
    const gp = await row("git-panel");
    evidence("git-panel row", gp && outline(gp));
    check("row shows the build number", gp && /\d/.test(byKey(gp, "n")?.text || ""));
    check("row shows the build status", gp && !!byKey(gp, "u")?.text);
    const expandable = gp && find(gp, (n) => /expand|details|logs/i.test(`${n.action || ""} ${n.text || ""} ${n.tooltip || ""}`));
    check("a module can be expanded to show its description, capabilities and logs", !!expandable, "The Modules modal rows have no expand control, description, capabilities or log view (only label, version select, kind, status, version count, Build & activate, Rollback).");
  }, { modules: ["workspace-layout"] });

  await step("s3", async () => {
    await patchSource(ORIGINAL, PATCHED);
    await ev("workspace-layout", "rebuild", { value: "git-panel" });
    await waitIdle();
    const d = await diag();
    evidence("status", d?.text);
    check("Build & activate reports success", d && d.level === "success", d && d.text);
    check("the change shows in the UI without a restart", (await until(async () => (await commitText()) === "Commit selected (SFT)", 10000)) === true || (await commitText()) === "Commit selected (SFT)", await commitText());
  }, { modules: ["workspace-layout", "git-panel"] });

  await step("s4", async () => {
    const pty = await until(async () => find(await render("terminal-panel"), (n) => n.type === "terminal" && n.pty)?.pty, 15000);
    check("a terminal is open", !!pty);
    await T("test.ptyWrite", { handle: pty, text: "export SFT_MARK=kept-$((6*7))\r" });
    await ctx.modules.call("workspace", "view.patch", { workspaceId: (await T("test.state", { key: "workspace.selected" })).id, patch: { previewPath: "README.md" } });
    const doc = await until(async () => find(await render("viewer"), (n) => n.type === "codeViewer" && n.document)?.document, 10000);
    check("an editor tab is open", !!doc);
    for (const id of ["terminal-panel", "viewer"]) {
      await ev("workspace-layout", "rebuild", { value: id });
      await waitIdle();
      const d = await diag();
      check(`${id} rebuilds and activates`, d && d.level === "success", d && d.text);
    }
    const pty2 = find(await render("terminal-panel"), (n) => n.type === "terminal")?.pty;
    check("the terminal keeps the same PTY after the swap", pty2 === pty, { before: pty, after: pty2 });
    await T("test.ptyWrite", { handle: pty, text: "echo MARK=$SFT_MARK\r" });
    check("the shell session survived", !!(await until(async () => (await T("test.ptyScreen", { handle: pty })).screen.includes("MARK=kept-42"), 8000)));
    const v = await waitRender("viewer", (t) => byKey(t, "path")?.text === "README.md" && !!find(t, (n) => n.type === "codeViewer" && n.document), 10000);
    const doc2 = v && find(v, (n) => n.type === "codeViewer").document;
    evidence("editor document handle", { before: doc, after: doc2 });
    check("the editor tab and file stay open after the swap", !!v && (byKey(v, "tabs")?.children || []).some((n) => n.key === "README.md"), v && outline(v));
  }, { modules: ["workspace-layout", "terminal-panel", "viewer"] });

  await step("s5", async () => {
    check("git-panel shows the patched build before rollback", (await commitText()) === "Commit selected (SFT)", await commitText());
    await ev("workspace-layout", "rollback", { value: "git-panel" });
    await waitIdle();
    check("Rollback restores the previous behavior", !!(await until(async () => (await commitText()) === "Commit selected", 10000)), await commitText());
  }, { modules: ["workspace-layout", "git-panel"] });

  await step("s6", async () => {
    await patchSource(PATCHED, 'button("commit", "Commit selected (SFT2)"');
    await ev("workspace-layout", "rescan");
    const m = await until(async () => { const m = await modal(); const s = byKey(m, "upd-sum")?.text || ""; return /differ/.test(s) ? m : null; }, 180000, 500);
    check("Rescan reports the module that differs", !!m, byKey(await modal(), "upd-sum")?.text);
    check("the changed module is flagged", m && /differs/.test(byKey(byKey(m, "m-git-panel"), "u")?.text || ""), m && outline(byKey(m, "m-git-panel")));

    // A module with a running call vetoes the swap (canSwap), as in tests/integration/module-force-swap.js.
    const busy = `export default { id: "claude-usage", moduleApiVersion: 1, canSwap: () => ({ ok: false, reason: "SFT call still running" }), render: () => ({ type: "label", key: "mark", text: "busy" }) };`;
    const st = await T("test.stage", { id: "claude-usage", code: busy });
    await T("test.activate", { id: "claude-usage", stageId: st.stageId });
    await ev("workspace-layout", "rebuild", { value: "claude-usage" });
    const offer = await until(async () => byKey(await modal(), "deferred:claude-usage"), 60000, 200);
    const force = offer && byKey(offer, "force");
    check("Force is offered for the busy module", force?.action === "forceSwap", offer && outline(offer));
    check("Force warns that active work is interrupted", /interrupt/i.test(force?.tooltip || "") && /SFT call still running/.test(byKey(offer, "reason")?.text || ""), force && force.tooltip);
    await T("test.approvalLog", { clear: true });
    await ev("workspace-layout", "forceSwap", { value: "claude-usage" });
    check("Force proceeds after approval", !!(await until(async () => find(await render("claude-usage"), (n) => n.key === "mark")?.text !== "busy", 15000)));
    const log = JSON.stringify(await T("test.approvalLog"));
    check("the native approval names the forced swap", /Force activate claude-usage/.test(log), log);
  }, { modules: ["workspace-layout"] });

  await step("s7", async () => {
    // s3 saved an Updated build of git-panel; s5 rolled back to the bundled one.
    let sel = byKey(await row("git-panel"), "module-version:git-panel");
    evidence("version select", sel && { value: sel.value, options: sel.options, disabled: sel.disabled });
    check("the version selector offers Bundled and Updated", sel && sel.options?.some((o) => o.value === "bundled") && sel.options?.some((o) => o.value === "updated") && sel.disabled === false, sel);
    await ev("workspace-layout", "moduleVersion", { key: "module-version:git-panel", value: "updated" });
    await waitIdle();
    check("Updated activates the saved custom build", !!(await until(async () => (await commitText()) === "Commit selected (SFT)", 10000)), await commitText());
    await ev("workspace-layout", "moduleVersion", { key: "module-version:git-panel", value: "bundled" });
    await waitIdle();
    check("Bundled restores the seed build", !!(await until(async () => (await commitText()) === "Commit selected", 10000)), await commitText());
  }, { modules: ["workspace-layout", "git-panel"] });
});
