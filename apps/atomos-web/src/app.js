'use strict';
const el = id => document.getElementById(id);
let csrf = '', cursor = 0, polling = false, signedIn = false, pending = null;
const tasks = new Map();
let localMode = false, scopeToken = null;
let reportId = null, selection = 0;
try {
  const raw = sessionStorage.getItem('atomos-pending');
  if (raw && raw.length < 55000) {
    const v = JSON.parse(raw);
    if (typeof v.key === 'string' && /^[a-f0-9]{64}$/.test(v.key) &&
        typeof v.goal === 'string' && new TextEncoder().encode(v.goal).length <= 8192) pending = v;
  }
} catch (_) {}
function resultText(output, action, dispatches) {
  if (!output) return 'No verified result is available yet.';
  if (output.result === 'sample_report' && action?.op === 'sample_report' && action.route === 'mock' && dispatches === 1) {
    return 'Verified sample report · ' + output.status + '\n' + output.evidence +
      '\n\nSimulated explanation\n' + action.simulated_explanation +
      '\n\nMock proposal · 1 verified local read · ' + action.model_calls + ' model calls';
  }
  if (output.result === 'sample_report' && action?.op === 'sample_report' && action.route === 'local' && dispatches === 1) {
    return 'Sample report · ' + output.status + '\n' + output.evidence +
      '\n\nLocal · 1 verified read · ' + action.model_calls + ' model calls';
  }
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
  const mock = op === 'mock_explain' || op === 'mock_substitute';
  const report = localMode && (op === 'sample_report' || mock);
  el('path-field').hidden = !localMode || report || op === 'inspect';
  el('goal').placeholder = report ? 'Show the status in the sample report.' : 'Add a short task label…';
  if (!pending) {
    el('send').textContent = localMode ? 'Run workspace action' : 'Submit test task';
    if (report && mock) {
      el('send').textContent = 'Run simulation';
      el('pending').textContent = 'Type “Sample report status”. ' + (op === 'mock_explain'
        ? 'A scripted provider will propose one local read. No model calls.'
        : 'A scripted provider will propose a different report. The policy should reject it.');
    } else if (report) {
      el('send').textContent = 'Check report';
      el('pending').textContent = 'Type “Sample report status” to check the registered sample. Read only, no model calls.';
    } else {
      el('pending').textContent = localMode ? 'Choose an action and add a label.' : 'This test runs a synthetic counter. The goal is a label.';
    }
  }
  el('text-field').hidden = !localMode || op !== 'create';
  el('file-path').required = localMode && ['read','create','mkdir'].includes(op);
}
function message(text) { el('message').textContent = text; }
function pendingView() {
  el('goal').readOnly = !!pending;
  if (pending) el('goal').value = pending.goal;
  if (pending) {
    el('send').textContent = 'Retry same submission';
    el('pending').textContent = 'Acceptance is pending. Retry uses the saved key to prevent duplicate work.';
  }
  el('local-fields').hidden = !localMode;
  for (const id of ['operation','file-path','file-text']) el(id).disabled = !!pending;
  if (pending?.request) {
    const req = pending.request;
    el('operation').value = req.op === 'mock_report' ? 'mock_' + req.scenario : req.op;
    el('file-path').value = req.path || '';
    el('file-text').value = req.text || '';
  }
  localFields();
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
  signedIn = false; csrf = ''; tasks.clear(); cursor = 0; reportId = null; selection++;
  el('result').textContent = ''; el('tasks').replaceChildren(); el('workspace').hidden = true; el('login-panel').hidden = false; el('logout').hidden = true;
}
function showWorkspace(token, local = false, scope = null) {
  scopeToken = scope;
  localMode = local;
  el("mode-title").textContent = local ? "Local workspace actions" : "Synthetic execution mode";
  el("mode-description").textContent = local ? "Check the sample report with a supported command, or select a file action to run in the registered workspace." : "Each submission runs one test counter action. Goals are labels only.";
  el("execution-mode").textContent = local ? "Bounded local files" : "Synthetic fixture";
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
    sub.textContent = task.dispatches === undefined ? (localMode ? 'Saved local task · inspect for details' : 'Saved synthetic task · inspect for details') : task.dispatches + (localMode ? ' local dispatch(es)' : ' synthetic dispatch(es)') + (task.failure ? ' · ' + task.failure : '') + (task.state === 'completed' ? (localMode ? ' · Selected action independently verified.' : ' · Fixture verified; goal was not interpreted.') : '');
    detail.append(title, state, sub);
    const policy = task.report_policy;
    if (localMode && policy && policy.task_id === task.id) {
      const decision = document.createElement('p');
      const verdict = policy.decision === 'allow' ? 'Read allowed' : 'Read denied';
      const reason = {
        supported_command: 'supported command', unsupported_command: 'unsupported command',
        resource_mismatch: 'different report requested', invalid_proposal: 'invalid proposal'
      }[policy.reason] || 'review policy';
      decision.textContent = verdict + ' · ' + reason + ' · ' + policy.policy +
        (task.dispatch_denial ? ' · Dispatch blocked by a changed binding' : '');
      const attribution = document.createElement('p');
      attribution.textContent = (policy.proposer === 'scripted_provider'
        ? 'Mock proposal · Agent ' : 'Requested by owner · Agent ') + policy.agent;
      detail.append(decision, attribution);
    }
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
        const view = action === 'inspect' ? ++selection : selection;
        if (action === 'inspect') reportId = null;
        try {
          const t = action === 'inspect' ? await api('/api/task/' + task.id) :
            await api('/api/task/' + task.id + '/' + action, { method: 'POST', body: '{}' });
          if (action === 'inspect') { t.actions = (await api('/api/task/' + task.id + '/actions')).actions;
            if (localMode && view === selection) await showResult(t);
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
async function showResult(task) {
  const view = selection;
  const session = csrf;
  const result = el('result');
  if (task.state === 'completed') {
    const saved = await api('/api/task/' + task.id + '/result');
    if (signedIn && csrf === session && view === selection) result.textContent = resultText(saved.output, saved.action, task.dispatches);
  } else if (task.dispatch_denial === 'binding_mismatch') {
    result.textContent = 'No read dispatched. The task no longer matches its approved scope. Review the policy before submitting again.';
  } else if (task.report_policy?.reason === 'resource_mismatch') {
    result.textContent = 'Mock proposal denied. Only the sample report is permitted. No read dispatched.';
  } else if (task.report_policy?.reason === 'invalid_proposal') {
    result.textContent = 'Invalid mock proposal. No read dispatched.';
  } else if (task.failure === 'fixture_mismatch') {
    result.textContent = task.dispatches === 0
      ? 'No read dispatched. Try “Show the status in the sample report.”'
      : 'Report refused. Check that the registered sample is present and unchanged.';
  } else {
    result.textContent = 'Task #' + task.id + ' · ' + task.state + '. No verified result available.';
  }
}
async function displayReport() {
  const task = tasks.get(reportId);
  if (!task || !['completed', 'failed', 'interrupted', 'cancelled'].includes(task.state)) return;
  const id = task.id;
  const saved = await api('/api/task/' + id);
  if (reportId !== id) return;
  put(saved); render();
  await showResult(saved);
  if (reportId === id) reportId = null;
}
async function poll() {
  if (!signedIn || polling || document.hidden) return;
  polling = true; const session = csrf;
  try {
    const data = await api('/api/events?after=' + cursor);
    if (signedIn && csrf === session) {
      for (const event of data.events) { put(event); cursor = event.cursor; }
      render(); el('connection').textContent = 'CONNECTED';
      await displayReport();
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
  try { const session = await api('/api/login', { method: 'POST', body }); const mode = await api('/api/session'); showWorkspace(session.csrf, mode.tools === 'bounded files', mode.scope); }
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
        if (op === 'mock_explain' || op === 'mock_substitute') {
          candidate.request = { op: 'mock_report', scenario: op.slice(5) };
        } else {
          candidate.request = ['inspect', 'sample_report'].includes(op) ? {op} : {op, path:el('file-path').value || (op === 'list' ? '.' : '')};
        }
        if (op === 'create') candidate.request.text = el('file-text').value;
        if (new TextEncoder().encode(JSON.stringify(candidate)).length > 53248) throw new Error('The form is too large. Shorten the label or contents.');
      }
      sessionStorage.setItem('atomos-pending', JSON.stringify(candidate));
      pending = candidate; pendingView();
    }
    const task = await api('/api/tasks', { method: 'POST', body: JSON.stringify(pending) });
    const report = ['sample_report', 'mock_report'].includes(pending.request?.op);
    sessionStorage.removeItem('atomos-pending'); pending = null;
    if (!report || task.state !== 'failed') el('goal').value = '';
    selection++;
    reportId = report ? task.id : null;
    el('result').textContent = '';
    put(task); render(); pendingView();
    if (report && task.state === 'failed') {
      message('Task #' + task.id + ' declined. Review the saved policy decision.');
    } else {
      message('Task #' + task.id + ' accepted and saved.');
    }
    if (report) await displayReport();
  } catch (e) { message(pending ? 'Acceptance not confirmed: ' + e.message + '. Retry the same saved submission.' : e.message); }
  finally { el('send').disabled = false; }
});
el('inspect').addEventListener('submit', async e => {
  e.preventDefault(); const id = el('task-id').value;
  if (!/^[1-9][0-9]{0,14}$/.test(id)) return;
  try {
    const view = ++selection;
    reportId = null;
    const t = await api('/api/task/' + id);
    t.actions = (await api('/api/task/' + id + '/actions')).actions;
    if (localMode && view === selection) await showResult(t);
    put(t); render(); message('Saved task state loaded.');
  }
  catch (e) { message('Unable to inspect task: ' + e.message); }
});
el('logout').addEventListener('click', async () => {
  try { await api('/api/logout', { method: 'POST', body: '{}' }); showLogin(); message('Signed out. Accepted work continues.'); }
  catch (_) { message('Sign-out not confirmed. Try again; the session also expires after 15 minutes.'); }
});
document.addEventListener('visibilitychange', () => { if (!document.hidden) poll(); });
pendingView();
api('/api/session').then(s => showWorkspace(s.csrf, s.tools === 'bounded files', s.scope)).catch(() => { showLogin(); message('Sign in with the configured owner Linux account.'); });
