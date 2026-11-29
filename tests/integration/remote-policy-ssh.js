// Machine limits against a real SSH host: the policy the daemon enforces is validated, kept across
// a daemon restart and reported; agent limits reach the workspace machine.
// Env: HATO_T_SSH_USER, HATO_T_SSH_PORT, HATO_T_SSH_KEY (and HATO_SSH_KNOWN_HOSTS), HATO_T_SSH_ROOT
// (an existing folder on the host); HATO_T_SSH_HOST (default 127.0.0.1).
// Linux/macOS: tests/integration/run-integration.sh tests/integration/remote-policy-ssh.js
// Windows:     powershell -File tests\integration\run-windows-local.ps1 -Driver tests\integration\remote-policy-ssh.js
export default {
  id: "__driver", moduleApiVersion: 1,
  async activate(ctx) {
    try { await run(ctx); } catch (e) { check("uncaught", false, e.message + "\n" + e.stack); }
    await finish();
  },
};

async function run(ctx) {
  const call = (m, f, a, o) => ctx.modules.call(m, f, a || {}, o);
  const env = async (name) => T("test.env", { name });
  const user = await env("HATO_T_SSH_USER"), root = await env("HATO_T_SSH_ROOT");
  if (!user || !root) { check("SSH host configured (set HATO_T_SSH_USER and HATO_T_SSH_ROOT)", false); return; }
  await T("test.approvals", { policy: "allow" });
  const host = (await env("HATO_T_SSH_HOST")) || "127.0.0.1";
  const pr = await call("projects", "addSsh", { host, port: Number((await env("HATO_T_SSH_PORT")) || 22), user,
    identityFile: (await env("HATO_T_SSH_KEY")) || null, remotePath: root, name: "Policy host" }, { timeoutMs: 120000 });
  const ws = `project:${pr.id}:root`;
  await call("workspace", "select", { workspaceId: ws });

  const ensured = await call("remote-runtime", "ensure", { workspaceId: ws }, { timeoutMs: 180000 });
  check("daemon runs on the host", ensured && !ensured.error, ensured);
  const machine = await call("remote-runtime", "status", { workspaceId: ws }, { timeoutMs: 60000 });
  check("status reports the enforced policy", machine.running && machine.enforced && machine.enforced.policy, machine.enforced);

  // Limited machine with daemon-enforced limits.
  await call("remote-runtime", "setPolicy", { workspaceId: ws, policy: { ...machine.policy, limited: true } }, { timeoutMs: 60000 });
  const wanted = { capabilityDeny: ["net.fetch"], fsRoots: [root], maxProcesses: 3, maxTerminals: 2, processMemoryMb: 256 };
  const set = await call("remote-runtime", "setEnforcedPolicy", { workspaceId: ws, policy: wanted }, { timeoutMs: 60000 }).catch((e) => ({ error: e.message }));
  const memoryOk = set.memoryLimitSupported === false ? set.policy?.processMemoryMb === 0 : set.policy?.processMemoryMb === 256;
  check("daemon accepts and validates the limits", set.policy && set.policy.maxProcesses === 3 && set.policy.capabilityDeny.includes("net.fetch") && memoryOk, set);
  check("the daemon says how memory is limited", ["tree", "process", "none", undefined].includes(set.memoryLimitScope), set.memoryLimitScope);
  const bad = await call("remote-runtime", "setEnforcedPolicy", { workspaceId: ws, policy: { ...wanted, fsRoots: ["relative/path"] } }).then(() => null, (e) => e.message);
  check("invalid limits are refused by the daemon", !!bad, bad);

  // Kept across a restart of the daemon.
  const sel = await T("test.state", { key: "workspace.selected" });
  const c = await ctx.host.ssh.connect({ profileId: sel.ssh.profileId, host: sel.ssh.host, port: sel.ssh.port, user: sel.ssh.user, identityFile: sel.ssh.identityFile });
  const target = { kind: "ssh", connection: c.connection };
  const before = await ctx.host.daemon.status(target);
  await ctx.host.daemon.forceUpgrade(target);
  const after = await ctx.host.daemon.status(target);
  check("daemon restarted", before && after && before.status?.pid !== after.status?.pid, [before?.status?.pid, after?.status?.pid]);
  const kept = await ctx.host.daemon.request(target, "policy.get");
  check("limits kept across the restart", kept.policy.maxProcesses === 3 && kept.policy.capabilityDeny.includes("net.fetch"), kept.policy);

  // Agent limits handed to the agent runtime on the machine.
  await call("remote-runtime", "ensure", { workspaceId: ws }, { timeoutMs: 180000 });
  const after2 = await call("remote-runtime", "status", { workspaceId: ws }, { timeoutMs: 60000 });
  check("agent limits applied without errors", !after2.limitsError, after2.limitsError);
  check("plugins pushed under the policy", Array.isArray(after2.plugins), after2.plugins);

  // Leave the host unlimited again.
  await call("remote-runtime", "setEnforcedPolicy", { workspaceId: ws, policy: { capabilityDeny: [], fsRoots: [], maxProcesses: 0, maxTerminals: 0, processMemoryMb: 0 } }).catch(() => {});
  await call("remote-runtime", "setPolicy", { workspaceId: ws, policy: { ...machine.policy, limited: false } }).catch(() => {});
}
