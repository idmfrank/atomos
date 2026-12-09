'use strict';
const el = id => document.getElementById(id);
let csrf = '', cursor = 0, polling = false, signedIn = false, pending = null;
const tasks = new Map();
let localMode = false, scopeToken = null, serviceMode = false;
try {
  const raw = sessionStorage.getItem('atomos-pending');
  if (raw && raw.length < 55000) {
    const v = JSON.parse(raw);
    if (typeof v.key === 'string' && /^[a-f0-9]{64}$/.test(v.key) &&
        typeof v.goal === 'string' && new TextEncoder().encode(v.goal).length <= 8192) pending = v;
  }
} catch (_) {}
function resultText(output, action = null) {
  if (!output) return 'No verified result is available yet.';
  if (output.result === 'service') return 'Service ' + output.state.service + ': ' + (output.state.active ? 'running' : output.state.status === 'failed' ? 'failed' : 'stopped') + '.\n' + output.action + ' outcome independently verified.';
  if (output.result === 'text') return output.text + '\n\nContent verified.';
  if (output.result === 'changed') {
    const verbs = {create:'Created file',mkdir:'Created folder',replace:'Updated file',move:'Moved file',trash:'Moved file to recovery',restore:'Restored file'};
    const name = action?.destination || action?.path || '';
    const description = action?.op === 'move' ? 'Moved ' + action.path + ' to ' + action.destination : (verbs[action?.op] || 'Verified action') + (name ? ' ' + name : '');
    return description + '.\nOutcome verified.' + (output.recovery ? '\nRecovery code: ' + output.recovery : '');
  }
  if (output.result === 'listing') return (output.entries.map(e => e.kind + ': ' + e.path + (e.kind === 'file' ? ' (' + e.bytes + ' bytes)' : '')).join('\n') || 'No matching files.') + (output.truncated ? '\nMore results exist. Narrow the request.' : '');
  if (output.result === 'inspection') {
    const gib = bytes => (bytes / (1024 ** 3)).toFixed(2) + ' GiB';
    return 'Available workspace storage: ' + gib(output.workspace_available_bytes) + '\nAvailable memory: ' + gib(output.memory_available_kib * 1024) + '\nCPU counters sampled; this is not an instantaneous utilization reading.';
  }
  return 'Verified task result.';
}
function localFields() {
  const op = el('operation').value;
  el('path-field').hidden = !localMode || op === 'inspect';
  el('text-field').hidden = !localMode || op !== 'create';
  el('file-path').required = localMode && (['read','create','mkdir'].includes(op) || op.startsWith('service_'));
  el('path-label').textContent = op.startsWith('service_') ? 'Registered service name' : 'Workspace path';
}
function message(text) { el('message').textContent = text; }
function pendingView() {
  el('goal').readOnly = !!pending;
  if (pending) el('goal').value = pending.goal;
  el('send').textContent = pending ? 'Retry same submission' : localMode ? 'Run local action' : 'Submit test task';
  el('local-fields').hidden = !localMode;
  for (const id of ['operation','file-path','file-text']) el(id).disabled = !!pending;
  if (pending?.request) { el('operation').value=pending.request.op === 'service' ? 'service_' + pending.request.action : pending.request.op; el('file-path').value=pending.request.path || pending.request.service || ''; el('file-text').value=pending.request.text || ''; }
  localFields();
  el('pending').textContent = pending ? 'Acceptance is pending. Retry uses the saved key to prevent duplicate work.' : localMode ? 'Choose an action. The label is not interpreted as a command.' : 'This is a synthetic task, not a natural-language command.';
}
async function api(path, options = {}) {
  const requestSession = csrf;
  const headers = { ...(options.body ? { 'Content-Type': 'application/json' } : {}), ...(csrf ? { 'X-AtomOS-CSRF': csrf } : {}) };
  const response = await fetch(path, { ...options, headers, credentials: 'same-origin', cache: 'no-store', signal: AbortSignal.timeout(12000) });
  const data = await response.json();
  if (!response.ok) {
    if (response.status === 401 && path !== '/api/login' && requestSession === csrf) showLogin();
    const e = new Error(data.error || 'request_failed'); e.status = response.status; throw e;
  }
  return data;
}
function showLogin() {
  signedIn = false; csrf = ''; tasks.clear(); cursor = 0;
  el('result').textContent = ''; el('tasks').replaceChildren(); el('workspace').hidden = true; el('login-panel').hidden = false; el('logout').hidden = true;
}
function showWorkspace(token, local = false, scope = null, services = false) {
  serviceMode = services;
  for (const op of ['inspect','start','stop','restart']) el('service-' + op).hidden = !services;
  scopeToken = scope;
  localMode = local;
  el("mode-title").textContent = local ? (services ? "Local file and service actions" : "Local workspace actions") : "Synthetic execution mode";
  el("mode-description").textContent = local ? "File actions run inside the registered workspace. There is no natural-language planner, model or external connection." : "Each submission runs one test counter action. Goals are labels only.";
  if (services) el("mode-description").textContent += " Registered local services support inspect, start, stop and restart.";
  el("execution-mode").textContent = local ? (services ? "Local files and services" : "Bounded local files") : "Synthetic fixture";
  csrf = token; signedIn = true; cursor = 0; tasks.clear(); render();
  el('login-panel').hidden = true; el('workspace').hidden = false; el('logout').hidden = false;
  pendingView(); message(local ? 'Signed in. Bounded workspace actions are available.' : 'Signed in. Synthetic execution only.'); poll();
}
function render() {
  const target = el('tasks'); target.replaceChildren();
  const rows = [...tasks.values()].sort((a, b) => b.id - a.id).slice(0, 100);
  if (!rows.length) { const p = document.createElement('p'); p.className = 'empty'; p.textContent = 'Your task activity will appear here.'; target.append(p); }
  for (const task of rows) {
    const row = document.createElement('div'); row.className = 'task';
    const detail = document.createElement('div');
    const title = document.createElement('strong'); title.textContent = 'Task #' + task.id;
    const state = document.createElement('span'); state.className = 'state'; state.textContent = task.state;
    const sub = document.createElement('p');
    sub.textContent = task.dispatches === undefined ? 'Saved synthetic task · inspect for details' : task.dispatches + (localMode ? ' local dispatch(es)' : ' synthetic dispatch(es)') + (task.failure ? ' · ' + task.failure : '') + (task.state === 'completed' ? (localMode ? ' · Selected action independently verified.' : ' · Fixture verified; goal was not interpreted.') : '');
    detail.append(title, state, sub);
    if (task.actions) for (const action of task.actions) {
      const a = document.createElement('p');
      a.textContent = 'Action #' + action.id + ' · ' + action.state + ' · recorded result: ' + (action.effect_present ? 'yes' : 'no') + ' · verification: ' + (action.passed === null ? 'not recorded' : action.passed ? 'passed' : 'failed') + (action.outcome_uncertain ? ' · partial effects may remain; inspect before new work' : '');
      detail.append(a);
    } const controls = document.createElement('div'); controls.className = 'controls';
    for (const [label, action] of [['Inspect', 'inspect'], ['Cancel', 'cancel'], ['Resume', 'resume']]) {
      if (action === 'resume' && task.state !== 'interrupted') continue;
      if (action === 'cancel' && ['completed', 'cancelled', 'failed'].includes(task.state)) continue;
      const b = document.createElement('button'); b.textContent = label;
      b.addEventListener('click', async () => {
        b.disabled = true;
        try {
          const t = action === 'inspect' ? await api('/api/task/' + task.id) :
            await api('/api/task/' + task.id + '/' + action, { method: 'POST', body: '{}' });
          if (action === 'inspect') { t.actions = (await api('/api/task/' + task.id + '/actions')).actions;
            if (localMode && t.state === 'completed') { const result = await api('/api/task/' + task.id + '/result'); el('result').textContent = resultText(result.output, result.action); }
          }
          put(t); render(); message(action === 'cancel' ? 'Cancellation saved. Completed effects are preserved.' : 'Task state refreshed.');
        } catch (e) { message('Request not confirmed: ' + e.message + '. Inspect saved state before retrying.'); }
        finally { b.disabled = false; }
      });
      controls.append(b);
    }
    row.append(detail, controls); target.append(row);
  }
}
function put(task) {
  tasks.set(task.id, { ...tasks.get(task.id), ...task });
  if (tasks.size > 100) tasks.delete(Math.min(...tasks.keys()));
}
async function poll() {
  if (!signedIn || polling || document.hidden) return;
  polling = true; const session = csrf;
  try {
    const data = await api('/api/events?after=' + cursor);
    if (signedIn && csrf === session) {
      for (const event of data.events) { put(event); cursor = event.cursor; }
      render(); el('connection').textContent = 'CONNECTED';
    }
  } catch (e) {
    el('connection').textContent = 'RECONNECTING';
    if (e.status === 400) { cursor = 0; tasks.clear(); }
    if (signedIn) message('Connection interrupted. Saved tasks continue; reconnect only reads activity.');
  } finally {
    polling = false;
    if (signedIn) setTimeout(poll, 2000);
  }
}
el('operation').addEventListener('change', localFields);
el('login').addEventListener('submit', async e => {
  e.preventDefault(); const button = el('login').querySelector('button'); button.disabled = true;
  let body = JSON.stringify({ username: el('username').value, password: el('password').value });
  el('password').value = '';
  try { const session = await api('/api/login', { method: 'POST', body }); const mode = await api('/api/session'); showWorkspace(session.csrf, mode.tools === 'bounded files', mode.scope, mode.services); }
  catch (_) { message('Sign-in failed or temporarily limited. Check your account and try again later.'); }
  finally { body = ''; button.disabled = false; }
});
el('submit').addEventListener('submit', async e => {
  e.preventDefault(); el('send').disabled = true;
  try {
    if (!pending) {
      const goal = el('goal').value;
      if (!goal.trim() || new TextEncoder().encode(goal).length > 8192) throw new Error('Use a nonempty label up to 8 KiB.');
      const key = [...crypto.getRandomValues(new Uint8Array(32))].map(b => b.toString(16).padStart(2, '0')).join('');
      const candidate = { key, goal };
      if (localMode) {
        const op = el('operation').value;
        candidate.scope = scopeToken;
        candidate.request = op === 'inspect' ? {op} : {op, path:el('file-path').value || (op === 'list' ? '.' : '')};
        if (op.startsWith('service_')) {
          if (!serviceMode) throw new Error('Service administration is unavailable.');
          candidate.request = {op:'service',service:el('file-path').value,action:op.slice(8)};
        }
        if (op === 'create') candidate.request.text = el('file-text').value;
        if (new TextEncoder().encode(JSON.stringify(candidate)).length > 53248) throw new Error('The form is too large. Shorten the label or contents.');
      }
      sessionStorage.setItem('atomos-pending', JSON.stringify(candidate));
      pending = candidate; pendingView();
    }
    const task = await api('/api/tasks', { method: 'POST', body: JSON.stringify(pending) });
    sessionStorage.removeItem('atomos-pending'); pending = null; el('goal').value = '';
    put(task); render(); pendingView(); message('Task #' + task.id + ' accepted and saved.');
  } catch (e) { message(pending ? 'Acceptance not confirmed: ' + e.message + '. Retry the same saved submission.' : e.message); }
  finally { el('send').disabled = false; }
});
el('inspect').addEventListener('submit', async e => {
  e.preventDefault(); const id = el('task-id').value;
  if (!/^[1-9][0-9]{0,14}$/.test(id)) return;
  try { const t = await api('/api/task/' + id); t.actions = (await api('/api/task/' + id + '/actions')).actions; put(t); render(); message('Saved task state loaded.'); }
  catch (e) { message('Unable to inspect task: ' + e.message); }
});
el('logout').addEventListener('click', async () => {
  try { await api('/api/logout', { method: 'POST', body: '{}' }); showLogin(); message('Signed out. Accepted work continues.'); }
  catch (_) { message('Sign-out not confirmed. Try again; the session also expires after 15 minutes.'); }
});
document.addEventListener('visibilitychange', () => { if (!document.hidden) poll(); });
pendingView();
api('/api/session').then(s => showWorkspace(s.csrf, s.tools === 'bounded files', s.scope, s.services)).catch(() => { showLogin(); message('Sign in with the configured owner Linux account.'); });
