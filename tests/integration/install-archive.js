// fs.installArchive on the real network: the official Node.js archive for this machine, verified
// against nodejs.org's SHASUMS256.txt, extracted into a granted folder and run.
// Windows: powershell -File tests\integration\run-windows-local.ps1 -Driver tests\integration\install-archive.js
// Linux/macOS: tests/integration/run-integration.sh tests/integration/install-archive.js
export default {
  id: "__driver", moduleApiVersion: 1,
  async activate(ctx) {
    try { await run(ctx); } catch (e) { check("uncaught", false, e.message + "\n" + e.stack); }
    await finish();
  },
};

async function run(ctx) {
  await T("test.approvals", { policy: "allow" });
  const env = ctx.host.env.info();
  const os = env.platform === "windows" ? "win" : env.platform === "macos" ? "darwin" : "linux";
  const arch = env.arch === "aarch64" ? "arm64" : "x64";
  const suffix = os === "win" ? `win-${arch}.zip` : `${os}-${arch}.tar.gz`;
  const base = "https://nodejs.org/download/release/latest-v22.x/";
  const sums = await ctx.host.net.fetch({ url: base + "SHASUMS256.txt" });
  const line = sums.body.split("\n").map((l) => l.trim().split(/\s+/)).find((p) => p.length === 2 && p[1].endsWith("-" + suffix));
  check("official checksum found", !!line, suffix);
  if (!line) return;
  const tmp = (await T("test.env", { name: "HATO_T_TMP" })) || (await T("test.exec", { argv: ["mktemp", "-d"] })).stdout.trim();
  const g = await ctx.host.capabilities.request({ kind: "fs", root: tmp, target: { kind: "local" }, write: true });

  const wrong = await ctx.host.fs.installArchive(g.grant, "bad", { url: base + line[1], sha256: "0".repeat(64) }).then(() => null, (e) => e);
  check("a wrong checksum is refused before anything is unpacked", wrong && /checksum mismatch/.test(wrong.message), wrong && wrong.message);
  check("nothing is left from the refused download", (await ctx.host.fs.list(g.grant, ".")).entries.every((e) => !/bad|download/.test(e.name)));
  const insecure = await ctx.host.fs.installArchive(g.grant, "x", { url: "http://nodejs.org/x.zip", sha256: line[0] }).then(() => null, (e) => e.message);
  check("plain http is refused", /https/.test(insecure || ""), insecure);
  const escape = await ctx.host.fs.installArchive(g.grant, "../outside", { url: base + line[1], sha256: line[0] }).then(() => null, (e) => e.message);
  check("a destination outside the grant is refused", !!escape, escape);

  const done = await ctx.host.fs.installArchive(g.grant, "node", { url: base + line[1], sha256: line[0], flatten: true });
  check("archive installed", done.bytes > 1e6, done);
  const exe = os === "win" ? "node.exe" : "bin/node";
  const pg = await ctx.host.capabilities.request({ kind: "process", root: tmp, target: { kind: "local" } });
  const version = await ctx.host.process.run(pg.grant, { target: { kind: "local" }, executable: `${done.path}/${exe}`, args: ["--version"], cwd: tmp }, { timeoutMs: 30000 });
  check("the extracted program runs", /^v22\./.test(version.stdout.trim()), version);
  const again = await ctx.host.fs.installArchive(g.grant, "node", { url: base + line[1], sha256: line[0], flatten: true });
  check("installing again replaces the folder in place", again.path === done.path && (await ctx.host.fs.list(g.grant, ".")).entries.filter((e) => e.name.startsWith(".node")).length === 0);
}
