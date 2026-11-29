// INC-019: plugin-defined workflow blocks — contract (sdk/workflows.ts) and runtime
// (workflow-runner) with a fake plugin answering the workflowBlock.* methods.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as esbuild from 'esbuild';
let generation = 0;
const load = async path => import('data:text/javascript;base64,' + Buffer.from((await esbuild.build({ entryPoints: [path], bundle: true, format: 'esm', write: false, loader: { '.md': 'text', '.sql': 'text' } })).outputFiles[0].text).toString('base64') + '#' + generation++);
const sleep = ms => new Promise(r => setTimeout(r, ms));
async function until(fn, ms = 15000) { const end = Date.now() + ms; for (;;) { const v = await fn(); if (v) return v; if (Date.now() > end) throw new Error('timed out waiting'); await sleep(30); } }
const B = (id, type, extra = {}) => ({ id, type, label: id, prompt: '', position: { x: 0, y: 0 }, ...extra });
const out = (run, id) => run.blocks.find(b => b.blockId === id);

const JIRA = {
  id: 'jira', name: 'Jira', enabled: true, metadata: { version: '1.2.0' }, contributes: { workflowBlocks: [
    { type: 'jira.create_issue', label: 'Create issue', summary: 'Creates an issue.', group: 'Jira', color: '#2f6fd0', iconSvg: '<svg viewBox="0 0 1 1"/>', role: 'step',
      settings: [
        { key: 'project', label: 'Project', type: 'text', template: true, required: true },
        { key: 'kind', label: 'Type', type: 'select', options: ['Bug', 'Task'], default: 'Task' },
        { key: 'token', label: 'API token', type: 'secret' },
        { key: 'bad', label: 'Bad', type: 'color' },
        { key: 'sel', label: 'Empty select', type: 'select', options: [] },
      ],
      routes: ['created', 'failed', 'bad route!'], cloud: 'interact' },
    { type: 'jira.approve', label: 'Approve', role: 'step', tool: false, cloud: 'none' },
    { type: 'jira.watch', label: 'Watch', role: 'trigger' },
    { type: 'jira.tools', label: 'Jira tools', role: 'capability', routes: ['x'] },
    { type: 'other.block', label: 'Wrong namespace' },
    { type: 'jira.create_issue', label: 'Duplicate' },
    'garbage',
  ] },
};

test('contributions are validated, merged into the catalog and checked by validateWorkflow', async () => {
  const W = await load('sdk/workflows.ts'), P = await load('sdk/plugins.ts');
  const blocks = W.collectWorkflowBlocks([JIRA, { ...JIRA, id: 'off', enabled: false, contributes: { workflowBlocks: [{ type: 'off.x', label: 'X' }] } }, { id: 'none', enabled: true, contributes: null }]);
  assert.equal(P.isWorkflowBlockPlugin({ ...JIRA, kind: 'service', runsOn: 'either' }), true);
  assert.equal(P.isWorkflowBlockPlugin({ ...JIRA, kind: 'service', runsOn: 'workspace' }), true);
  assert.equal(P.isWorkflowBlockPlugin({ ...JIRA, kind: 'service', runsOn: 'ui' }), false);
  assert.equal(P.isWorkflowBlockPlugin({ ...JIRA, enabled: false, kind: 'service', runsOn: 'either' }), false);
  assert.equal(P.isWorkflowBlockPlugin({ ...JIRA, contributes: {}, kind: 'service', runsOn: 'either' }), false);
  assert.deepEqual(blocks.map(b => b.type), ['jira.create_issue', 'jira.approve', 'jira.watch', 'jira.tools']);
  const create = blocks[0];
  assert.deepEqual(create.settings.map(s => s.key), ['project', 'kind', 'token']);
  assert.deepEqual(create.routes, ['created', 'failed']);
  assert.equal(create.pluginVersion, '1.2.0');
  assert.equal(create.cloud, 'interact');
  assert.equal(blocks[1].tool, false);
  assert.equal(blocks[1].cloud, 'none');
  assert.equal(blocks[2].cloud, 'status');
  assert.deepEqual([blocks[3].tool, blocks[3].routes], [false, []]);
  const catalog = W.blockCatalog(blocks);
  assert.equal(catalog.length, W.WORKFLOW_BLOCKS.length + 4);
  assert.equal(W.blockInfo('jira.create_issue', blocks).plugin.group, 'Jira');
  W.setWorkflowBlockContributions(blocks);
  assert.ok(W.isTriggerBlock({ type: 'jira.watch' }) && W.isEventSource({ type: 'jira.watch' }) && W.isCapabilityBlock({ type: 'jira.tools' }));
  assert.ok(!W.isBuiltinTrigger({ type: 'jira.watch' }));

  const def = W.normalizeDefinition({ id: 'w', name: 'W', blocks: [
    B('s', 'start_button', { prompt: 'go' }),
    B('c', 'jira.create_issue', { config: { kind: 'Epic', token: 'leak', nested: { no: 1 } }, pluginVersion: '1.0.0' }),
    B('ok', 'text', { prompt: 'x' }), B('a', 'ai', { prompt: 'p' }), B('ap', 'jira.approve'), B('w', 'jira.watch'),
    B('m', 'missing.thing'), B('d', 'off.x'),
  ], edges: [
    { id: 'e1', from: 's', to: 'c' }, { id: 'p1', from: 'c', to: 'ok', type: 'path', label: 'created' }, { id: 'p2', from: 'c', to: 'ok', type: 'path', label: 'nope' },
    { id: 'u1', from: 'a', to: 'ap', type: 'use' }, { id: 'f1', from: 'ok', to: 'w' },
  ] });
  assert.deepEqual(def.blocks[1].config, { kind: 'Epic', token: 'leak' });
  assert.equal(def.blocks[1].pluginVersion, '1.0.0');
  const issues = W.validateWorkflow(def, { profiles: [{ id: 'c' }], blocks, plugins: [{ id: 'jira', enabled: true }, { id: 'off', enabled: false }] });
  const by = code => issues.filter(i => i.code === code);
  assert.deepEqual(by('plugin-missing').map(i => i.message), ["Plugin missing is not installed on this machine ('m')", "Plugin off is disabled on this machine ('d')"]);
  assert.deepEqual(by('missing-setting').map(i => i.blockId), ['c']);
  assert.match(by('invalid-setting')[0].message, /one of Bug, Task/);
  assert.deepEqual(by('route-label').map(i => i.edgeId), ['p2']);
  assert.deepEqual(by('invalid-use').map(i => i.edgeId), ['u1']);
  assert.deepEqual(by('invalid-follow').map(i => i.edgeId), ['f1']);
  assert.equal(by('plugin-version')[0].severity, 'warning');
  // Secrets never stay in a definition.
  assert.deepEqual(W.stripSecretConfig(def, blocks).blocks[1].config, { kind: 'Epic' });
  // Template settings render; secrets are not part of rendered config.
  assert.deepEqual(W.renderBlockConfig(create, { project: 'P-{{input}}', token: 'x' }, 'in', new Map()), { project: 'P-in', kind: 'Task' });
});

