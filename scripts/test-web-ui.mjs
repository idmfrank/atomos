import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import vm from 'node:vm';
import { webcrypto } from 'node:crypto';
const source = readFileSync(new URL('../apps/atomos-web/src/app.js', import.meta.url), 'utf8');
const tick = () => new Promise(resolve => setImmediate(resolve));
async function fixture(storage = new Map(), local = false) {
  const nodes = new Map(), calls = [], timers = [];
  const node = id => {
    if (!nodes.has(id)) nodes.set(id, { id, value: '', hidden: false, textContent: '', children: [], handlers: {},
      addEventListener(type, fn) { this.handlers[type] = fn; },
      append(...v) { this.children.push(...v); },
      replaceChildren(...v) { this.children = v; },
      querySelector() { return node(id + '-button'); } });
    return nodes.get(id);
  };
  let dispatch = path => path === '/api/session' ? { csrf: 'fixture-csrf', tools: local ? 'bounded files' : 'unavailable', scope:local ? 'a'.repeat(64) : null } : { events: [] };
  const context = vm.createContext({
    document: { hidden: false, getElementById: node, createElement: kind => ({ ...node('created-' + Math.random()), kind }),
      addEventListener() {} },
    sessionStorage: { getItem: k => storage.get(k) ?? null, setItem: (k, v) => storage.set(k, v), removeItem: k => storage.delete(k) },
    TextEncoder, Uint8Array, crypto: webcrypto, AbortSignal, console,
    setTimeout: fn => { timers.push(fn); },
    fetch: async (path, options) => {
      calls.push({ path, options });
      const r = await dispatch(path, options);
      return { ok: !r.error, status: r.error ? 503 : 200, json: async () => r };
    },
  });
  vm.runInContext(source, context); await tick(); await tick();
  return { nodes, node, calls, timers, storage, setDispatch: fn => { dispatch = fn; },
    event: async id => { await node(id).handlers.submit({ preventDefault() {} }); await tick(); },
    click: async id => { await node(id).handlers.click(); await tick(); } };
}
test('session restore and polling only read; reconnect never submits', async () => {
  const f = await fixture();
  assert.deepEqual(f.calls.map(c => c.path), ['/api/session', '/api/events?after=0']);
  assert.ok(f.calls.every(c => !c.options.method));
  await f.timers.shift()(); await tick();
  assert.ok(f.calls.every(c => c.path !== '/api/tasks'));
});
test('lost response and reload preserve one durable submission key', async () => {
  const f = await fixture(); f.node('goal').value = 'private fixture';
  f.setDispatch(path => path === '/api/tasks' ? { error: 'unconfirmed' } : { events: [] });
  await f.event('submit');
  const saved = JSON.parse(f.storage.get('atomos-pending'));
  assert.equal(saved.goal, 'private fixture'); assert.equal(saved.key.length, 64);
  await f.event('submit');
  const sends = f.calls.filter(c => c.path === '/api/tasks');
  assert.equal(sends.length, 2); assert.equal(sends[0].options.body, sends[1].options.body);
  const reload = await fixture(f.storage);
  assert.equal(reload.node('goal').value, 'private fixture');
  assert.equal(reload.calls.filter(c => c.path === '/api/tasks').length, 0);
  reload.setDispatch(() => ({ id: 7, state: 'queued', synthetic: true }));
  await reload.event('submit');
  assert.equal(JSON.parse(reload.calls.find(c => c.path === '/api/tasks').options.body).key, saved.key);
  assert.equal(reload.storage.has('atomos-pending'), false);
});
test('password is cleared and never persisted to browser storage', async () => {
  const f = await fixture(); f.node('username').value = 'fixture'; f.node('password').value = 'temporary password';
  f.setDispatch(path => path === '/api/login' ? { csrf: 'fresh-csrf' } : { events: [] });
  await f.event('login');
  assert.equal(f.node('password').value, ''); assert.equal(f.storage.size, 0);
  assert.equal(f.calls.find(c => c.path === '/api/login').options.method, 'POST');
});
test('logout never cancels work and requires protected request', async () => {
  const f = await fixture(); f.setDispatch(() => ({ logged_out: true }));
  await f.click('logout');
  assert.ok(!f.calls.some(c => c.path.endsWith('/cancel')));
  const request = f.calls.find(c => c.path === '/api/logout');
  assert.equal(request.options.headers['X-AtomOS-CSRF'], 'fixture-csrf');
  assert.equal(f.node('workspace').hidden, true);
});
test('untrusted text uses DOM text and visible task count stays bounded', async () => {
  const f = await fixture();
  f.setDispatch(() => ({ events: Array.from({ length: 150 }, (_, i) => ({ id: i + 1, cursor: i + 1, state: '<script>untrusted</script>' })) }));
  await f.timers.shift()(); await tick();
  assert.equal(f.node('tasks').children.length, 100);
  assert.ok(!source.includes('innerHTML')); assert.ok(source.includes('textContent'));
});
test('oversized UTF8 goal never dispatches or creates pending work', async () => {
  const f = await fixture(); f.node('goal').value = '🙂'.repeat(2049);
  await f.event('submit');
  assert.ok(!f.calls.some(c => c.path === '/api/tasks'));
  assert.equal(f.storage.size, 0);
});

