// INC-019 live check: the example-blocks plugin on a real kernel and a real workspace daemon.
// Installs and approves the plugin (callee-side grant), pushes it and workflow-runner to an
// isolated local daemon, runs workflows with its step, ask and trigger blocks, and hot-reloads
// the plugin while a run is open. Set HATO_DAEMON_DIR to a temporary folder so the test daemon
// never touches the user's own (~/.hato):
//   $env:HATO_DAEMON_DIR="$env:TEMP\hato-wpb-daemon"
//   powershell -File tests\integration\run-windows-local.ps1 -Driver tests\integration\workflow-plugin-blocks.js -Hato target\e2e\debug\hato.exe
export default {
  id: "__driver", moduleApiVersion: 1,
  async activate(ctx) {
    const target = { kind: "local" };
    const daemon = (op, args) => ctx.host.daemon.request(target, op, args || {});
    const runner = (method, args) => daemon("modules.call", { target: "workflow-runner", method, args: { projectId: "wpb", ...(args || {}) }, timeoutMs: 120000 });
    const block = (run, id) => run.blocks.find(b => b.blockId === id);
    try {
      const daemonDir = await T("test.env", { name: "HATO_DAEMON_DIR" });
      check("an isolated daemon folder is set", !!daemonDir && !/[\\/]\.hato$/.test(daemonDir), daemonDir);
      if (!daemonDir || /[\\/]\.hato$/.test(daemonDir)) { await finish(); return; }
      await T("test.approvals", { policy: "allow" });
      const tmp = String(await T("test.env", { name: "HATO_T_TMP" })).replace(/\\/g, "/");
      const repo = String(await T("test.env", { name: "HATO_T_REPO" }) || ".").replace(/\\/g, "/");

      // 1. Install the example plugin as a user plugin and approve it.
      const src = `${repo}/Hato-plugins/modules/services/example-blocks/manifest.json`;
      const bundle = `${repo}/Hato-plugins/build/modules/example-blocks.mjs`;
      const pkg = `${tmp}/example-blocks`;
      const code = await T("test.readFile", { path: bundle });
      await T("test.writeFile", { path: `${pkg}/manifest.json`, text: await T("test.readFile", { path: src }) });
      await T("test.writeFile", { path: `${pkg}/dist/example-blocks.mjs`, text: code });
      await T("test.pluginInstall", { path: pkg });
      await T("test.pluginEnable", { id: "example-blocks" });
      const approvals = await T("test.approvalLog");
      check("enabling asks to let workflows run its blocks", approvals.some(a => a.operation === "plugins.enable" && a.detail.includes("Lets workflows run its blocks")), approvals.map(a => a.detail));
      const info = (await ctx.host.plugins.list()).plugins.find(p => p.id === "example-blocks");
      check("plugin list reports the callee grant", JSON.stringify(info?.callableBy) === JSON.stringify({ "workflow-runner": ["workflowBlock."] }) && info.pendingApprovals.length === 0, info);
      await T("test.pluginEnable", { id: "workflow-runner" }).catch(() => {});

      // 2. Isolated daemon: the runtime and the plugin (with its approvals) are pushed there.
      await ctx.host.daemon.ensure(target);
      const pushedRunner = await daemon("plugins.push", { id: "workflow-runner" });
      check("workflow-runner runs on the daemon", pushedRunner.active, pushedRunner);
      const pushedPlugin = await daemon("plugins.push", { id: "example-blocks" });
      check("example-blocks runs on the daemon", pushedPlugin.active, pushedPlugin);
      const types = await until(async () => { const r = await runner("blockTypes"); return r.blocks.length === 4 && r; }, 15000);
      check("the runtime discovers the four example blocks", types?.blocks?.map(b => b.type).join() === "example-blocks.classify,example-blocks.approval,example-blocks.ticker,example-blocks.notes", types);

      const root = `${tmp}/project`;
      await T("test.writeFile", { path: `${root}/README.md`, text: "workflow plugin blocks\n" });
      const env = { projectId: "wpb", workspaceId: "wpb-ws", workspaceName: "WPB", root, machineId: "local", profiles: [], defaultProfileId: "", claudeSubscription: false, mcpServers: [] };
      const B = (id, type, extra) => ({ id, type, label: id, prompt: "", position: { x: 0, y: 0 }, ...(extra || {}) });
      const start = async (definition, input) => { await runner("save", { definition }); return (await runner("start", { workflowId: definition.id, input: input || "", env })).id; };
      const run = id => runner("run", { id });
      const finished = id => until(async () => { const r = await run(id); return ["succeeded", "failed", "cancelled"].includes(r.status) && r; }, 30000);

      // 3. Step block with routes and a secret.
      const routed = { id: "cls", name: "Classify", blocks: [B("s", "start_input"), B("c", "example-blocks.classify"), B("pos", "text", { prompt: "yay" }), B("neg", "text", { prompt: "nay" })],
        edges: [{ id: "e", from: "s", to: "c" }, { id: "p", from: "c", to: "pos", type: "path", label: "positive" }, { id: "n", from: "c", to: "neg", type: "path", label: "negative" }] };
      await runner("save", { definition: routed });
      await runner("setBlockSecret", { workflowId: "cls", blockId: "c", key: "signingKey", value: "live-secret-value" });
      const r1 = await finished(await start(routed, "this is broken, fail"));
      check("step block runs through the plugin and takes its route", r1?.status === "succeeded" && block(r1, "neg").output === "nay" && block(r1, "pos").status === "idle", r1 && { status: r1.status, error: r1.error, c: block(r1, "c") });
      check("the plugin received the secret, which stays out of run state", JSON.stringify(block(r1, "c").card?.fields).includes('"set"') && !JSON.stringify(r1).includes("live-secret-value"), block(r1, "c")?.card);

      // 4. Ask: live card, card action, yes/no question.
      const approval = { id: "ap", name: "Approve", blocks: [B("a", "example-blocks.approval", { config: { question: "Ship {{input}}?", warmup: 30 } }), B("ok", "text", { prompt: "shipped" })],
        edges: [{ id: "p", from: "a", to: "ok", type: "path", label: "approved" }] };
      const id2 = await start(approval, "v2");
      const counting = await until(async () => { const r = await run(id2); return block(r, "a").card?.actions && r; }, 15000);
      check("the plugin updates its live card", /Asking in/.test(block(counting, "a")?.card?.status || ""), counting && block(counting, "a"));
      await runner("blockAction", { runId: id2, blockId: "a", actionId: "skip" });
      const asking = await until(async () => { const r = await run(id2); return block(r, "a").status === "awaiting_user_input" && r; }, 15000);
      check("the plugin asks a yes/no question", block(asking, "a")?.question === "Ship v2?" && block(asking, "a")?.ask?.kind === "yesno", asking && block(asking, "a"));
      await runner("answer", { runId: id2, blockId: "a", pauseId: block(asking, "a").pauseId, answer: "yes" });
      const r2 = await finished(id2);
      check("the answer routes the run", r2?.status === "succeeded" && block(r2, "ok").output === "shipped", r2 && { status: r2.status, error: r2.error });

      // 5. Trigger with a hot reload of the plugin while the run is open.
      const ticking = { id: "tick", name: "Tick", blocks: [B("t", "example-blocks.ticker", { config: { intervalSeconds: 1, maxTicks: 4, message: "hi" } }), B("log", "text", { prompt: "got {{input}}" })],
        edges: [{ id: "q", from: "t", to: "log", type: "queue" }] };
      const id3 = await start(ticking);
      const first = await until(async () => { const r = await run(id3); return (block(r, "log").runs || 0) >= 1 && r; }, 15000);
      check("the trigger fires followers", !!first && first.status === "waiting", first && { status: first.status, log: block(first, "log") });
      await T("test.writeFile", { path: `${pkg}/dist/example-blocks.mjs`, text: code + "\n// hot reload check\n" });
      await T("test.pluginInstall", { path: pkg });
      const repushed = await daemon("plugins.push", { id: "example-blocks" });
      check("the edited plugin hot-reloads on the daemon", repushed.active, repushed);
      const after = await until(async () => { const r = await run(id3); return block(r, "log").runs >= 4 && r; }, 20000);
      check("the run survives the reload and keeps receiving ticks", after?.status === "waiting" && /"tick":4/.test(block(after, "log").output || ""), after && { status: after.status, log: block(after, "log") });
      await runner("cancel", { id: id3 });
      check("cancel ends the trigger run", (await finished(id3))?.status === "cancelled");

      // 6. A workflow that needs a plugin the machine lacks fails validation.
      let missing = null;
      try { await start({ id: "gone", name: "Gone", blocks: [B("x", "nope-plugin.block")], edges: [] }); } catch (e) { missing = String(e); }
      check("a missing plugin fails validation clearly", /Plugin nope-plugin is not installed on this machine/.test(missing || ""), missing);
    } catch (error) { check("uncaught", false, String(error) + "\n" + error.stack); }
    await finish();
  },
};