test('generated block IDs sanitize plugin type namespaces and stay unique', async () => {
  const W = await load('sdk/workflows.ts');
  const def = { blocks: [] };
  const first = W.newBlockId(def, 'example-blocks.approval');
  assert.equal(first, 'example-blocks-approval-1');
  assert.match(first, /^[A-Za-z0-9][A-Za-z0-9_-]{0,79}$/);
  def.blocks.push({ id: first });
  assert.equal(W.newBlockId(def, 'example-blocks.approval'), 'example-blocks-approval-2');
  assert.equal(W.newBlockId({ blocks: [] }, '...'), 'block-1');
});

test('local workflow-block plugins are mirrored to the daemon and disabled copies are stopped', async () => {
  const { syncLocalWorkflowBlockPlugins } = await load('Hato-plugins/modules/services/workflows/src/index.ts');
  const contributes = { workflowBlocks: [{ type: 'x.block', label: 'X' }] };
  const plugin = (id, enabled = true, kind = 'service', runsOn = 'either') => ({ id, enabled, kind, runsOn, contributes });
  const calls = [], warnings = [];
  const ctx = { host: {
    plugins: { list: async () => ({ plugins: [plugin('example-blocks'), plugin('disabled-blocks', false), plugin('ui-blocks', true, 'ui'), { id: 'ordinary', enabled: true, kind: 'service', runsOn: 'workspace', contributes: {} }] }) },
    daemon: { request: async (_target, op, args) => { calls.push([op, args.id]); return { active: true }; } },
  }, log: { warn: (...a) => warnings.push(a.join(' ')) } };
  await syncLocalWorkflowBlockPlugins(ctx, { kind: 'local' }, [plugin('example-blocks'), plugin('disabled-blocks')]);
  assert.deepEqual(calls, [['plugins.push', 'example-blocks'], ['plugins.disable', 'disabled-blocks']]);
  assert.deepEqual(warnings, []);
  calls.length = 0;
  await syncLocalWorkflowBlockPlugins(ctx, { kind: 'ssh' }, [plugin('example-blocks')]);
  assert.deepEqual(calls, [], 'remote daemons use the policy-controlled remote runtime flow');
});

