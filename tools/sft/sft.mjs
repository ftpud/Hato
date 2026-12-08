#!/usr/bin/env node
// SFT runner: makes the SFT-DOCS acceptance suite runnable by agents and CI.
//
//   node tools/sft/sft.mjs list                         coverage of every SFT by tier
//   node tools/sft/sft.mjs lint [ids…]                  check step annotations ↔ drivers
//   node tools/sft/sft.mjs run <ids|ranges…> [--step s1,s3] [--label name] [--keep]
//   node tools/sft/sft.mjs probe [--modules a,b] [--script file.js] [--need fixture:remote]
//
// Each SFT step carries an annotation on its own line inside the step:
//   <!-- sft s3: headless -->                 driven by tests/sft/SFT-NNN.js step("s3")
//   <!-- sft s4: live — native pointer drag --> needs the GUI automation tier (INC-022 phase 2)
//   <!-- sft s5: manual — real OAuth account --> a person must run it
// and the file declares its requirements once, after the header table:
//   <!-- sft needs: fixture:repo, fixture:remote -->
// See .agents/skills/hato-sft/SKILL.md.
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { spawnSync, spawn } from "node:child_process";
import { fileURLToPath } from "node:url";

const repo = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");
const docsDir = path.join(repo, "SFT-DOCS");
const driversDir = path.join(repo, "tests/sft");
const TIERS = ["headless", "live", "manual"];

// ---- parsing --------------------------------------------------------------------------------