test('local action retries bind exact request and workspace across reload', async () => {
 const storage = new Map(); const f = await fixture(storage, true);
 f.node('goal').value = 'label'; f.node('operation').value='create';f.node('file-path').value='notes.txt';f.node('file-text').value='<script>plain text</script>';
 f.setDispatch(path => path === '/api/tasks' ? {error:'lost'} : {events:[]});
 await f.event('submit');
 const saved=JSON.parse(storage.get('atomos-pending'));
 assert.equal(saved.scope,'a'.repeat(64)); assert.deepEqual(saved.request,{op:'create',path:'notes.txt',text:'<script>plain text</script>'});
 const reloaded=await fixture(storage,true);reloaded.node('file-text').value='changed';
 reloaded.setDispatch(path=>path==='/api/tasks'?{id:1,state:'completed',synthetic:false}: {events:[]});
 await reloaded.event('submit');
 const posted=JSON.parse(reloaded.calls.find(c=>c.path==='/api/tasks').options.body);
 assert.deepEqual(posted,saved);assert.equal(storage.has('atomos-pending'),false);
});
test('local form sends no authority fields and preserves unknown acceptance', async () => {
 const f=await fixture(new Map(),true);
 f.node('goal').value='resources';f.node('operation').value='inspect';
 f.setDispatch(path=>path==='/api/tasks'?{error:'unconfirmed'}:{events:[]});
 await f.event('submit');
 const posted=JSON.parse(f.calls.find(c=>c.path==='/api/tasks').options.body);
 assert.deepEqual(Object.keys(posted).sort(),['goal','key','request','scope']);
 assert.deepEqual(posted.request,{op:'inspect'});
 assert.ok(f.storage.has('atomos-pending'));assert.equal(f.node('operation').disabled,true);
});

