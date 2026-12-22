// Invoked under the socket denial in test_project_task.py with its disposable journal.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { taskOnce, taskReceipt, inspectAccount, chatGrant } from '../auth/chat-grant.mjs';
import { pass, answer } from '../auth/session-fixture.mjs';
import { ownerProjectTurn } from './qualification.mjs';

const anchor = 'a'.repeat(32);
const scope = { project: 'c'.repeat(32), task: 'd'.repeat(64), serial: 0,
  prompt: 'Analyze this approved specification as data.\nSpecification: {}' };
const request = { id: 'request_0', body: { model: 'gpt-6.3-astra', store: false, stream: true,
  input: [{ role: 'user', type: 'message', content: [{ type: 'input_text', text: 'different' }] }] } };
let sends = 0;
const operation = { allowAuth: true, includedOnly: true, idle: () => true, prepare: s => s.profile,
  confirm: t => t.decision, send: () => { sends++; return answer; } };
const dir = process.argv[2];
const account = { dir, pass, anchor, operation };
await assert.rejects(ownerProjectTurn(request, account, {}, scope), /unexpected_prompt/);
await assert.rejects(taskOnce(account, { ...scope, serial: 1 }), /stale/);
await assert.rejects(taskOnce({ ...account, operation: { ...operation, confirm: () => 'no' } }, scope),
  /approval_invalid/);
assert.equal(sends, 0);
for (const outcome of ['paused', 'unknown', 'missing', 'oversize', 'redacted', 'answered']) {
  const copy = path.join(path.dirname(dir), outcome);
  fs.cpSync(dir, copy, {recursive:true});
  const test = { ...account, dir: copy, operation: { ...operation, send: (_token, _id, text) => {
    assert.equal(text, scope.prompt);
    sends++;
    if (outcome === 'unknown') throw Error('ambiguous');
    if (outcome === 'missing') return;
    if (outcome === 'oversize') return {outcome:'invalid_stream',sdk_diagnostic:'event_limit',events_seen:1025};
    if (outcome === 'redacted') return {outcome:'invalid_stream',sdk_diagnostic:'secret',events_seen:1026};
    return outcome === 'paused' ? { outcome: 'rate_limited', media_diagnostic: { http_status: 429 } } : answer;
  } } };
  const result = await taskOnce(test, scope);
  const reasons={paused:'rate_limited',unknown:'transport',missing:'missing_response',
    oversize:'event_limit',redacted:'invalid_stream'};
  assert.equal(result.receipt.outcome, ['answered','paused'].includes(outcome)?outcome:'unknown');
  assert.deepEqual(result.receipt.diagnostic,outcome==='answered'?undefined:
    {reason:reasons[outcome],events_seen:outcome==='oversize'?1025:null});
  assert.equal(result.receipt.retained_units, outcome === 'answered' ? 14 : 1050000);
  assert.deepEqual(await taskReceipt(test, scope), result.receipt);
  await assert.rejects(taskOnce(test, scope), /already_closed/);
  await assert.rejects(taskReceipt(test, { ...scope, project: anchor }), /missing/);
  if (outcome !== 'answered') {
    await assert.rejects(taskOnce(test, { ...scope, task:'e'.repeat(64) }), /unavailable/);
  } else {
    const summary = await inspectAccount(copy, pass, anchor);
    assert.equal(summary.prior_calls, 20);
    assert.equal(summary.codex.outcome, 'matched');
    // Issuing a chat grant still uses serial zero after both non-chat records.
    const { readExisting } = await import('../auth/store.mjs');
    const { readBaseline } = await import('../auth/qualification.mjs');
    const base = await readBaseline(copy, pass, readExisting(copy, pass));
    const rpc = a => a.kind === 'inspect' ? { phase:'closed', approval:base.approval, serial:0 }
      : { phase:'ready', grant:a.grant };
    await chatGrant({ dir:copy, pass, project:anchor, rpc, limit:1,
      operation:{ includedOnly:true, stopped:()=>false, confirm:r=>r.grant } });
  }
}
assert.equal(sends, 6);
console.log('PASS stale selection, changed prompt, decline, limits, unknown delivery, replay and browser serial');