export function parseSft(file) {
  const text = fs.readFileSync(file, "utf8");
  const id = path.basename(file).match(/^SFT-(\d{3})/)[1];
  const title = (text.match(/^# (.+)$/m) || [, ""])[1];
  const gate = (text.match(/\|\s*Gate\s*\|[^|]*·\s*([A-Za-z]+)/) || [, "?"])[1];
  const needsLine = text.match(/<!--\s*sft needs:\s*([^>]*?)\s*-->/);
  const needs = needsLine ? needsLine[1].split(",").map((s) => s.trim()).filter(Boolean) : null;
  const seq = text.split(/^## Test sequence\s*$/m)[1]?.split(/^## /m)[0] || "";
  const steps = [];
  const re = /^(\d+)\.\s+\*\*Do:\*\*\s*(.*)$/gm;
  let m; const starts = [];
  while ((m = re.exec(seq))) starts.push({ n: +m[1], at: m.index, doText: m[2] });
  starts.forEach((s, i) => {
    const body = seq.slice(s.at, i + 1 < starts.length ? starts[i + 1].at : seq.length);
    const expect = (body.match(/\*\*Expect:\*\*\s*(.*)/) || [, ""])[1];
    const ann = body.match(/<!--\s*sft\s+(s\d+):\s*(headless|live|manual)\s*(?:[—-]+\s*(.*?))?\s*-->/);
    steps.push({ id: `s${s.n}`, do: s.doText.trim(), expect: expect.trim(), tier: ann ? ann[2] : null, note: ann ? ann[3] || "" : "", annotatedId: ann ? ann[1] : null });
  });
  return { id, file, name: path.basename(file, ".md"), title, gate, needs, steps, driver: path.join(driversDir, `SFT-${id}.js`) };
}

const allSfts = () => fs.readdirSync(docsDir).filter((f) => /^SFT-\d{3}-.*\.md$/.test(f)).sort().map((f) => parseSft(path.join(docsDir, f)));

function select(args, sfts) {
  if (!args.length) return sfts;
  const want = new Set();
  for (const a of args) for (const part of a.split(",")) {
    const r = part.match(/^(\d+)(?:-(\d+))?$/); if (!r) throw new Error(`Bad SFT id or range: ${part}`);
    for (let n = +r[1]; n <= +(r[2] || r[1]); n++) want.add(String(n).padStart(3, "0"));
  }
  return sfts.filter((s) => want.has(s.id));
}

const driverSteps = (sft) => fs.existsSync(sft.driver) ? [...fs.readFileSync(sft.driver, "utf8").matchAll(/\bstep\(\s*["'](s\d+)["']/g)].map((m) => m[1]) : [];

// ---- lint -----------------------------------------------------------------------------------

function lint(sfts, strict) {
  const problems = [];
  for (const s of sfts) {
    const annotated = s.needs !== null || s.steps.some((st) => st.tier);
    if (!annotated) { if (strict) problems.push(`${s.name}: not annotated`); continue; }
    if (s.needs === null) problems.push(`${s.name}: missing "<!-- sft needs: … -->" (use "none" if nothing is needed)`);
    const inDriver = driverSteps(s);
    for (const st of s.steps) {
      if (!st.tier) { problems.push(`${s.name} ${st.id}: no tier annotation`); continue; }
      if (st.annotatedId !== st.id) problems.push(`${s.name} ${st.id}: annotation says ${st.annotatedId}`);
      if (st.tier === "headless" && !inDriver.includes(st.id)) problems.push(`${s.name} ${st.id}: headless but ${path.relative(repo, s.driver)} has no step("${st.id}")`);
      if (st.tier !== "headless" && !st.note) problems.push(`${s.name} ${st.id}: ${st.tier} step needs a reason ("— why")`);
    }
    for (const id of inDriver) if (!s.steps.some((st) => st.id === id)) problems.push(`${s.name}: driver has step("${id}") with no matching numbered step`);
    for (const id of inDriver) if (s.steps.some((st) => st.id === id && st.tier && st.tier !== "headless")) problems.push(`${s.name} ${id}: driver implements a step annotated ${s.steps.find((st) => st.id === id).tier}`);
  }
  return problems;
}

// ---- needs and fixtures ---------------------------------------------------------------------

const PLATFORM = { darwin: "macos", win32: "windows", linux: "linux" }[process.platform] || process.platform;
const declared = new Set((process.env.HATO_SFT_HAVE || "").split(",").map((s) => s.trim()).filter(Boolean));

function missingNeeds(needs) {
  const missing = [];
  for (const n of needs || []) {
    if (n === "none" || n.startsWith("fixture:")) continue;
    if (n.startsWith("platform:")) { if (n.slice(9) !== PLATFORM) missing.push(n); continue; }
    if (n === "source-checkout") { if (!fs.existsSync(path.join(repo, "Hato-plugins/modules"))) missing.push(n); continue; }
    if (!declared.has(n)) missing.push(n);
  }
  return missing;
}

function run(cmd, args, opts = {}) {
  const r = spawnSync(cmd, args, { encoding: "utf8", ...opts });
  if (r.status !== 0) throw new Error(`${cmd} ${args.join(" ")} failed: ${r.stderr || r.stdout}`);
  return r.stdout;
}

/** Prepare fixtures under `work`; returns { env, kernelArgs, repoRoot }. */
function prepare(needs, work) {
  const env = {}; let repoRoot = repo; const kernelArgs = [];
  const has = (n) => (needs || []).includes(n);
  if (has("fixture:repo") || has("fixture:remote")) {
    const out = run("bash", [path.join(repo, "tests/integration/fixtures.sh"), path.join(work, "fx")]);
    for (const m of out.matchAll(/(HATO_T_\w+)=(\S+)/g)) env[m[1]] = m[2];
    kernelArgs.push("--root", env.HATO_T_REPO_A);
  }
  if (has("fixture:remote")) {
    const remote = path.join(work, "fx", "alpha-remote.git");
    run("git", ["init", "-q", "--bare", "-b", "main", remote]);
    run("git", ["-C", env.HATO_T_REPO_A, "remote", "add", "origin", remote]);
    run("git", ["-C", env.HATO_T_REPO_A, "push", "-q", "-u", "origin", "main"]);
    run("git", ["-C", env.HATO_T_REPO_A, "config", "user.email", "sft@example.invalid"]);
    run("git", ["-C", env.HATO_T_REPO_A, "config", "user.name", "SFT"]);
    env.HATO_T_REMOTE = remote;
  }
  if (has("fixture:repo-copy")) {
    // Disposable copy of this checkout so a driver may patch module sources (see mkcopy.sh).
    repoRoot = path.join(work, "repo-copy");
    run("rsync", ["-a", "--exclude", "target", "--exclude", "node_modules", "--exclude", ".git", "--exclude", ".dev-data",
      "--exclude", "Hato-plugins/packages", "--exclude", "sft-results", repo + "/", repoRoot + "/"]);
    fs.symlinkSync(path.join(repo, "node_modules"), path.join(repoRoot, "node_modules"));
    if (fs.existsSync(path.join(repo, "Hato-plugins/node_modules"))) fs.symlinkSync(path.join(repo, "Hato-plugins/node_modules"), path.join(repoRoot, "Hato-plugins/node_modules"));
  }
  env.HATO_SFT_REPO_ROOT = repoRoot;
  return { env, kernelArgs, repoRoot };
}

function kernelBinary() {
  const bin = process.env.HATO_SFT_BIN || path.join(repo, "target/debug", process.platform === "win32" ? "hato.exe" : "hato");
  if (!fs.existsSync(bin)) throw new Error(`No kernel binary at ${bin}. Run \`cargo build\` or set HATO_SFT_BIN.`);
  return bin;
}

function staleModulesWarning() {
  const built = path.join(repo, "Hato-plugins/build/modules");
  const src = path.join(repo, "Hato-plugins/modules");
  if (!fs.existsSync(built) || !fs.existsSync(src)) return null;
  const newest = (dir) => { let t = 0; for (const e of fs.readdirSync(dir, { withFileTypes: true, recursive: true })) if (e.isFile()) t = Math.max(t, fs.statSync(path.join(e.parentPath ?? e.path, e.name)).mtimeMs); return t; };
  return newest(src) > newest(built) ? "module sources are newer than Hato-plugins/build/modules — run `npm run modules:build` first" : null;
}

/** Run a driver file in the headless kernel. Resolves { code, report, stdout, stderr }. */
function runDriver({ driverParts, data, repoRoot, kernelArgs, env, timeoutMs }) {
  const driver = path.join(data, "..", "driver.js");
  fs.writeFileSync(driver, driverParts.map((p) => fs.readFileSync(p, "utf8")).join("\n"));
  return new Promise((resolve) => {
    const child = spawn(kernelBinary(), ["--repo-root", repoRoot, "--data-dir", data, "--headless-script", driver, ...kernelArgs], { env: { ...process.env, ...env } });
    let stdout = "", stderr = "";
    child.stdout.on("data", (d) => (stdout += d)); child.stderr.on("data", (d) => (stderr += d));
    const timer = setTimeout(() => { stderr += `\n[sft] timed out after ${timeoutMs} ms\n`; child.kill("SIGKILL"); }, timeoutMs);
    child.on("close", (code) => {
      clearTimeout(timer);
      const at = stdout.lastIndexOf('{\n  "sft": true');
      let report = null; try { if (at >= 0) report = JSON.parse(stdout.slice(at)); } catch { /* reported below */ }
      resolve({ code, report, stdout, stderr });
    });
  });
}

// ---- run ------------------------------------------------------------------------------------

function gitLabel() {
  try { return run("git", ["-C", repo, "rev-parse", "--short", "HEAD"]).trim() + (run("git", ["-C", repo, "status", "--porcelain"]).trim() ? "-dirty" : ""); } catch { return "unknown"; }
}

async function runSfts(sfts, opts) {
  const label = opts.label || `${new Date().toISOString().slice(0, 19).replace(/[:T]/g, "-")}-${gitLabel()}`;
  const outDir = path.join(repo, "sft-results", label);
  fs.mkdirSync(outDir, { recursive: true });
  const warning = staleModulesWarning(); if (warning) console.error(`[sft] warning: ${warning}`);
  const summary = [];
  for (const sft of sfts) {
    const result = { sft: sft.id, name: sft.name, title: sft.title, gate: sft.gate, platform: `${PLATFORM}-${os.arch()}`, build: gitLabel(), startedAt: new Date().toISOString(), status: "pass", reason: null, steps: [] };
    const steps = sft.steps.map((st) => ({ id: st.id, tier: st.tier, do: st.do, expect: st.expect, status: "not-run", note: st.note || undefined }));
    const wanted = (st) => st.tier === "headless" && (!opts.steps || opts.steps.includes(st.id));
    const missing = missingNeeds(sft.needs);
    const annotated = sft.needs !== null || sft.steps.some((st) => st.tier);
    if (!annotated) { result.status = "not-annotated"; result.reason = "steps have no sft tier annotations yet"; }
    else if (missing.length) { result.status = "skip"; result.reason = `missing: ${missing.join(", ")} (declare available ones in HATO_SFT_HAVE)`; for (const s of steps) s.status = "skip"; }
    else if (!steps.some((s) => wanted(sft.steps.find((x) => x.id === s.id)))) { result.status = "no-headless-steps"; }
    else {
      const work = fs.mkdtempSync(path.join(os.tmpdir(), `hato-sft-${sft.id}-`));
      const data = path.join(work, "data"); fs.mkdirSync(data);
      let run, prep = null, phaseNo = 1, log = "";
      for (;;) {
        try {
          prep = prep || prepare(sft.needs, work);
          run = await runDriver({ driverParts: [path.join(repo, "tests/integration/lib.js"), path.join(driversDir, "lib.js"), sft.driver], data, repoRoot: prep.repoRoot, kernelArgs: prep.kernelArgs,
            env: { ...prep.env, HATO_SFT_PHASE: String(phaseNo), HATO_SFT_PLATFORM: PLATFORM, HATO_SFT_STEPS: JSON.stringify(sft.steps.filter(wanted).map((s) => s.id)) }, timeoutMs: opts.timeoutMs });
        } catch (e) { run = { code: -1, report: null, stdout: "", stderr: String(e.stack || e) }; }
        log += `=== phase ${phaseNo}: exit ${run.code}\n--- stdout\n${run.stdout}\n--- stderr\n${run.stderr}\n`;
        if (!run.report) { result.status = "error"; result.reason = `driver produced no report in phase ${phaseNo} (exit ${run.code}); see SFT-${sft.id}.log`; break; }
        if (run.report.fatal) { result.status = "error"; result.reason = `phase ${phaseNo}: ${run.report.fatal}`; }
        for (const r of run.report.steps) {
          const s = steps.find((x) => x.id === r.id);
          if (!s || r.status === "not-selected") continue;
          Object.assign(s, { status: r.status, ms: r.ms, reason: r.reason, checks: r.checks, evidence: r.evidence?.length ? r.evidence : undefined, ...(phaseNo > 1 ? { phase: phaseNo } : {}) });
        }
        if (!run.report.restart || phaseNo >= 5) break;
        phaseNo++;
      }
      fs.writeFileSync(path.join(outDir, `SFT-${sft.id}.log`), log);
      if (run.report) for (const s of steps) if (wanted(sft.steps.find((x) => x.id === s.id)) && s.status === "not-run") { s.status = "error"; s.reason = "selected but the driver never reached this step"; }
      if (!opts.keep) fs.rmSync(work, { recursive: true, force: true }); else result.workDir = work;
    }
    for (const s of steps) if (s.status === "not-run" && s.tier && s.tier !== "headless") s.status = `pending-${s.tier}`;
    if (result.status === "pass") {
      if (steps.some((s) => s.status === "fail" || s.status === "error")) result.status = "fail";
      else if (steps.some((s) => s.status.startsWith("pending") || s.status === "not-run" || s.status === "skip")) result.status = "partial";
    }
    result.steps = steps; result.finishedAt = new Date().toISOString();
    fs.writeFileSync(path.join(outDir, `SFT-${sft.id}.json`), JSON.stringify(result, null, 2));
    summary.push(result);
    const counts = tally(steps);
    console.log(`${result.status.toUpperCase().padEnd(16)} SFT-${sft.id} ${sft.title.replace(/^SFT-\d+ — /, "")}  ${counts}${result.reason ? `\n                 ${result.reason.split("\n")[0]}` : ""}`);
    for (const s of steps) if (s.status === "fail" || s.status === "error") {
      console.log(`  ✗ ${s.id} ${s.do.slice(0, 90)}`);
      for (const c of s.checks || []) if (!c.ok) console.log(`      - ${c.name}${c.info !== undefined && c.info !== null ? `: ${String(typeof c.info === "string" ? c.info : JSON.stringify(c.info)).slice(0, 300)}` : ""}`);
      if (s.reason) console.log(`      - ${s.reason}`);
    }
  }
  fs.writeFileSync(path.join(outDir, "summary.md"), summaryMd(label, summary));
  console.log(`\nResults: ${path.relative(process.cwd(), outDir)}/  (summary.md, SFT-NNN.json, SFT-NNN.log)`);
  return summary.every((r) => !["fail", "error"].includes(r.status));
}

function tally(steps) {
  const c = {}; for (const s of steps) c[s.status] = (c[s.status] || 0) + 1;
  return Object.entries(c).map(([k, v]) => `${k}:${v}`).join(" ");
}

function summaryMd(label, results) {
  const rows = results.map((r) => `| [SFT-${r.sft}](../../SFT-DOCS/${r.name}.md) | ${r.gate} | **${r.status}** | ${tally(r.steps)} | ${(r.reason || "").split("\n")[0].replace(/\|/g, "\\|")} |`);
  const pending = results.flatMap((r) => r.steps.filter((s) => s.status.startsWith("pending")).map((s) => `- [ ] SFT-${r.sft} ${s.id} (${s.tier}${s.note ? ` — ${s.note}` : ""}): ${s.do} → ${s.expect}`));
  return `# SFT run ${label}\n\nPlatform ${PLATFORM}-${os.arch()} · build ${gitLabel()}\n\n| SFT | Gate | Result | Steps | Note |\n| --- | --- | --- | --- | --- |\n${rows.join("\n")}\n\n## Remaining live/manual steps\n\n${pending.join("\n") || "None."}\n`;
}

// ---- probe ----------------------------------------------------------------------------------

async function probe(opts) {
  const work = fs.mkdtempSync(path.join(os.tmpdir(), "hato-sft-probe-"));
  const data = path.join(work, "data"); fs.mkdirSync(data);
  const needs = ["fixture:repo", ...(opts.needs || [])];
  const prep = prepare(needs, work);
  const script = path.join(work, "probe-driver.js");
  const user = opts.script ? fs.readFileSync(path.resolve(opts.script), "utf8") : "";
  fs.writeFileSync(script, `
export default sft(async (ctx, env) => {
  const ws = await openRootWorkspace(ctx);
  await step("s1", async () => {
    ${user ? `await (async () => { ${user} })();` : ""}
    for (const m of ${JSON.stringify(opts.modules)}) evidence(m, outline(await render(m)));
    check("probe", true);
  });
});`);
  const r = await runDriver({ driverParts: [path.join(repo, "tests/integration/lib.js"), path.join(driversDir, "lib.js"), script], data, repoRoot: prep.repoRoot, kernelArgs: prep.kernelArgs, env: { ...prep.env, HATO_SFT_STEPS: '["s1"]' }, timeoutMs: opts.timeoutMs });
  if (!r.report) { console.error(r.stderr.slice(-4000)); console.error("probe produced no report"); process.exitCode = 1; }
  else {
    if (r.report.fatal) console.error("fatal:", r.report.fatal);
    for (const e of r.report.steps[0]?.evidence || []) console.log(`==== ${e.name}\n${typeof e.value === "string" ? e.value : JSON.stringify(e.value, null, 1)}\n`);
    for (const c of r.report.steps[0]?.checks || []) if (!c.ok) console.error("probe error:", c.info);
  }
  if (!opts.keep) fs.rmSync(work, { recursive: true, force: true }); else console.error(`work dir: ${work}`);
}

// ---- cli ------------------------------------------------------------------------------------

function list(sfts) {
  let totals = { headless: 0, live: 0, manual: 0, none: 0 };
  console.log("SFT  gate          head live man  ?   driver  title");
  for (const s of sfts) {
    const c = { headless: 0, live: 0, manual: 0, none: 0 };
    for (const st of s.steps) c[st.tier || "none"]++;
    for (const k in c) totals[k] += c[k];
    console.log(`${s.id}  ${s.gate.padEnd(12)}  ${String(c.headless).padStart(4)} ${String(c.live).padStart(4)} ${String(c.manual).padStart(3)} ${String(c.none).padStart(3)}   ${fs.existsSync(s.driver) ? "yes" : " - "}     ${s.title.replace(/^SFT-\d+ — /, "")}`);
  }
  console.log(`\nSteps: headless ${totals.headless} · live ${totals.live} · manual ${totals.manual} · unannotated ${totals.none}`);
}

async function main() {
  const [cmd, ...rest] = process.argv.slice(2);
  const opts = { steps: null, label: null, keep: false, strict: false, modules: ["workspace-layout"], script: null, needs: [], timeoutMs: 15 * 60000 };
  const ids = [];
  for (let i = 0; i < rest.length; i++) {
    const a = rest[i];
    if (a === "--step") opts.steps = rest[++i].split(",");
    else if (a === "--label") opts.label = rest[++i];
    else if (a === "--keep") opts.keep = true;
    else if (a === "--strict") opts.strict = true;
    else if (a === "--modules") opts.modules = rest[++i].split(",");
    else if (a === "--script") opts.script = rest[++i];
    else if (a === "--need") opts.needs.push(rest[++i]);
    else if (a === "--timeout") opts.timeoutMs = +rest[++i] * 1000;
    else ids.push(a);
  }
  if (cmd === "list") return list(select(ids, allSfts()));
  if (cmd === "lint") {
    const problems = lint(select(ids, allSfts()), opts.strict);
    for (const p of problems) console.log(p);
    console.log(problems.length ? `\n${problems.length} problem(s)` : "SFT annotations OK");
    process.exitCode = problems.length ? 1 : 0; return;
  }
  if (cmd === "run") {
    if (!ids.length) throw new Error("Name the SFTs to run, for example `run 016 020-023`.");
    const sfts = select(ids, allSfts());
    const problems = lint(sfts, false);
    if (problems.length) { for (const p of problems) console.error(p); throw new Error("Fix the lint problems above first."); }
    process.exitCode = (await runSfts(sfts, opts)) ? 0 : 1; return;
  }
  if (cmd === "probe") return probe(opts);
  console.log(fs.readFileSync(fileURLToPath(import.meta.url), "utf8").split("\n").slice(1, 7).map((l) => l.replace(/^\/\/ ?/, "")).join("\n"));
}

main().catch((e) => { console.error(e.message || e); process.exitCode = 2; });