test('cards are bounded data and the Cloud view follows each block\'s cloud setting', async () => {
  const W = await load('sdk/workflows.ts');
  const card = W.normalizeBlockCard({ status: 's'.repeat(500), fields: Array.from({ length: 12 }, (_, i) => ({ label: `f${i}`, value: 'v'.repeat(900) })),
    log: Array.from({ length: 40 }, (_, i) => `l${i}`), progress: 3, actions: [{ id: 'ok', label: 'OK' }, { id: 'bad id', label: 'X' }, { id: 'go', label: 'Go', kind: 'confirm', danger: true }], ui: { type: 'button' } });
  assert.equal(card.status.length, 120);
  assert.equal(card.fields.length, 8);
  assert.equal(card.fields[0].value.length, 500);
  assert.deepEqual([card.log.length, card.log[0]], [20, 'l20']);
  assert.equal(card.progress, 1);
  assert.deepEqual(card.actions, [{ id: 'ok', label: 'OK', kind: 'button' }, { id: 'go', label: 'Go', kind: 'confirm', danger: true }]);
  assert.equal(card.ui, undefined);
  assert.equal(W.normalizeBlockCard('x'), undefined);
  const blocks = W.collectWorkflowBlocks([JIRA]);
  const run = { definition: { blocks: [B('c', 'jira.create_issue'), B('a', 'jira.approve'), B('w', 'jira.watch'), B('t', 'text')] },
    blocks: ['c', 'a', 'w', 't'].map(id => ({ blockId: id, status: 'running', output: 'secret-ish', log: [{ text: 'x' }], card: { status: 'on', actions: [{ id: 'ok', label: 'OK', kind: 'button' }] } })) };
  const view = W.cloudRunView(run, blocks);
  assert.ok(out(view, 'c').card.actions);
  assert.deepEqual([out(view, 'a').card, out(view, 'a').output, out(view, 'a').log], [undefined, undefined, []]);
  assert.deepEqual([out(view, 'w').card.status, out(view, 'w').card.actions], ['on', undefined]);
  assert.equal(out(view, 't').output, 'secret-ish');
});

// ---------------------------------------------------------------- runtime with a fake plugin

function fakeDb() {
  const t = { definitions: new Map(), runs: new Map(), scopes: new Map(), secrets: new Map() };
  const sk = p => p.slice(0, 4).join('\u0000');
  const rows = (sql, p) => {
    if (/^SELECT data FROM scopes/.test(sql)) return [...t.scopes.values()].map(data => ({ data }));
    if (/^SELECT id, data FROM runs/.test(sql)) return [...t.runs.values()].map(r => ({ id: r.id, data: r.data }));
    if (/^SELECT data, env FROM runs WHERE id=\?/.test(sql)) { const r = t.runs.get(p[0]); return r ? [{ data: r.data, env: r.env }] : []; }
    if (/^SELECT id FROM runs WHERE project=\? AND workflow=\? ORDER BY created DESC LIMIT -1/.test(sql)) return [];
    if (sql === 'SELECT id FROM runs WHERE project=? AND workflow=?') return [...t.runs.values()].filter(r => r.project === p[0] && r.workflow === p[1]).map(r => ({ id: r.id }));
    if (/^SELECT data, revision FROM definitions WHERE id=\? AND project=\?/.test(sql)) { const d = t.definitions.get(p[0]); return d && d.project === p[1] ? [d] : []; }
    if (/^SELECT revision, data, project FROM definitions WHERE id=\?/.test(sql)) { const d = t.definitions.get(p[0]); return d ? [d] : []; }
    if (/^SELECT key, value FROM block_secrets/.test(sql)) return [...t.secrets.values()].filter(s => s.project === p[0] && s.workflow === p[1] && s.block === p[2]);
    if (/^SELECT block, key FROM block_secrets/.test(sql)) return [...t.secrets.values()].filter(s => s.project === p[0] && s.workflow === p[1]);
    throw new Error('unexpected query ' + sql);
  };
  const exec = (sql, p) => {
    if (/^CREATE/.test(sql)) return;
    if (/^INSERT INTO scopes/.test(sql)) return void t.scopes.set(p[0], p[1]);
    if (/^DELETE FROM scopes/.test(sql)) return void t.scopes.delete(p[0]);
    if (/^INSERT INTO runs/.test(sql)) return void t.runs.set(p[0], { id: p[0], project: p[1], workflow: p[2], created: p[3], data: p[4], env: p[5] });
    if (/^UPDATE runs SET data=\? WHERE id=\?/.test(sql)) { const r = t.runs.get(p[1]); if (r) r.data = p[0]; return; }
    if (/^INSERT INTO definitions/.test(sql)) return void t.definitions.set(p[0], { id: p[0], project: p[1], revision: p[2], data: p[3] });
    if (/^DELETE FROM definitions/.test(sql)) return void t.definitions.delete(p[0]);
    if (/^INSERT INTO block_secrets/.test(sql)) return void t.secrets.set(sk(p), { project: p[0], workflow: p[1], block: p[2], key: p[3], value: p[4] });
    if (/^DELETE FROM block_secrets WHERE project=\? AND workflow=\? AND block=\?/.test(sql)) return void t.secrets.delete(sk(p));
    if (/^DELETE FROM block_secrets/.test(sql)) { for (const [k, s] of t.secrets) if (s.project === p[0] && s.workflow === p[1]) t.secrets.delete(k); return; }
    throw new Error('unexpected exec ' + sql);
  };
  return { t, api: { openNamespace: async () => 'db', query: async (_db, sql, p = []) => rows(sql.trim(), p), exec: async (_db, sql, p = []) => { exec(sql.trim(), p); return { changes: 1 }; } } };
}

