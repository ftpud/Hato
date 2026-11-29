// ACP adapter smoke test on native Windows, for one provider at a time (its adapter installed and
// signed in on this machine). Records what platforms.windows in the provider manifest should say.
// Run: $env:HATO_T_ACP_PROVIDER='claude'   # claude | codex | copilot | opencode
//      powershell -File tests\integration\run-windows-local.ps1 -Driver tests\integration\acp-windows-smoke.js
// The last line, `SMOKE {...}`, gives the adapter version and per-step results: when every step
// passes, set the manifest's platforms.windows to {status: "supported", testedVersion: <version>}.
export default {
  id: "__driver", moduleApiVersion: 1,
  async activate(ctx) {
    try { await run(ctx); } catch (e) { check("uncaught", false, e.message + "\n" + e.stack); }
    await finish();
  },
};

async function run(ctx) {
  const call = (m, f, a, o) => ctx.modules.call(m, f, a || {}, o);
  const provider = (await T("test.env", { name: "HATO_T_ACP_PROVIDER" })) || "claude";
  await T("test.approvals", { policy: "allow" });
  check("runs as a native Windows process", ctx.host.env.info().platform === "windows");

  // A scratch project with a CRLF file the agent edits.
  const tmp = (await T("test.env", { name: "HATO_T_TMP" })) || ctx.host.env.info().knownDirs?.localData;
  const base = await ctx.host.capabilities.request({ kind: "fs", root: tmp, target: { kind: "local" }, write: true });
  await ctx.host.fs.mkdir(base.grant, "acp-smoke");
  const root = await ctx.host.fs.realpath(base.grant, "acp-smoke");
  const fsg = await ctx.host.capabilities.request({ kind: "fs", root, target: { kind: "local" }, write: true });
  await ctx.host.fs.writeAtomic(fsg.grant, "notes.txt", "alpha\r\nbeta\r\ngamma\r\n");
  await T("test.exec", { argv: ["git", "init", "-q", "-b", "main"], cwd: root });
  await call("projects", "addLocal", { path: root }, { timeoutMs: 60000 });
  const pr = await until(async () => (await call("projects", "tree")).find((p) => p.name === "acp-smoke"), 30000);
  const ws = `project:${pr.id}:root`;
  await call("workspace", "select", { workspaceId: ws });

  const adapters = await call("ai-sessions", "adapters", { workspaceId: ws }, { timeoutMs: 300000 });
  const adapter = adapters.find((a) => a.id === provider);
  check("adapter installed on this machine", adapter && adapter.installed && adapter.path, adapter);
  if (!adapter?.installed) return report(provider, adapter, {});

  const steps = {};
  const step = (name, ok, info) => { steps[name] = !!ok; check(`${provider}: ${name}`, ok, info); };
  const view = async () => (await call("ai-sessions", "view", { workspaceId: ws })).active;
  const turn = async (convId, text, ms = 300000) => {
    const before = (await view()).messages.length;
    await call("ai-sessions", "send", { conversationId: convId, text }, { timeoutMs: 600000 });
    await until(async () => (await call("acp", "state", { conversationId: convId }))?.status === "ready", ms, 500);
    await sleep(1500);
    return (await view()).messages.slice(before);
  };
  const said = (msgs) => msgs.filter((m) => m.role === "assistant").map((m) => m.text).join("");

  // spawn + auth (the adapter's own login; this run does not sign in)
  const conv = await call("ai-sessions", "create", { workspaceId: ws, profileId: provider });
  const st = await call("ai-sessions", "connect", { conversationId: conv.id }, { timeoutMs: 300000 });
  step("spawn and authenticate", st.sessionId && st.status === "ready", { status: st.status, error: st.error });
  if (!st.sessionId) return report(provider, adapter, steps);
  step("agent cwd is the Windows workspace", (st.cwd || "").toLowerCase() === root.toLowerCase(), [st.cwd, root]);
  await call("ai-sessions", "setPolicy", { conversationId: conv.id, policy: "autopilot" }).catch(() => {});

  // prompt
  step("prompt and streamed reply", /HATO_PONG/.test(said(await turn(conv.id, "Reply with exactly HATO_PONG and nothing else. Do not use tools."))));
  // tool call: read a file
  step("tool call (read a file)", /beta/.test(said(await turn(conv.id, "Read notes.txt in the current directory and reply with only its second line."))));
  // terminal tool
  const term = await turn(conv.id, "Run the shell command `echo HATO_TERM_%USERNAME%` (or the PowerShell equivalent) and reply with its exact output.");
  step("terminal tool", /HATO_TERM_/.test(said(term) + JSON.stringify(term)), said(term).slice(0, 300));
  // file edit keeping CRLF
  await turn(conv.id, "In notes.txt, replace the word beta with BETA. Change nothing else, keep the line endings.");
  const edited = await ctx.host.fs.read(fsg.grant, "notes.txt");
  step("file edit keeps CRLF", edited.text === "alpha\r\nBETA\r\ngamma\r\n", JSON.stringify(edited.text));
  // cancel
  await call("ai-sessions", "send", { conversationId: conv.id, text: "Count slowly from 1 to 200, one number per line." }, { timeoutMs: 60000 });
  await sleep(4000);
  await call("ai-sessions", "cancel", { conversationId: conv.id });
  step("cancel returns to ready", !!await until(async () => (await call("acp", "state", { conversationId: conv.id }))?.status === "ready", 60000, 500));
  await call("ai-sessions", "disconnect", { conversationId: conv.id }).catch(() => {});
  report(provider, adapter, steps);
}

function report(provider, adapter, steps) {
  const all = Object.values(steps);
  const status = all.length && all.every(Boolean) ? "supported" : "untested";
  console.log("SMOKE " + JSON.stringify({ provider, adapterVersion: adapter?.installed || null, steps,
    manifest: { windows: status === "supported" ? { status, testedVersion: adapter.installed, note: `Smoke-tested on native Windows with ${adapter.installed}.` } : null } }));
}
