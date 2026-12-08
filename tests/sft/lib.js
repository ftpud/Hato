// SFT driver helpers. tools/sft/sft.mjs concatenates tests/integration/lib.js, this file and one
// tests/sft/SFT-NNN.js driver into a headless `__driver` module.
//
// A driver is a sequence of `await step("sN", async () => { ... check(...) ... })` calls whose
// ids match the numbered steps of SFT-DOCS/SFT-NNN-*.md. Steps the runner did not select (live or
// manual tier, or filtered with --step) are reported as not run and their body is skipped, so a
// step must not rely on side effects of an earlier step's *assertions*, only on its actions.
// Put shared preparation in `setup()` (runs once, before the first step).

let sftCurrent = null;
const sftSteps = [];
let sftSelected = null; // step ids chosen by the runner (HATO_SFT_STEPS); null = all
let sftPhase = 1, sftRestart = false, sftPlatform = null;
/** Which app launch this is (1, 2, …). The runner relaunches on the same data dir after restartApp(). */
const phase = () => sftPhase;
/** Ask the runner to restart the app (same data dir and fixtures) and run the driver again as phase + 1. */
function restartApp() { sftRestart = true; }

// Record a check against the current step (wraps tests/integration/lib.js `check`).
const sftCheck = check;
check = function (name, cond, info) {
  sftCheck(name, cond, info);
  if (sftCurrent) sftCurrent.checks.push({ name, ok: !!cond, ...(cond ? {} : { info: info === undefined ? null : sftClip(info) }) });
};

function sftClip(value, max = 4000) {
  let text; try { text = typeof value === "string" ? value : JSON.stringify(value); } catch { text = String(value); }
  return text && text.length > max ? text.slice(0, max) + "…" : value;
}

/** Attach evidence (a value, render outline or file content) to the current step. */
function evidence(name, value) {
  if (sftCurrent) sftCurrent.evidence.push({ name, value: sftClip(value, 20000) });
}

/** Run one SFT step. `opts.modules` are rendered into evidence when the step fails;
 * `opts.platform` ("macos" | "windows" | "linux" or a list) skips the step elsewhere. */
async function step(id, fn, opts = {}) {
  if (sftSelected && !sftSelected.includes(id)) { sftSteps.push({ id, status: "not-selected", checks: [], evidence: [] }); return; }
  const platforms = opts.platform ? [].concat(opts.platform) : null;
  if (platforms && sftPlatform && !platforms.includes(sftPlatform)) { sftSteps.push({ id, status: "skip", reason: `${platforms.join("/")} only; this run is ${sftPlatform}`, checks: [], evidence: [] }); return; }
  const s = { id, status: "pass", checks: [], evidence: [], ms: 0 };
  sftSteps.push(s); sftCurrent = s;
  const t0 = Date.now();
  try { await fn(); } catch (e) { s.checks.push({ name: "step threw", ok: false, info: String(e) + (e && e.stack ? "\n" + e.stack : "") }); }
  s.ms = Date.now() - t0;
  if (!s.checks.length) s.checks.push({ name: "step made no assertions", ok: false });
  if (s.checks.some((c) => !c.ok)) {
    s.status = "fail";
    for (const m of opts.modules || []) { try { evidence(`render:${m}`, outline(await T("test.render", { module: m }))); } catch (e) { evidence(`render:${m}`, String(e)); } }
  }
  sftCurrent = null;
}

/** Mark a step as skipped from inside the driver (for example a missing optional fixture). */
function skipStep(id, reason) { sftSteps.push({ id, status: "skip", reason, checks: [], evidence: [] }); }

/** Driver entry point: `export default sft(async (ctx, env) => { ... })`. */
function sft(body) {
  return {
    id: "__driver", moduleApiVersion: 1,
    async activate(ctx) {
      const env = {};
      for (const name of ["HATO_T_REPO_A", "HATO_T_REPO_B", "HATO_T_PLAIN", "HATO_T_REMOTE", "HATO_SFT_REPO_ROOT"]) env[name] = await T("test.env", { name });
      try { sftSelected = JSON.parse((await T("test.env", { name: "HATO_SFT_STEPS" })) || "null"); } catch { sftSelected = null; }
      sftPhase = Number(await T("test.env", { name: "HATO_SFT_PHASE" })) || 1;
      sftPlatform = await T("test.env", { name: "HATO_SFT_PLATFORM" });
      try { await T("test.approvals", { policy: "allow" }); } catch { /* older kernels */ }
      let fatal = null;
      try { await body(ctx, env); } catch (e) { fatal = String(e) + (e && e.stack ? "\n" + e.stack : ""); }
      const ok = !fatal && sftSteps.every((s) => s.status !== "fail");
      await T("test.done", { ok, report: { sft: true, fatal, phase: sftPhase, restart: sftRestart && !fatal, steps: sftSteps } });
    },
  };
}

// ---- UI helpers ----------------------------------------------------------------------------