/** Minimal agent-runner: records session specs and answers every prompt with "done". */
function fakeAgents() {
  const sessions = new Map(); let seq = 0;
  const push = (s, role, text) => s.messages.push({ key: `agent-msg-${++seq}`, role, text });
  return { sessions, async call(method, a) {
    if (method === 'health') return { reasoning: true };
    if (method === 'create') { sessions.set(a.spec.id, { spec: a.spec, status: 'ready', messages: [] }); return { id: a.spec.id }; }
    const s = sessions.get(a.id); if (!s) throw new Error('no session');
    if (method === 'view') return { session: { ...s.spec, status: s.status }, messages: s.messages.slice(-(a.limit || 100)), permissions: [] };
    if (method === 'update') { s.spec = { ...s.spec, ...a.patch }; return {}; }
    if (method === 'cancel') return null;
    if (method === 'send') { push(s, 'user', a.text); push(s, 'assistant', 'done'); push(s, 'system', 'Turn ended: end_turn'); return { accepted: true }; }
    throw new Error('unexpected agent call ' + method);
  } };
}

async function runtime(plugin = {}, pluginInfo = [JIRA]) {
  const mod = (await load('Hato-plugins/modules/services/workflow-runner/src/index.ts')).default;
  const db = fakeDb(), agents = fakeAgents(), calls = [];
  let n = 0;
  const host = {
    env: { info: () => ({ platform: 'linux', sharedDir: '/tmp/hato-test-shared' }) },
    capabilities: { request: async r => ({ grant: 'g' + ++n, root: r.root }), release: async () => {} },
    resources: { release: async () => {} },
    streams: { listen: async () => ({ subId: 's', close: async () => {} }) },
    net: { listenLoopback: async () => ({ handle: 'listener', port: 4321 }), write: async () => {}, close: async () => {} },
    plugins: { list: async () => ({ plugins: pluginInfo, root: null, rootOverride: null }) },
    db: db.api,
  };
  const ctx = { moduleId: 'workflow-runner', host, log: { info() {}, warn() {}, error() {} }, events: { emit() {}, on() { return () => {}; } },
    modules: { call: async (target, method, args) => {
      if (target === 'agent-runner') return agents.call(method, args);
      calls.push({ target, method, args });
      const fn = plugin[method];
      if (!fn) throw new Error(`unknown method '${method}'`);
      return fn(args);
    } } };
  await mod.activate(ctx);
  const gw = { caller: 'daemon-client' };
  const m = (name, args = {}, meta = gw) => mod.methods[name](ctx, args, meta);
  const env = { projectId: 'p1', workspaceId: 'ws', workspaceName: 'WS', root: '/tmp', machineId: 'local', profiles: [{ id: 'claude', provider: 'claude', name: 'Claude', executable: 'x', args: [] }], defaultProfileId: 'claude', claudeSubscription: true, mcpServers: [] };
  const save = definition => m('save', { projectId: 'p1', definition });
  const start = async (definition, input = '') => { await save(definition); return (await m('start', { projectId: 'p1', workflowId: definition.id, input, env })).id; };
  const run = id => m('run', { id });
  const finished = id => until(async () => { const r = await run(id); return ['succeeded', 'failed', 'cancelled'].includes(r.status) && r; });
  return { mod, m, save, start, run, finished, calls, db, agents };
}

test('a step block runs through workflowBlock.run with rendered settings, secrets and a route', async () => {
  const rt = await runtime({ 'workflowBlock.run': async a => ({ output: `created ${a.config.project} as ${a.config.kind} with ${a.config.token ? 'token' : 'none'}`, route: 'created' }) });
  const def = { id: 'jira', name: 'Jira', blocks: [B('s', 'start_input'), B('c', 'jira.create_issue', { label: 'Create', config: { project: 'P-{{input}}', token: 'inline-secret' } }),
    B('yes', 'text', { prompt: 'yes: {{input}}' }), B('no', 'text', { prompt: 'no' })],
    edges: [{ id: 'e', from: 's', to: 'c' }, { id: 'y', from: 'c', to: 'yes', type: 'path', label: 'created' }, { id: 'n', from: 'c', to: 'no', type: 'path', label: 'failed' }] };
  const saved = await rt.save(def);
  assert.equal(saved.definition.blocks[1].config.token, undefined, 'secret values are stripped from the definition');
  await rt.m('setBlockSecret', { projectId: 'p1', workflowId: 'jira', blockId: 'c', key: 'token', value: 's3cret' });
  assert.deepEqual(await rt.m('blockSecrets', { projectId: 'p1', workflowId: 'jira' }), { c: ['token'] });
  await assert.rejects(rt.m('blockSecrets', { projectId: 'p1', workflowId: 'jira' }, { caller: 'jira' }), /gateway/);
  const done = await rt.finished(await rt.start(def, '42'));
  assert.equal(done.status, 'succeeded', done.error);
  assert.equal(out(done, 'c').output, 'created P-42 as Task with token');
  assert.equal(out(done, 'c').selectedRoute, 'created');
  assert.equal(out(done, 'yes').output, 'yes: created P-42 as Task with token');
  assert.equal(out(done, 'no').status, 'idle');
  const call = rt.calls.find(c => c.method === 'workflowBlock.run');
  assert.equal(call.target, 'jira');
  assert.deepEqual([call.args.type, call.args.input, call.args.config.token, call.args.block.id], ['jira.create_issue', '42', 's3cret', 'c']);
  assert.ok(!JSON.stringify(done).includes('s3cret'), 'the secret never appears in run state or logs');
});

