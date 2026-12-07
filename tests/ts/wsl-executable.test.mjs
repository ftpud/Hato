import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import * as esbuild from 'esbuild';
const built = await esbuild.build({ entryPoints: ['sdk/agent-executable.ts'], bundle: true, format: 'esm', write: false });
const { FIND_EXECUTABLE_SH } = await import('data:text/javascript;base64,' + Buffer.from(built.outputFiles[0].text).toString('base64'));

// `command` and `grep` are shadowed by functions, so no real WSL or /mnt/c is needed.
const find = (name, resolved, wsl) => {
  const r = spawnSync('/bin/sh', ['-c', `command() { [ -n "$RESOLVED" ] && echo "$RESOLVED"; }; grep() { [ "$WSL" = 1 ]; }; ${FIND_EXECUTABLE_SH}; printf %s "$p"`, 'find', name],
    { env: { RESOLVED: resolved, WSL: wsl ? '1' : '0' }, encoding: 'utf8' });
  return r.status === 0 ? r.stdout : null;
};
const shim = '/mnt/c/Users/me me/AppData/Roaming/npm/claude-agent-acp';

test('Windows shims on the WSL PATH count as missing', { skip: process.platform === 'win32' }, () => {
  assert.equal(find('claude-agent-acp', shim, true), null);
  assert.equal(find('claude-agent-acp', '/home/me/.nvm/bin/claude-agent-acp', true), '/home/me/.nvm/bin/claude-agent-acp');
  assert.equal(find('missing', '', true), null);
});

test('explicit paths and /mnt on other machines are kept', { skip: process.platform === 'win32' }, () => {
  assert.equal(find(shim, shim, true), shim);
  assert.equal(find('tool', '/mnt/d/bin/tool', false), '/mnt/d/bin/tool');
  assert.equal(find('tool', '/mnt/data/bin/tool', true), '/mnt/data/bin/tool');
});

test('the script can be embedded in single quotes', () => assert.ok(!FIND_EXECUTABLE_SH.includes("'")));