/** Compact, human/agent-readable outline of a UI tree (type #key text= action=). */
function outline(node, depth = 0, out = []) {
  if (!node || typeof node !== "object") return out.join("\n");
  if (node.type !== "svg" && node.type !== "icon") {
    const bits = [node.type];
    if (node.key) bits.push("#" + node.key);
    for (const k of ["text", "label", "title", "placeholder", "tooltip"]) if (typeof node[k] === "string" && node[k]) bits.push(`${k}=${JSON.stringify(node[k].slice(0, 80))}`);
    for (const k of Object.keys(node)) if ((k === "action" || k.endsWith("Action")) && typeof node[k] === "string") bits.push(`${k}=${node[k]}`);
    for (const k of ["checked", "disabled", "editable", "selected"]) if (typeof node[k] === "boolean") bits.push(`${k}=${node[k]}`);
    if (node.type === "slot" && node.module) bits.push("module=" + node.module);
    if (Array.isArray(node.rows)) bits.push("rows=" + JSON.stringify(node.rows.slice(0, 12).map((r) => r.key)));
    out.push("  ".repeat(depth) + bits.join(" "));
  }
  for (const c of node.children || []) outline(c, depth + 1, out);
  for (const k of ["content", "body", "header", "footer", "menu"]) if (node[k] && typeof node[k] === "object" && !Array.isArray(node[k])) outline(node[k], depth + 1, out);
  return out.join("\n");
}

const render = (module) => T("test.render", { module });
const findAll = (node, pred, out = []) => { if (!node || typeof node !== "object") return out; if (pred(node)) out.push(node); for (const c of node.children || []) findAll(c, pred, out); for (const k of ["content", "body", "header", "footer", "menu"]) if (node[k] && typeof node[k] === "object" && !Array.isArray(node[k])) findAll(node[k], pred, out); return out; };
const byKey = (tree, key) => find(tree, (n) => n.key === key);
const byText = (tree, re) => find(tree, (n) => typeof n.text === "string" && (re instanceof RegExp ? re.test(n.text) : n.text === re));
const allText = (tree) => findAll(tree, (n) => typeof n.text === "string" || typeof n.label === "string").map((n) => n.text ?? n.label).join("\n");
/** Wait until `module`'s render tree satisfies `pred(tree)`; returns the tree or null. */
const waitRender = (module, pred, ms = 10000) => until(async () => { const t = await render(module); return pred(t) ? t : null; }, ms);
const readFile = (path) => T("test.readFile", { path });
const writeFile = (path, text) => T("test.writeFile", { path, text });
const sh = (cwd, script) => T("test.exec", { argv: ["sh", "-c", script], cwd });

/** Wait for the --root project and select its workspace. Returns { project, workspaceId, root }. */
async function openRootWorkspace(ctx) {
  const call = (m, f, a) => ctx.modules.call(m, f, a || {});
  const tree = await until(async () => { const t = await call("projects", "tree"); return t.length >= 1 && t[0].isGit !== null ? t : null; }, 20000);
  if (!tree) throw new Error("the --root project was not registered");
  const project = tree[0], workspaceId = `project:${project.id}:root`;
  await ev("projects-panel", "selectWorkspace", { rowKey: workspaceId });
  const sel = await until(async () => { const s = await T("test.state", { key: "workspace.selected" }); return s && s.id === workspaceId ? s : null; });
  if (!sel) throw new Error("workspace was not selected");
  return { project, workspaceId, root: sel.rootAbsolutePath };
}

/** Change a module setting through the real Settings modal (category = [module, section]). */
async function setSetting(module, section, key, value) {
  const fieldKey = JSON.stringify([module, section, key]);
  await ev("workspace-layout", "openSettings");
  await ev("settings", "selectCategory", { value: JSON.stringify([module, section]) });
  const field = find(await render("settings"), (n) => n.key === fieldKey && n.action === "change");
  if (!field) { await ev("settings", "close"); throw new Error(`Settings has no field ${fieldKey}`); }
  await ev("settings", "change", { key: fieldKey, value });
  const ok = await waitRender("settings", (t) => { const f = find(t, (n) => n.key === fieldKey && n.action === "change"); return f && (typeof value === "boolean" ? f.checked === value : f.value === undefined || String(f.value) === String(value)); });
  const err = allText(await render("settings")).match(/.*(invalid|error|failed).*/i);
  await ev("settings", "close");
  if (!ok) throw new Error(`Setting ${fieldKey} did not change to ${JSON.stringify(value)}${err ? `: ${err[0]}` : ""}`);
}

/** Like find(), but searches every nested object/array (rail sections, menus, account items…). */
function deepFind(node, pred, seen = new Set()) {
  if (!node || typeof node !== "object" || seen.has(node)) return null;
  seen.add(node);
  if (!Array.isArray(node) && pred(node)) return node;
  for (const v of Array.isArray(node) ? node : Object.values(node)) { const r = deepFind(v, pred, seen); if (r) return r; }
  return null;
}