test('plugins update cards, log and ask through the runner API; other callers are refused', async () => {
  let release;
  const gate = new Promise(r => { release = r; });
  let rt;
  rt = await runtime({ 'workflowBlock.run': async a => {
    await rt.m('blockUpdate', { run: a.run, block: a.block, card: { status: 'Creating', progress: 0.5, actions: [{ id: 'stop', label: 'Stop' }] } }, { caller: 'jira' });
    await rt.m('blockLog', { run: a.run, block: a.block, text: 'step one' }, { caller: 'jira' });
    const { answer } = await rt.m('blockAsk', { run: a.run, block: a.block, question: 'Ship it?', kind: 'yesno' }, { caller: 'jira' });
    await gate;
    return { output: `answer=${answer}` };
  }, 'workflowBlock.action': async () => { release(); } });
  const id = await rt.start({ id: 'ask', name: 'Ask', blocks: [B('c', 'jira.create_issue', { config: { project: 'P' } })], edges: [] });
  const waiting = await until(async () => { const r = await rt.run(id); return out(r, 'c').status === 'awaiting_user_input' && r; });
  const st = out(waiting, 'c');
  assert.deepEqual([st.card.status, st.card.progress, st.card.log, st.ask], ['Creating', 0.5, ['step one'], { kind: 'yesno' }]);
  assert.equal(st.question, 'Ship it?');
  await assert.rejects(rt.m('blockUpdate', { run: { id }, block: { id: 'c' }, card: {} }, { caller: 'evil' }), /does not belong/);
  await assert.rejects(rt.m('blockUpdate', { run: { id: 'nope' }, block: { id: 'c' }, card: {} }, { caller: 'jira' }), /Unknown/);
  await rt.m('answer', { runId: id, blockId: 'c', pauseId: st.pauseId, answer: 'Y' });
  await until(async () => out(await rt.run(id), 'c').status === 'running');
  await assert.rejects(rt.m('blockAction', { runId: id, blockId: 'c', actionId: 'gone' }), /no longer offered/);
  await rt.m('blockAction', { runId: id, blockId: 'c', actionId: 'stop' });
  const done = await rt.finished(id);
  assert.equal(out(done, 'c').output, 'answer=yes');
  assert.equal(rt.calls.find(c => c.method === 'workflowBlock.action').args.actionId, 'stop');
});

test('cloud actions follow the block cloud setting', async () => {
  let release;
  const gate = new Promise(r => { release = r; });
  let rt;
  rt = await runtime({ 'workflowBlock.run': async a => {
    await rt.m('blockUpdate', { run: a.run, block: a.block, card: { actions: [{ id: 'ok', label: 'OK' }] } }, { caller: 'jira' });
    await gate; return { output: 'x' };
  }, 'workflowBlock.action': async () => {} });
  const id = await rt.start({ id: 'c', name: 'C', blocks: [B('a', 'jira.approve')], edges: [] });
  await until(async () => out(await rt.run(id), 'a').card);
  await assert.rejects(rt.m('blockAction', { runId: id, blockId: 'a', actionId: 'ok', via: 'cloud' }), /Hato Cloud/);
  await rt.m('blockAction', { runId: id, blockId: 'a', actionId: 'ok' });
  release();
  await rt.finished(id);
});

test('cancel calls workflowBlock.cancel and abandons a call that ignores it; timeouts fail the block', async () => {
  const rt = await runtime({ 'workflowBlock.run': () => new Promise(() => {}), 'workflowBlock.cancel': async () => {} });
  const id = await rt.start({ id: 'hang', name: 'Hang', blocks: [B('c', 'jira.create_issue', { config: { project: 'P' } })], edges: [] });
  await until(async () => out(await rt.run(id), 'c').status === 'running');
  await rt.m('cancel', { id });
  assert.ok(rt.calls.some(c => c.method === 'workflowBlock.cancel' && c.args.block.id === 'c'));
  const done = await rt.finished(id);
  assert.equal(done.status, 'cancelled');
  await until(async () => out(await rt.run(id), 'c').error, 8000);
  assert.match(out(await rt.run(id), 'c').error, /abandoned|cancelled/);

  const timed = await rt.finished(await rt.start({ id: 'slow', name: 'Slow', blocks: [B('c', 'jira.create_issue', { config: { project: 'P' }, timeoutSeconds: 1 })], edges: [] }));
  assert.equal(timed.status, 'failed');
  assert.match(out(timed, 'c').error, /timed out after 1 s/);
});

