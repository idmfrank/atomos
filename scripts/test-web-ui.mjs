import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import vm from 'node:vm';
import { webcrypto } from 'node:crypto';
const source = readFileSync(new URL('../apps/atomos-web/src/app.js', import.meta.url), 'utf8');
const tick = () => new Promise(resolve => setImmediate(resolve));
async function fixture(storage = new Map(), local = false, services = false) {
  const nodes = new Map(), calls = [], timers = [];
  const node = id => {
    if (!nodes.has(id)) nodes.set(id, { id, value: '', hidden: false, textContent: '', children: [], handlers: {},
      addEventListener(type, fn) { this.handlers[type] = fn; },
      append(...v) { this.children.push(...v); },
      replaceChildren(...v) { this.children = v; },
      querySelector() { return node(id + '-button'); } });
    return nodes.get(id);
  };
  let dispatch = path => path === '/api/session' ? { csrf: 'fixture-csrf', tools: local ? 'bounded files' : 'unavailable', scope:local ? 'a'.repeat(64) : null, services } : { events: [] };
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

test('registered service form retains exact action and scope on a lost response', async () => {
 const f=await fixture(new Map(),true,true);
 f.node('goal').value='service label';f.node('operation').value='service_restart';f.node('file-path').value='fixture';
 f.setDispatch(path=>path==='/api/tasks'?{error:'lost'}:{events:[]});
 await f.event('submit');
 const saved=JSON.parse(f.storage.get('atomos-pending'));
 assert.deepEqual(saved.request,{op:'service',service:'fixture',action:'restart'});
 assert.equal(saved.scope,'a'.repeat(64));
 const reload=await fixture(f.storage,true,true);
 assert.equal(reload.node('operation').value,'service_restart');
 reload.node('file-path').value='different';
 reload.setDispatch(()=>({id:9,state:'queued'}));await reload.event('submit');
 assert.equal(reload.calls.find(c=>c.path==='/api/tasks').options.body,JSON.stringify(saved));
});
test('unconfigured service form cannot grant administrative authority', async () => {
 const f=await fixture(new Map(),true,false);
 f.node('goal').value='service label';f.node('operation').value='service_start';f.node('file-path').value='fixture';
 await f.event('submit');
 assert.equal(f.storage.size,0);assert.ok(!f.calls.some(c=>c.path==='/api/tasks'));
 assert.equal(f.node('service-start').hidden,true);
});