test('report command has no path, retries exactly once per click, and retrieves saved evidence', async () => {
  const f = await fixture(new Map(), true);
  f.node('operation').value = 'sample_report';
  f.node('operation').handlers.change();
  assert.equal(f.node('path-field').hidden, true);
  assert.equal(f.node('text-field').hidden, true);
  f.node('file-path').value = '../other';
  f.node('file-text').value = 'stale contents';
  f.node('goal').value = 'Show the status in the sample report.';
  f.setDispatch(() => ({ error: 'unconfirmed' }));
  await f.event('submit');
  const original = JSON.parse(f.storage.get('atomos-pending'));
  assert.deepEqual(original.request, { op: 'sample_report' });
  assert.equal(original.scope, 'a'.repeat(64));
  const reload = await fixture(f.storage, true);
  assert.equal(reload.node('operation').value, 'sample_report');
  assert.equal(reload.node('operation').disabled, true);
  const completed = { id: 2, state: 'completed', dispatches: 1, report_policy: {
    task_id: 2, decision: 'allow', reason: 'supported_command', agent: 'a'.repeat(32), policy: 'sample-read-v1'
  } };
  const reply = path => {
    if (path === '/api/tasks') return { id: 2, state: 'queued' };
    if (path.startsWith('/api/events')) return { events: [{ id: 2, state: 'completed', cursor: 3 }] };
    if (path === '/api/task/2/result') return {
      action: { op: 'sample_report', route: 'local', model_calls: 0 },
      output: { result: 'sample_report', status: 'Failed', evidence: 'Expected 12 records, received 9.' }
    };
    if (path === '/api/task/2/actions') return { actions: [] };
    return completed;
  };
  reload.setDispatch(reply);
  await reload.event('submit');
  await reload.timers.shift()();
  const posts = reload.calls.filter(c => c.options.method === 'POST');
  assert.equal(posts.length, 1);
  assert.deepEqual(JSON.parse(posts[0].options.body), original);
  assert.match(reload.node('result').textContent, /Failed\nExpected 12 records, received 9\./);
  assert.match(reload.node('result').textContent, /Local · 1 verified read · 0 model calls/);
  const detail = reload.node('tasks').children[0].children[0];
  assert.match(detail.children[2].textContent, /1 local dispatch/);
  assert.match(detail.children[3].textContent, /Read allowed · supported command · sample-read-v1/);
  assert.match(detail.children[4].textContent, /Requested by owner · Agent a{32}/);
  const inspect = await fixture(f.storage, true);
  inspect.setDispatch(reply);
  inspect.node('task-id').value = '2';
  await inspect.event('inspect');
  assert.equal(inspect.node('result').textContent, reload.node('result').textContent);
  const saved = inspect.node('tasks').children[0].children[0];
  assert.equal(saved.children[4].textContent, detail.children[4].textContent);
  assert.ok(inspect.calls.every(c => !c.options.method));
});

test('a refused report command asks for clarification and allows correction', async () => {
  const f = await fixture(new Map(), true);
  f.node('operation').value = 'sample_report';
  f.node('goal').value = 'Status?';
  f.setDispatch(() => ({ id: 3, state: 'failed', failure: 'fixture_mismatch', dispatches: 0,
    report_policy: { task_id: 3, decision: 'deny', reason: 'unsupported_command', agent: 'b'.repeat(32), policy: 'sample-read-v1' }
  }));
  await f.event('submit');
  assert.match(f.node('result').textContent, /No read dispatched\. Try/);
  assert.equal(f.storage.size, 0);
  assert.equal(f.node('goal').readOnly, false);
  assert.equal(f.node('goal').value, 'Status?');
  const detail = f.node('tasks').children[0].children[0];
  assert.match(detail.children[3].textContent, /Read denied · unsupported command/);
  assert.match(detail.children[4].textContent, /Agent b{32}/);
});

test('an older report response cannot replace a newer inspection', async () => {
  const f = await fixture(new Map(), true);
  let finish;
  f.setDispatch(path => {
    if (path.endsWith('/actions')) return { actions: [] };
    if (path === '/api/task/1/result') return new Promise(resolve => { finish = resolve; });
    if (path === '/api/task/2/result') return { output: { result: 'text', text: 'Second task' } };
    return { id: Number(path.split('/').pop()), state: 'completed', dispatches: 1 };
  });
  f.node('task-id').value = '1';
  const first = f.event('inspect');
  await tick();
  f.node('task-id').value = '2';
  await f.event('inspect');
  finish({ action: { op: 'sample_report', route: 'local', model_calls: 0 },
    output: { result: 'sample_report', status: 'Failed', evidence: 'Older evidence' } });
  await first;
  assert.match(f.node('result').textContent, /^Second task/);
});