test('a missing plugin fails validation; a plugin that disappears fails only its block', async () => {
  const rt = await runtime({}, []);
  await assert.rejects(rt.start({ id: 'gone', name: 'Gone', blocks: [B('c', 'jira.create_issue')], edges: [] }), /Plugin jira is not installed on this machine/);
  const live = await runtime({ 'workflowBlock.run': async () => { throw new Error("no module 'jira'"); } });
  const done = await live.finished(await live.start({ id: 'w', name: 'W', blocks: [B('c', 'jira.create_issue', { config: { project: 'P' } })], edges: [] }));
  assert.equal(done.status, 'failed');
  assert.match(out(done, 'c').error, /Plugin jira is not available/);
});

test('trigger blocks arm with the run, fire through the runner and disarm on cancel', async () => {
  const rt = await runtime({ 'workflowBlock.arm': async () => {}, 'workflowBlock.disarm': async () => {} });
  const id = await rt.start({ id: 't', name: 'T', blocks: [B('w', 'jira.watch'), B('echo', 'text', { prompt: 'got {{input}}' })], edges: [{ id: 'e', from: 'w', to: 'echo', type: 'queue' }] });
  const armed = await until(async () => { const r = await rt.run(id); return out(r, 'w').status === 'waiting_trigger' && r; });
  assert.equal(armed.status, 'waiting');
  assert.ok(rt.calls.some(c => c.method === 'workflowBlock.arm'));
  await assert.rejects(rt.m('fire', { type: 'jira.watch', input: 'x' }, { caller: 'evil' }), /own block types/);
  assert.deepEqual(await rt.m('fire', { type: 'jira.watch', input: 'one' }, { caller: 'jira' }), { delivered: 1 });
  await until(async () => out(await rt.run(id), 'echo').output === 'got one');
  assert.deepEqual(await rt.m('fire', { type: 'jira.watch', workflowId: 'other', input: 'two' }, { caller: 'jira' }), { delivered: 0 });
  assert.equal(out(await rt.run(id), 'w').status, 'waiting_trigger', 'plugin triggers stay armed');
  await rt.m('cancel', { id });
  assert.equal((await rt.finished(id)).status, 'cancelled');
  assert.ok(rt.calls.some(c => c.method === 'workflowBlock.disarm'));
});

test('capability blocks attach plugin MCP servers and instructions to connected agents', async () => {
  const rt = await runtime({ 'workflowBlock.capability': async () => ({ mcp: { name: 'Jira MCP', command: 'jira-mcp', args: ['--stdio'], env: [] }, instructions: 'Use Jira tools for tickets.' }) });
  const done = await rt.finished(await rt.start({ id: 'cap', name: 'Cap', blocks: [B('a', 'ai', { prompt: 'Help' }), B('t', 'jira.tools')], edges: [{ id: 'u', from: 'a', to: 't', type: 'use' }] }));
  assert.equal(done.status, 'succeeded', done.error);
  const [session] = rt.agents.sessions.values();
  assert.deepEqual(session.spec.mcps.map(m => m.id), ['hato-workflow', 'plugin-block-t']);
  assert.equal(session.spec.mcps[1].command, 'jira-mcp');
  assert.ok(session.messages[0].text.includes('Use Jira tools for tickets.'));

  const failing = await runtime({ 'workflowBlock.capability': async () => { throw new Error('token expired'); } });
  await failing.finished(await failing.start({ id: 'cap', name: 'Cap', blocks: [B('a', 'ai', { prompt: 'Help' }), B('t', 'jira.tools')], edges: [{ id: 'u', from: 'a', to: 't', type: 'use' }] }));
  const [s2] = failing.agents.sessions.values();
  const catalogue = JSON.parse(s2.messages[0].text.match(/Connected workflow blocks and capabilities: (\[.*?\])\./)[1]);
  assert.deepEqual([catalogue[0].status, catalogue[0].reason], ['unavailable', 'token expired']);
});

