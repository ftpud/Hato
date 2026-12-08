import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import * as esbuild from 'esbuild';
const load = async path => {
  const built = await esbuild.build({ entryPoints: [path], bundle: true, format: 'esm', write: false });
  return import('data:text/javascript;base64,' + Buffer.from(built.outputFiles[0].text).toString('base64'));
};
const tools = await load('sdk/tools.ts');
const git = { id: 'git', name: 'Git', purpose: 'Changes', commands: ['git'], packages: { brew: 'git', apt: 'git' } };

test('plugin tool declarations cannot inject a command line', () => {
  assert.equal(tools.parseTool({ ...git, commands: [] }), null);
  assert.equal(tools.parseTool({ ...git, id: 'a b' }), null);
  for (const evil of ['git; rm -rf ~', 'git && x', '$(x)', '`x`', 'git\nx', 'a | b']) {
    const t = tools.parseTool({ ...git, packages: { brew: evil }, npm: evil });
    assert.equal(t.packages.brew, undefined); assert.equal(t.npm, undefined);
  }
  assert.equal(tools.parseTool({ ...git, version: '--delete' }).version, undefined);
});

test('install commands follow the machine', () => {
  const t = tools.parseTool(git), p = { os: 'linux', pm: 'apt', root: false, npmUser: true };
  assert.equal(tools.installCommand(t, p), 'sudo apt-get update && sudo apt-get install -y git');
  assert.equal(tools.installCommand(t, { ...p, root: true }), 'apt-get update && apt-get install -y git');
  assert.equal(tools.installCommand(t, { ...p, pm: 'apk' }), null);
  assert.equal(tools.installCommand({ ...t, npm: '@a/b@latest' }, p), 'npm install -g --prefix "$HOME/.local" @a/b@latest');
});

test('the POSIX probe finds programs and paths and reports broken and old ones', { skip: process.platform === 'win32' }, () => {
  const c = (id, command, extra = {}) => ({ id, name: id, purpose: id, group: 'Core tools', kind: 'command', commands: [].concat(command), ...extra });
  const checks = [c('sh', ['no-such-tool', 'sh']), c('gone', 'no-such-tool'), c('broken', process.execPath, { version: '--no-such-flag' }),
    c('old', process.execPath, { version: '--version', minMajor: 999 }), tools.pathCheck('dir', 'x', '/usr/bin'), tools.pathCheck('lost', 'x', '/no such/dir')];
  const r = spawnSync('/bin/sh', ['-c', tools.TOOLS_POSIX], { env: { ...process.env, HATO_TOOLS: tools.probeInput(checks) }, encoding: 'utf8' });
  const results = tools.evaluateTools(checks, tools.parseToolProbe(r.stdout));
  assert.deepEqual(results.map(x => x.status), ['ok', 'missing', 'broken', 'outdated', 'ok', 'missing']);
});

test('the page shows Install, hides the command until asked, and sends it to the right machine', async () => {
  const page = await load('Hato-plugins/modules/ui/settings/src/tools.ts');
  const result = { id: 'git', name: 'Git', purpose: 'x', group: 'Core tools', optional: false, status: 'missing', path: null, version: null, detail: null, command: 'brew install git', url: null, setup: null };
  const machine = { id: 'ssh:1', name: 'me@box', workspaceId: 'project:p:root', os: 'linux', busy: false, error: null, checkedAt: 1, results: [result] };
  const emitted = [];
  const ctx = { state: { get: () => ({ selected: 'ssh:1', machines: [machine] }) }, events: { emit: (t, v) => emitted.push([t, v]) } };
  const copies = () => JSON.stringify(page.toolsPage(ctx)).includes('"copyText":"brew install git"');
  assert.equal(copies(), false);
  page.toolsEvent(ctx, 'expand', 'ssh:1|git');
  assert.equal(copies(), true);
  assert.deepEqual(page.toolsEvent(ctx, 'install', 'git'), { close: true });
  assert.deepEqual(emitted, [['settings.installTool', { workspaceId: 'project:p:root', id: 'git', command: 'brew install git', language: 'sh' }]]);
});