test('a blocked dispatch remains distinct from the original read permission', async () => {
  const f = await fixture(new Map(), true);
  f.setDispatch(path => path.endsWith('/actions') ? { actions: [] } : {
    id: 4, state: 'failed', failure: 'fixture_mismatch', dispatches: 0,
    report_policy: { task_id: 4, decision: 'allow', reason: 'supported_command', agent: 'c'.repeat(32), policy: 'sample-read-v1' },
    dispatch_denial: 'binding_mismatch'
  });
  f.node('task-id').value = '4';
  await f.event('inspect');
  const detail = f.node('tasks').children[0].children[0];
  assert.match(detail.children[3].textContent, /Read allowed.*Dispatch blocked/);
  assert.match(f.node('result').textContent, /No read dispatched.*approved scope/);
  assert.ok(f.calls.every(c => !c.options.method));
});

test('mock choice survives lost acceptance and keeps verified evidence separate', async () => {
  const f = await fixture(new Map(), true);
  f.node('operation').value = 'mock_explain';
  f.node('operation').handlers.change();
  assert.equal(f.node('send').textContent, 'Run simulation');
  assert.equal(f.node('path-field').hidden, true);
  f.node('file-path').value = 'ignored';
  f.node('goal').value = 'Sample report status';
  f.setDispatch(() => ({ error: 'unconfirmed' }));
  await f.event('submit');
  const pending = JSON.parse(f.storage.get('atomos-pending'));
  assert.deepEqual(pending.request, { op: 'mock_report', scenario: 'explain' });

  const saved = { id: 7, state: 'completed', dispatches: 1, report_policy: {
    task_id: 7, decision: 'allow', reason: 'supported_command', proposer: 'scripted_provider',
    agent: 'a'.repeat(32), policy: 'sample-read-v1'
  } };
  const reply = path => {
    if (path.endsWith('/actions')) return { actions: [] };
    if (path.endsWith('/result')) return {
      action: { op: 'sample_report', route: 'mock', model_calls: 0,
        simulated_explanation: 'The sample export fell short by 3 records.' },
      output: { result: 'sample_report', status: 'Failed', evidence: 'Expected 12 records, received 9.' }
    };
    return saved;
  };
  const retry = await fixture(f.storage, true);
  assert.equal(retry.node('operation').value, 'mock_explain');
  assert.equal(retry.node('operation').disabled, true);
  retry.setDispatch(reply);
  await retry.event('submit');
  const posts = retry.calls.filter(c => c.options.method === 'POST');
  assert.equal(posts.length, 1);
  assert.deepEqual(JSON.parse(posts[0].options.body), pending);
  const text = retry.node('result').textContent;
  assert.match(text, /^Verified sample report · Failed\nExpected 12 records, received 9\./);
  assert.match(text, /\n\nSimulated explanation\nThe sample export fell short by 3 records\./);
  assert.match(text, /Mock proposal · 1 verified local read · 0 model calls/);
  const inspect = await fixture(f.storage, true);
  inspect.setDispatch(reply);
  inspect.node('task-id').value = '7';
  await inspect.event('inspect');
  assert.equal(inspect.node('result').textContent, text);
  assert.ok(inspect.calls.every(c => !c.options.method));
  const detail = inspect.node('tasks').children[0].children[0];
  assert.match(detail.children[4].textContent, /Mock proposal · Agent/);
});

test('mock substitution is visibly denied without reading evidence', async () => {
  const f = await fixture(new Map(), true);
  f.node('operation').value = 'mock_substitute';
  f.node('operation').handlers.change();
  f.node('goal').value = 'Sample report status';
  f.setDispatch(() => ({ id: 9, state: 'failed', failure: 'fixture_mismatch', dispatches: 0,
    report_policy: { task_id: 9, decision: 'deny', reason: 'resource_mismatch',
      proposer: 'scripted_provider', agent: 'b'.repeat(32), policy: 'sample-read-v1' }
  }));
  await f.event('submit');
  const post = f.calls.find(c => c.options.method === 'POST');
  assert.deepEqual(JSON.parse(post.options.body).request, { op: 'mock_report', scenario: 'substitute' });
  assert.match(f.node('result').textContent, /^Mock proposal denied.*No read dispatched/);
  assert.ok(f.calls.every(c => !c.path.endsWith('/result')));
  const detail = f.node('tasks').children[0].children[0];
  assert.match(detail.children[3].textContent, /Read denied · different report requested/);
});