test('the designer offers plugin blocks, generates their settings form and renders cards', async () => {
  const W = await load('sdk/workflows.ts');
  const blocks = W.collectWorkflowBlocks([JIRA]);
  const mod = (await load('Hato-plugins/modules/ui/workflows-panel/src/index.ts')).default;
  const calls = [], events = new Map();
  const def = { id: 'wf', name: 'WF', version: 1, createdAt: '', updatedAt: '', blocks: [
    B('c', 'jira.create_issue', { config: { project: 'P' }, position: { x: 10, y: 10 } }), B('done', 'text', { prompt: 'x', position: { x: 300, y: 10 } }),
    B('m', 'missing.thing', { position: { x: 10, y: 200 } }),
  ], edges: [] };
  const ctx = { events: { on(topic, fn) { events.set(topic, fn); }, emit() {} }, state: { set() {}, get: k => k === 'workspace.selected' ? { id: 'ws', name: 'WS', location: 'local' } : { workflows: true }, watch() {} }, ui: { invalidate() {} },
    modules: { async call(module, method, args) {
      calls.push([method, args]);
      if (method === 'catalog') return { profiles: [], skills: [], agentFiles: [], mcps: [], templates: [], blocks, plugins: [{ id: 'jira', enabled: true }], workspace: { location: 'local' } };
      if (method === 'list') return [{ id: 'wf', name: 'WF', revision: 3, blocks: 3 }];
      if (method === 'get') return { definition: structuredClone(def), revision: 3, issues: [] };
      if (method === 'runs') return [];
      if (method === 'blockSecrets') return calls.some(c => c[0] === 'setBlockSecret') ? { c: ['token'] } : {};
      if (method === 'setBlockSecret') return null;
      throw new Error('unexpected ' + method);
    } } };
  await mod.activate(ctx);
  const event = (action, value = '', key = action, inputs = {}) => mod.onEvent(ctx, { action, key, value, inputs });
  const walk = n => [n, ...(n.children || []).flatMap(walk), ...(n.items || []).flatMap(i => (i.children || []).flatMap(walk))];
  const nodes = () => walk(mod.render());
  await event('openDesigner', 'wf');
  const canvas = () => nodes().find(n => n.type === 'canvas' && n.moveAction === 'moveBlock');
  const item = id => canvas().items.find(i => i.key === id);
  assert.equal(item('c').children[0].style.background, '#2f6fd0', 'plugin color on the card header');
  assert.equal(item('m').style.borderColor, 'danger', 'missing plugin is flagged');
  assert.ok(walk(item('m')).some(n => /not installed on this machine/.test(n.text || '')));
  await event('addMenu', true);
  assert.ok(nodes().some(n => n.key === 'grp-Jira'), 'palette groups plugin blocks');
  assert.ok(nodes().some(n => n.type === 'choice' && n.value === 'jira.watch'));
  await event('addMenu', false);
  await event('selectBlock', { key: 'c' });
  const secret = nodes().find(n => n.key === 'sec:c:token');
  assert.equal(secret.secret, true, 'secret settings are masked');
  assert.ok(nodes().some(n => n.type === 'select' && n.key === 'pf:c:kind'));
  await event('pluginField', 'Bug', 'pf:c:kind');
  assert.deepEqual(mod.snapshot().draft.blocks[0].config, { project: 'P', kind: 'Bug' });
  await event('pluginField', 'x', 'pf:c:token');
  assert.equal(mod.snapshot().draft.blocks[0].config.token, undefined, 'secret values never enter the draft');
  await event('secretSave', '', 'sec:c:token', { 'sec:c:token': 'hunter2' });
  assert.deepEqual(calls.find(c => c[0] === 'setBlockSecret')[1], { workspaceId: 'ws', workflowId: 'wf', blockId: 'c', key: 'token', value: 'hunter2' });
  assert.ok(nodes().some(n => /stored on the run machine/.test(n.text || '')));
  await event('connect', { from: 'c', to: 'done' });
  assert.deepEqual(canvas().edges.map(e => [e.from, e.to, e.label]), [['c', 'done', 'created']], 'connections from routed blocks become named paths');
  const catalogs = calls.filter(c => c[0] === 'catalog').length;
  events.get('kernel.modules.changed')?.({});
  await sleep(80);
  assert.ok(calls.filter(c => c[0] === 'catalog').length > catalogs, 'plugin changes refresh an open designer catalog');
  assert.equal(mod.snapshot().draft.blocks[0].config.kind, 'Bug', 'catalog refresh keeps the open draft');
  mod.deactivate();

  const P = await load('Hato-plugins/modules/ui/workflows-panel/src/plugin-blocks.ts');
  const view = P.cardView('run', B('c', 'jira.create_issue'), { title: 'PROJ-1', status: 'Creating', progress: 0.4, fields: [{ label: 'Key', value: 'PROJ-1' }], log: ['a', 'b'],
    actions: [{ id: 'stop', label: 'Stop', kind: 'confirm', danger: true }, { id: 'note', label: 'Add note', kind: 'text' }] }, s => s).flatMap(walk);
  assert.ok(view.some(n => n.type === 'progress' && n.value === 0.4));
  assert.ok(view.some(n => n.text === 'PROJ-1 · Creating'));
  assert.ok(view.some(n => n.action === 'cardConfirm' && n.variant === 'danger'), 'confirm actions need a second click');
  assert.ok(view.some(n => n.type === 'textInput' && n.key === 'cact:run:c:note'));
});

