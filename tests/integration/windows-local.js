// Native Windows project (a C:\ folder, no WSL): files, Git, processes, a ConPTY terminal, a run
// configuration and language servers, on the real hato.exe.
// Run: powershell -File tests\integration\run-windows-local.ps1 -Driver tests\integration\windows-local.js
// Needs Git for Windows and Node.js on PATH. Env (optional):
//   HATO_T_TS_SERVER  typescript-language-server launcher (LSP round-trips; e.g. from "Install missing dependencies")
//   HATO_T_JDTLS      jdtls launcher (Java round-trips)
export default {
  id: "__driver", moduleApiVersion: 1,
  async activate(ctx) {
    try { await run(ctx); } catch (e) { check("uncaught", false, e.message + "\n" + e.stack); }
    await finish();
  },
};

const failure = async (fn) => { try { await fn(); return null; } catch (e) { return e.message || String(e); } };

async function run(ctx) {
  const call = (m, f, a, o) => ctx.modules.call(m, f, a || {}, o);
  await T("test.approvals", { policy: "allow" });
  const env = ctx.host.env.info();
  check("runs as a native Windows process", env.platform === "windows", env.platform);

  // Optional marketplace plugins this suite needs, installed from this checkout's packages.
  const wanted = ["language-service", "language-typescript", "language-java", "run-configurations", "run"];
  const have = (await ctx.host.plugins.list()).plugins;
  const missing = wanted.filter((id) => !have.some((p) => p.id === id));
  if (missing.length) {
    const catalogue = JSON.parse(await T("test.readFile", { path: `${env.repoRoot}/Hato-plugins/catalogue.json` }));
    const paths = missing.flatMap((id) => {
      const pkg = catalogue.packages.find((p) => p.modules.includes(id));
      return pkg ? [`${env.repoRoot}/Hato-plugins/packages/${pkg.id}/${pkg.version}/${id}`] : [];
    });
    if (paths.length) await T("test.pluginInstallMany", { paths });
  }
  for (const id of wanted) await T("test.pluginEnable", { id }).catch(() => {});
  const active = (await ctx.host.plugins.list()).plugins.filter((p) => wanted.includes(p.id) && p.active).map((p) => p.id);
  check("optional plugins enabled", wanted.every((id) => active.includes(id)), active);

  // ---- a project folder with spaces and non-ASCII characters, CRLF and Unicode content
  const tmp = (await T("test.env", { name: "HATO_T_TMP" })) || env.knownDirs?.localData;
  const base = await ctx.host.capabilities.request({ kind: "fs", root: tmp, target: { kind: "local" }, write: true });
  await ctx.host.fs.mkdir(base.grant, "My Проект");
  const root = (await ctx.host.fs.realpath(base.grant, "My Проект"));
  const fsg = await ctx.host.capabilities.request({ kind: "fs", root, target: { kind: "local" }, write: true });
  const write = (p, text) => ctx.host.fs.writeAtomic(fsg.grant, p, text);
  await ctx.host.fs.mkdir(fsg.grant, "src");
  await write("файл с пробелом.txt", "текст\r\nline two\r\n");
  await write("tsconfig.json", JSON.stringify({ compilerOptions: { target: "ES2020", module: "commonjs", strict: true }, include: ["src/*.ts"] }));
  await write("src/target.ts", "export const target = 42;\n");
  const mainTs = 'import { target } from "./target";\nconst doubled: number = target * 2;\nconsole.log(doubled);\n';
  await write("src/main.ts", mainTs);
  await write("run-me.js", "console.log('HATO_RUN_OK ' + process.platform);\n");
  await write("package.json", JSON.stringify({ name: "hato-win-e2e", version: "1.0.0", scripts: { start: "node run-me.js" } }));
  const git = (args) => T("test.exec", { argv: ["git", "-c", "user.name=t", "-c", "user.email=t@t", ...args], cwd: root });
  await git(["init", "-q", "-b", "main"]);
  await git(["add", "-A"]);
  await git(["commit", "-qm", "init"]);

  // ---- project registration and workspace
  await call("projects", "addLocal", { path: root }, { timeoutMs: 60000 });
  const pr = await until(async () => (await call("projects", "tree")).find((p) => p.name === "My Проект" && p.isGit !== null), 60000);
  check("C:\\ folder registered as a local Git project", pr && pr.kind === "local" && pr.isGit === true, pr);
  if (!pr) return;
  const ws = `project:${pr.id}:root`;
  await call("workspace", "select", { workspaceId: ws });
  const sel = await until(async () => { const s = await T("test.state", { key: "workspace.selected" }); return s && s.id === ws ? s : null; });
  check("workspace is a Windows workspace", sel && sel.location === "local" && (sel.os === "windows" || !sel.os), sel);

  // ---- files
  const listed = await call("files", "list", { workspaceId: ws, relativeDir: "." });
  check("files listed with Unicode names", listed.entries.some((e) => e.name === "файл с пробелом.txt") && listed.entries.some((e) => e.name === "src"), listed.entries.map((e) => e.name));
  const opened = await call("files", "open", { workspaceId: ws, relativePath: "файл с пробелом.txt" });
  const doc = await T("test.document", { handle: opened.document });
  check("file opens with its text", doc.head.includes("текст"), doc);
  const raw = await ctx.host.fs.read(fsg.grant, "файл с пробелом.txt");
  check("CRLF line endings are kept on disk", raw.text === "текст\r\nline two\r\n", JSON.stringify(raw.text));
  for (const bad of ["..\\x", "C:\\Windows\\win.ini", "a.txt:stream", "CON"]) {
    const e = await failure(() => ctx.host.fs.read(fsg.grant, bad));
    check(`path refused: ${bad}`, e && /outside|escapes|not allowed|denied/i.test(e), e);
  }

  // ---- Git
  await write("src/target.ts", "export const target = 43;\n");
  const status = await until(async () => { const s = await call("git", "status", { workspaceId: ws }, { timeoutMs: 30000 }); return JSON.stringify(s).includes("target.ts") ? s : null; }, 30000, 500);
  check("Git status sees a modified file", !!status, status);
  await write("src/target.ts", "export const target = 42;\n");

  // ---- processes
  const pg = await ctx.host.capabilities.request({ kind: "process", root, target: { kind: "local" } });
  const exit = await ctx.host.process.run(pg.grant, { target: { kind: "local" }, executable: "cmd.exe", args: ["/d", "/c", "exit 37"], cwd: root }, { timeoutMs: 30000 });
  check("exit codes pass through", exit.code === 37, exit);
  const node = await ctx.host.process.run(pg.grant, { target: { kind: "local" }, executable: "node", args: ["-e", "console.log(JSON.stringify(process.argv.slice(1)))", "a b", 'c"d', "%PATH%", "x\\y", "é"], cwd: root }, { timeoutMs: 30000 }).catch((e) => ({ error: e.message }));
  check("arguments reach a Windows program intact", node.stdout && JSON.parse(node.stdout).join("|") === 'a b|c"d|%PATH%|x\\y|é', node);

  // ---- terminal through ConPTY: output, resize, Ctrl+C
  const tg = await ctx.host.capabilities.request({ kind: "pty", root, target: { kind: "local" } });
  const term = await ctx.host.pty.open(tg.grant, { cwd: root, columns: 90, rows: 24, shellCandidates: [{ program: "powershell.exe", args: ["-NoLogo", "-NoProfile"] }] });
  const screen = async () => (await T("test.ptyScreen", { handle: term.handle })).screen;
  const sees = (re, ms = 30000) => until(async () => re.test(await screen()), ms, 200);
  await T("test.ptyWrite", { handle: term.handle, text: "Write-Output ('HATO_' + 'TERM ' + (Get-Location).Path)\r" });
  check("terminal runs in the project folder", !!await sees(/HATO_TERM .*My Проект/), (await screen()).slice(-400));
  await T("test.ptyWrite", { handle: term.handle, text: "Write-Output ('W=' + $Host.UI.RawUI.WindowSize.Width)\r" });
  check("terminal starts at the requested width", !!await sees(/W=90/), (await screen()).slice(-300));
  await ctx.host.pty.resize(term.handle, 133, 40);
  await sleep(500);
  await T("test.ptyWrite", { handle: term.handle, text: "Write-Output ('W=' + $Host.UI.RawUI.WindowSize.Width + ' H=' + $Host.UI.RawUI.WindowSize.Height)\r" });
  check("ConPTY resize reaches the shell", !!await sees(/W=133 H=40/), (await screen()).slice(-300));
  await T("test.ptyWrite", { handle: term.handle, text: "ping -t 127.0.0.1\r" });
  await sees(/Reply from|Pinging/i, 15000);
  await T("test.ptyWrite", { handle: term.handle, text: "\x03" });
  await sleep(500);
  await T("test.ptyWrite", { handle: term.handle, text: "Write-Output ('AFTER_' + 'CTRL_C')\r" });
  check("Ctrl+C stops the running program and returns to the prompt", !!await sees(/AFTER_CTRL_C/, 20000), (await screen()).slice(-400));
  await ctx.host.pty.close(term.handle);

  // ---- run configuration: detected Node target, started and its output read
  const detected = await call("run-configurations", "detect", { workspaceId: ws }, { timeoutMs: 120000 }).catch((e) => ({ error: e.message }));
  const candidates = detected.candidates || detected.items || (Array.isArray(detected) ? detected : []);
  const candidate = candidates.find((c) => /run-me|start/.test(JSON.stringify(c)));
  check("a runnable Node target is detected", !!candidate, detected);
  if (candidate) {
    const started = await call("run", "start", { workspaceId: ws, candidate, mode: "run" }, { timeoutMs: 175000 }).catch((e) => ({ error: e.message }));
    const id = started.id || started.session?.id;
    const out = id && await until(async () => { const o = await call("run", "output", { workspaceId: ws, id }); return /HATO_RUN_OK win32/.test(JSON.stringify(o)) ? o : null; }, 60000, 500);
    check("run configuration starts and its output arrives", !!out, started);
  }

  // ---- language servers: URIs round-trip between C:/… paths and file:///c%3A/…
  const tsServer = await T("test.env", { name: "HATO_T_TS_SERVER" });
  if (tsServer) {
    await call("persistence", "scoped.set", { scope: `workspace:${ws}`, key: "language-server.typescript-language-server.executable", value: tsServer });
    await call("language-service", "project.set", { workspaceId: ws, serverId: "typescript-language-server", config: { enabled: true, values: {} } }).catch((e) => check("enable the TypeScript server", false, e.message));
    const defs = await until(async () => {
      const d = await call("language-service", "definitions", { workspaceId: ws, path: "src/main.ts", text: mainTs, position: { line: 1, character: 26 } }, { timeoutMs: 120000 });
      return d && d.length ? d : null;
    }, 120000, 1000);
    check("TypeScript definition crosses files on Windows", defs && /target\.ts$/i.test(defs[0].targetUri), defs);
    check("definition URI uses the file:///c%3A/ form the client maps back", defs && /^file:\/\/\/[a-z](%3A|:)\//i.test(defs[0].targetUri), defs && defs[0].targetUri);
    const hover = await call("language-service", "hover", { workspaceId: ws, path: "src/main.ts", text: mainTs, position: { line: 1, character: 26 } }).catch((e) => ({ error: e.message }));
    check("hover answers for a Windows path", hover && !hover.error && JSON.stringify(hover).includes("42"), hover);
    const symbols = await call("language-service", "workspaceSymbols", { workspaceId: ws, serverId: "typescript-language-server", query: "target" }).catch((e) => ({ error: e.message }));
    check("workspace symbols resolve to workspace-relative paths", Array.isArray(symbols) && symbols.some((s) => /src[\\/]target\.ts$/.test(s.path || s.location?.uri || "")), symbols);
    const broken = 'import { target } from "./target";\nconst doubled: string = target * 2;\nconsole.log(doubled);\n';
    await call("language-service", "synchronize", { workspaceId: ws, path: "src/main.ts", text: broken }).catch(() => {});
    const diag = await until(async () => { const s = await call("language-service", "project.get", { workspaceId: ws, serverId: "typescript-language-server" }).catch(() => null); return s?.status?.diagnostics > 0 ? s : null; }, 60000, 1000);
    check("diagnostics published for a Windows file are counted", !!diag, diag?.status);
  } else check("TypeScript LSP round-trips (skipped: set HATO_T_TS_SERVER)", true);
  const jdtls = await T("test.env", { name: "HATO_T_JDTLS" });
  if (jdtls) {
    const javaText = "class Main {\n  static int target = 1;\n  int value = target;\n}\n";
    await write("Main.java", javaText);
    await call("persistence", "scoped.set", { scope: `workspace:${ws}`, key: "language-server.jdtls.executable", value: jdtls });
    await call("language-service", "project.set", { workspaceId: ws, serverId: "jdtls", config: { enabled: true, values: { sourcePaths: ["."], outputPath: "bin" } } });
    const java = await until(async () => {
      const d = await call("language-service", "definitions", { workspaceId: ws, path: "Main.java", text: javaText, position: { line: 2, character: 15 } }, { timeoutMs: 180000 }).catch(() => null);
      return d && d.length ? d : null;
    }, 240000, 2000);
    check("Java definition on Windows (JDTLS)", java && /Main\.java$/i.test(java[0].targetUri), java);
  } else check("Java LSP round-trips (skipped: set HATO_T_JDTLS)", true);
}
