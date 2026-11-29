// "Install missing dependencies" end to end (no Python): the TypeScript server, and JDTLS with a
// JDK when HATO_T_INSTALL_JAVA=1 (about 250 MB of downloads), then real definitions through the
// installed launchers. Set HATO_LANGUAGE_TOOLS_HOME to a scratch folder; HATO_T_LANGUAGE_SERVICE
// may point at a package folder of the language-service under test (manifest.json + dist/).
// Windows: powershell -File tests\integration\run-windows-local.ps1 -Driver tests\integration\install-languages.js
export default {
  id: "__driver", moduleApiVersion: 1,
  async activate(ctx) {
    try { await run(ctx); } catch (e) { check("uncaught", false, e.message + "\n" + e.stack); }
    await finish();
  },
};

async function run(ctx) {
  const call = (m, f, a, o) => ctx.modules.call(m, f, a || {}, o);
  await T("test.approvals", { policy: "allow" });
  const env = ctx.host.env.info();
  const toolsHome = await T("test.env", { name: "HATO_LANGUAGE_TOOLS_HOME" });
  if (!toolsHome) { check("HATO_LANGUAGE_TOOLS_HOME set to a scratch folder", false); return; }
  const catalogue = JSON.parse(await T("test.readFile", { path: `${env.repoRoot}/Hato-plugins/catalogue.json` }));
  const pkg = (id) => { const p = catalogue.packages.find((x) => x.modules.includes(id)); return `${env.repoRoot}/Hato-plugins/packages/${p.id}/${p.version}/${id}`; };
  const service = (await T("test.env", { name: "HATO_T_LANGUAGE_SERVICE" })) || pkg("language-service");
  await T("test.pluginInstallMany", { paths: [service, pkg("language-typescript"), pkg("language-java")] });
  for (const id of ["language-service", "language-typescript", "language-java"]) await T("test.pluginEnable", { id });

  const tmp = await T("test.env", { name: "HATO_T_TMP" });
  const base = await ctx.host.capabilities.request({ kind: "fs", root: tmp, target: { kind: "local" }, write: true });
  await ctx.host.fs.mkdir(base.grant, "lang project");
  const root = await ctx.host.fs.realpath(base.grant, "lang project");
  const g = await ctx.host.capabilities.request({ kind: "fs", root, target: { kind: "local" }, write: true });
  const write = (p, t) => ctx.host.fs.writeAtomic(g.grant, p, t);
  await write("tsconfig.json", JSON.stringify({ compilerOptions: { target: "ES2020", module: "commonjs" }, include: ["*.ts"] }));
  await write("target.ts", "export const target = 42;\n");
  const mainTs = 'import { target } from "./target";\nconsole.log(target);\n';
  await write("main.ts", mainTs);
  await T("test.exec", { argv: ["git", "init", "-q", "-b", "main"], cwd: root });
  await call("projects", "addLocal", { path: root }, { timeoutMs: 60000 });
  const pr = await until(async () => (await call("projects", "tree")).find((p) => p.name === "lang project"), 30000);
  const ws = `project:${pr.id}:root`;
  await call("workspace", "select", { workspaceId: ws });

  const check1 = await call("language-service", "dependencies.check", { workspaceId: ws, serverId: "typescript-language-server" }, { timeoutMs: 120000 });
  check("check reports components without Python", check1.components.length && !check1.components.some((c) => /python/i.test(c.label)), check1.components);
  const ts = await call("language-service", "dependencies.install", { workspaceId: ws, serverId: "typescript-language-server" }, { timeoutMs: 900000 }).catch((e) => ({ error: e.message }));
  check("TypeScript server installed", ts.ready && /typescript-language-server(\.cmd)?$/.test(ts.executable || ""), ts);
  if (ts.ready) {
    check("installed under HATO_LANGUAGE_TOOLS_HOME", ts.executable.replace(/\\/g, "/").toLowerCase().startsWith(toolsHome.replace(/\\/g, "/").toLowerCase()), [ts.executable, toolsHome]);
    await call("language-service", "project.set", { workspaceId: ws, serverId: "typescript-language-server", config: { enabled: true, values: {} } }).catch(() => {});
    const defs = await until(async () => {
      const d = await call("language-service", "definitions", { workspaceId: ws, path: "main.ts", text: mainTs, position: { line: 1, character: 14 } }, { timeoutMs: 120000 }).catch(() => null);
      return d && d.length ? d : null;
    }, 120000, 1000);
    check("the installed TypeScript launcher serves definitions", defs && /target\.ts$/i.test(defs[0].targetUri), defs);
  }

  if ((await T("test.env", { name: "HATO_T_INSTALL_JAVA" })) === "1") {
    const java = await call("language-service", "dependencies.install", { workspaceId: ws, serverId: "jdtls" }, { timeoutMs: 1800000 }).catch((e) => ({ error: e.message }));
    check("JDTLS and a JDK installed", java.ready && /jdtls(\.cmd)?$/.test(java.executable || ""), java);
    if (java.ready) {
      const wrapper = await ctx.host.fs.read((await ctx.host.capabilities.request({ kind: "fs", root: toolsHome, target: { kind: "local" } })).grant, `bin/jdtls${env.platform === "windows" ? ".cmd" : ""}`);
      check("JDTLS starts with java -jar and the platform configuration, without Python", /-jar .*equinox\.launcher_.*-configuration .*config_(win|linux|mac)/.test(wrapper.text) && !/python/i.test(wrapper.text), wrapper.text);
      const javaText = "class Main {\n  static int target = 1;\n  int value = target;\n}\n";
      await write("Main.java", javaText);
      await call("language-service", "project.set", { workspaceId: ws, serverId: "jdtls", config: { enabled: true, values: { sourcePaths: ["."], outputPath: "bin" } } });
      const defs = await until(async () => {
        const d = await call("language-service", "definitions", { workspaceId: ws, path: "Main.java", text: javaText, position: { line: 2, character: 15 } }, { timeoutMs: 240000 }).catch(() => null);
        return d && d.length ? d : null;
      }, 300000, 2000);
      check("the installed JDTLS serves definitions", defs && /Main\.java$/i.test(defs[0].targetUri), defs);
    }
  } else check("JDTLS install (skipped: set HATO_T_INSTALL_JAVA=1)", true);
}