test('the example-blocks plugin runs its step, ask, trigger and capability blocks and survives a hot reload', async () => {
  const fs = await import('node:fs');
  const manifest = JSON.parse(fs.readFileSync('Hato-plugins/modules/services/example-blocks/manifest.json', 'utf8'));
  assert.deepEqual(manifest.callableBy, { 'workflow-runner': ['workflowBlock.'] });
  const info = { id: manifest.id, name: manifest.name, enabled: true, contributes: manifest.contributes, metadata: { version: manifest.version } };
  let example = (await load('Hato-plugins/modules/services/example-blocks/src/index.ts')).default;
  let rt;
  const exampleCtx = { moduleId: 'example-blocks', log: { warn() {} }, modules: { call: (target, method, args) => { assert.equal(target, 'workflow-runner'); return rt.m(method, args, { caller: 'example-blocks' }); } } };
  const bridge = new Proxy({}, { get: (_t, method) => args => {
    const fn = example.methods[method]; if (!fn) throw new Error(`unknown method '${method}'`);
    return fn(exampleCtx, args, { caller: 'workflow-runner' });
  } });
  rt = await runtime(bridge, [info]);
  await example.activate?.(exampleCtx);

  // Step with routes; the secret reaches only the plugin.
  const routed = { id: 'cls', name: 'Classify', blocks: [B('s', 'start_input'), B('c', 'example-blocks.classify'), B('pos', 'text', { prompt: 'yay' }), B('neg', 'text', { prompt: 'nay' })],
    edges: [{ id: 'e', from: 's', to: 'c' }, { id: 'p', from: 'c', to: 'pos', type: 'path', label: 'positive' }, { id: 'n', from: 'c', to: 'neg', type: 'path', label: 'negative' }] };
  await rt.save(routed);
  await rt.m('setBlockSecret', { projectId: 'p1', workflowId: 'cls', blockId: 'c', key: 'signingKey', value: 'k3y' });
  const r1 = await rt.finished(await rt.start(routed, 'this is great, ship it'));
  assert.equal(r1.status, 'succeeded', r1.error);
  assert.deepEqual([out(r1, 'pos').output, out(r1, 'neg').status], ['yay', 'idle']);
  assert.deepEqual(out(r1, 'c').card.fields, [{ label: 'Score', value: '2' }, { label: 'Signing key', value: 'set' }]);
  assert.ok(!JSON.stringify(r1).includes('k3y'));

  // Approval: live countdown card, card action, then a yes/no question.
  const approval = { id: 'ap', name: 'Approve', blocks: [B('a', 'example-blocks.approval', { config: { question: 'Ship {{input}}?', warmup: 30 } }), B('ok', 'text', { prompt: 'shipped' })],
    edges: [{ id: 'p', from: 'a', to: 'ok', type: 'path', label: 'approved' }] };
  const id2 = await rt.start(approval, 'v2');
  const counting = await until(async () => { const r = await rt.run(id2); return out(r, 'a').card?.actions && r; });
  assert.match(out(counting, 'a').card.status, /Asking in/);
  await rt.m('blockAction', { runId: id2, blockId: 'a', actionId: 'skip' });
  const asking = await until(async () => { const r = await rt.run(id2); return out(r, 'a').status === 'awaiting_user_input' && r; });
  assert.deepEqual([out(asking, 'a').question, out(asking, 'a').ask], ['Ship v2?', { kind: 'yesno' }]);
  await rt.m('answer', { runId: id2, blockId: 'a', pauseId: out(asking, 'a').pauseId, answer: 'yes' });
  const r2 = await rt.finished(id2);
  assert.equal(out(r2, 'ok').output, 'shipped');

  // Trigger: ticks fire followers; a hot reload of the plugin keeps the ticker and the run.
  const ticking = { id: 'tick', name: 'Tick', blocks: [B('t', 'example-blocks.ticker', { config: { intervalSeconds: 1, maxTicks: 3, message: 'hi' } }), B('log', 'text', { prompt: 'got {{input}}' })],
    edges: [{ id: 'q', from: 't', to: 'log', type: 'queue' }] };
  const id3 = await rt.start(ticking);
  await until(async () => (out(await rt.run(id3), 'log').runs || 0) >= 1, 8000);
  const snapshot = example.snapshot();
  example.deactivate();
  example = (await load('Hato-plugins/modules/services/example-blocks/src/index.ts')).default;
  await example.activate(exampleCtx, snapshot);
  await until(async () => out(await rt.run(id3), 'log').runs >= 3, 8000);
  assert.match(out(await rt.run(id3), 'log').output, /got .*"tick":3/);
  assert.equal((await rt.run(id3)).status, 'waiting', 'the run stays open while its trigger is armed');
  await rt.m('cancel', { id: id3 });

  // Capability: house rules reach the connected agent.
  const cap = await rt.finished(await rt.start({ id: 'cap', name: 'Cap', blocks: [B('a', 'ai', { prompt: 'Help' }), B('rules', 'example-blocks.notes', { config: { rules: 'Be brief.' } })], edges: [{ id: 'u', from: 'a', to: 'rules', type: 'use' }] }));
  assert.equal(cap.status, 'succeeded', cap.error);
  const session = [...rt.agents.sessions.values()].at(-1);
  assert.ok(session.messages[0].text.includes('House rules from "rules": Be brief.'));
  example.deactivate();
});
