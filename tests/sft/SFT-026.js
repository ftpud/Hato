// SFT-026 — Terminal tabs, output, interrupt, restart (headless tier). Keystrokes are written to the
// PTY exactly as the native terminal forwards them (Ctrl+C is \x03).

export default sft(async (ctx, env) => {
  const { workspaceId, root } = await openRootWorkspace(ctx);
  const panel = () => render("terminal-panel");
  const tabKeys = async () => (byKey(await panel(), "tabs")?.children || []).filter((n) => n.type === "row").map((n) => n.key);
  const tabLabel = async (key) => byKey(byKey(byKey(await panel(), "tabs"), key), "select")?.text;
  const activePty = () => until(async () => find(await panel(), (n) => n.type === "terminal" && n.pty)?.pty, 15000);
  const ptyOf = async (key) => (await ctx.modules.call("terminals", "attach", { workspaceId, key })).pty;
  const screen = async (pty) => (await T("test.ptyScreen", { handle: pty })).screen;
  const type = (pty, text) => T("test.ptyWrite", { handle: pty, text });
  const waitScreen = (pty, re, ms = 10000) => until(async () => re.test(await screen(pty)), ms);
  // Long paths wrap on an 80-column screen, so compare inside the shell instead of on screen.
  const inRoot = `[ "$(pwd -P)" = "$(cd '${root}' && pwd -P)" ] && echo IN_ROOT_$((20+1)) || echo NOT_IN_ROOT_$((0))`;
  const block = async () => find(await panel(), (n) => n.action && /^new:/.test(n.action))?.action.slice(4);

  await step("s1", async () => {
    const first = await activePty();
    check("the Terminal panel starts a shell", !!first);
    await type(first, inRoot + "\r");
    check("the shell starts in the project root", await waitScreen(first, /IN_ROOT_21|NOT_IN_ROOT_0/) && /IN_ROOT_21/.test(await screen(first)), (await screen(first)).slice(-400));
    const before = await tabKeys();
    await ev("terminal-panel", `new:${await block()}`);
    const after = await until(async () => { const k = await tabKeys(); return k.length === before.length + 1 ? k : null; }, 10000);
    check("New terminal tab adds a tab", !!after, await tabKeys());
    const second = await until(async () => { const p = await activePty(); return p && p !== first ? p : null; }, 15000);
    check("the new tab has its own shell", !!second && second !== first, { first, second });
    await type(second, "export SFT_TAB=two; echo TAB2_READY\r");
    await waitScreen(second, /TAB2_READY/);
    await type(first, "echo [${SFT_TAB:-unset}]\r");
    check("tabs are independent", await waitScreen(first, /\[unset\]/), (await screen(first)).slice(-300));
  }, { modules: ["terminal-panel"] });

  await step("s3", async () => {
    const pty = await activePty();
    await type(pty, "sleep 30; echo SLEEP_$((2+3))_DONE\r");
    await sleep(800);
    await type(pty, "\x03");
    await sleep(500);
    await type(pty, "echo AFTER_INTERRUPT_$((3*3))\r");
    check("Ctrl+C interrupts the command and the shell stays usable", await waitScreen(pty, /AFTER_INTERRUPT_9/, 5000), (await screen(pty)).slice(-400));
    check("the interrupted command did not finish", !/SLEEP_5_DONE/.test(await screen(pty)));
  }, { modules: ["terminal-panel"] });

  await step("s4", async () => {
    const keys = await tabKeys();
    const [bg, fg] = keys;
    await ev("terminal-panel", `select:${fg}`);
    const bgPty = await ptyOf(bg);
    await type(bgPty, "for i in 1 2 3 4 5; do echo BG_LINE_$i; sleep 0.3; done\r");
    const marked = await until(async () => / •$/.test((await tabLabel(bg)) || ""), 10000);
    check("an unread activity marker appears on the background tab", !!marked, await tabLabel(bg));
    await sleep(1500);
    await ev("terminal-panel", `select:${bg}`);
    check("selecting the tab clears the marker", !/ •$/.test((await tabLabel(bg)) || ""), await tabLabel(bg));
    const text = await screen(bgPty);
    check("no output is lost", [1, 2, 3, 4, 5].every((i) => text.includes(`BG_LINE_${i}`)), text.slice(-400));
  }, { modules: ["terminal-panel"] });

  await step("s5", async () => {
    const pty = await activePty();
    await sh(root, "mkdir -p sub");
    await type(pty, "echo BEFORE_RESTART\r");
    await waitScreen(pty, /BEFORE_RESTART/);
    await ev("terminal-panel", `restart:${await block()}`);
    const fresh = await until(async () => { const p = await activePty(); return p && p !== pty ? p : null; }, 15000);
    check("Restart starts a fresh shell", !!fresh, { before: pty, after: await activePty() });
    if (fresh) {
      await type(fresh, inRoot + "\r");
      check("the fresh shell responds", await waitScreen(fresh, /IN_ROOT_21|NOT_IN_ROOT_0/), (await screen(fresh)).slice(-300));
      check("the new shell's working directory is the project root", /IN_ROOT_21/.test(await screen(fresh)), (await screen(fresh)).slice(-300));
      check("previous output is cleared", !/BEFORE_RESTART/.test(await screen(fresh)), (await screen(fresh)).slice(-300));
    }
  }, { modules: ["terminal-panel"] });

  await step("s6", async () => {
    let keys = await tabKeys();
    if (keys.length < 3) { await ev("terminal-panel", `new:${await block()}`); await until(async () => (await tabKeys()).length === keys.length + 1, 10000); keys = await tabKeys(); }
    const [keep1, close, keep2] = keys;
    const keepPtys = [await ptyOf(keep1), await ptyOf(keep2)];
    await type(keepPtys[0], "export KEEP=one; echo KEEP1_SET\r");
    await waitScreen(keepPtys[0], /KEEP1_SET/);
    await ev("terminal-panel", `close:${close}`);
    check("Close terminal removes only that tab", JSON.stringify(await tabKeys()) === JSON.stringify(keys.filter((k) => k !== close)), await tabKeys());
    const handles = (await T("test.handles")).map((h) => h.id || h.handle || h);
    evidence("handles", handles);
    await ev("workspace-layout", "hide", { value: "terminal" });
    await sleep(500);
    await ev("workspace-layout", "toBottom", { value: "terminal" });
    const back = await until(async () => { const k = await tabKeys(); return k.length === keys.length - 1 ? k : null; }, 10000);
    check("remaining tabs are back after reopening the panel", JSON.stringify(back) === JSON.stringify(keys.filter((k) => k !== close)), back);
    const re1 = await ptyOf(keep1), re2 = await ptyOf(keep2);
    check("remaining tabs reattach to the same shells", re1 === keepPtys[0] && re2 === keepPtys[1], { before: keepPtys, after: [re1, re2] });
    await type(re1, "echo KEEP=$KEEP\r");
    check("the reattached shell kept its state", await waitScreen(re1, /KEEP=one/), (await screen(re1)).slice(-300));
  }, { modules: ["terminal-panel", "workspace-layout"] });

  await step("s7", async () => {
    const pty = await activePty();
    await type(pty, "chcp\r");
    check("the terminal uses the UTF-8 code page (65001)", await waitScreen(pty, /65001/), (await screen(pty)).slice(-300));
    const shells = await sh(root, "where pwsh powershell cmd");
    evidence("shells", shells.stdout);
    check("ConPTY runs a Windows shell", /cmd|powershell|pwsh/i.test(shells.stdout));
  }, { modules: ["terminal-panel"], platform: "windows" });
});
