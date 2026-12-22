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

// Read back an unconfirmed send from disk. No browser session, provider or
// credential renewal participates in acknowledging it.
const {taskRecovery}=await import('../auth/chat-grant.mjs');
const copyFor=name=>({...account,dir:path.join(path.dirname(dir),name)});
const pending=copyFor('unknown');
const fresh={...scope,task:'e'.repeat(64)};
const receipt=await taskReceipt(pending,scope);
const journal=path.join(pending.dir,'qualification-session.json');
const before=fs.readFileSync(journal);
const status=await taskRecovery(pending,scope);
assert.equal(status.state,'closed');
assert.equal(status.recovery,'pending');
assert.equal(status.authorized_requests,0);
assert.equal(status.prior_calls,20);
assert.equal(status.retained_units,1_050_000);
assert.equal(status.usage,null);
const owner={idle:()=>true,confirm:r=>r.decision};
for (const name of ['paused','answered'])
  await assert.rejects(taskRecovery(copyFor(name),scope,owner),/not_unknown_task/);
for (const change of [{project:anchor},{serial:1},{prompt:scope.prompt+'x'}])
  await assert.rejects(taskRecovery(pending,{...scope,...change},owner),/missing_task_receipt/);
await assert.rejects(taskRecovery(pending,scope,{...owner,idle:()=>false}),/unavailable/);
let old;
await assert.rejects(taskRecovery(pending,scope,{...owner,confirm:r=>{old=r.decision;return '';}}),/not_approved/);
await assert.rejects(taskRecovery(pending,scope,{...owner,confirm:()=>old}),/not_approved/);
let idle=true;
await assert.rejects(taskRecovery(pending,scope,{idle:()=>idle,confirm:r=>{
  idle=false;return r.decision;
}}),/not_approved/);
const clock=Date.now;
try {
  await assert.rejects(taskRecovery(pending,scope,{...owner,confirm:r=>{
    Date.now=()=>clock()+121000;
    return r.decision;
  }}),/not_approved/);
} finally {Date.now=clock;}
assert.deepEqual(fs.readFileSync(journal),before);
const saved=await taskRecovery(pending,scope,{...owner,confirm:async r=>{
  assert.equal(r.prior_retained_units,status.prior_retained_units);
  assert.equal(r.authorized_requests,0);
  assert.equal(r.live_inference_enabled,false);
  assert.equal(r.outcome,'unknown');
  assert.equal(r.project,scope.project);
  assert.equal(r.task,scope.task);
  assert.ok(!JSON.stringify(r).includes(scope.prompt));
  await assert.rejects(taskRecovery(pending,scope,owner),{code:'EEXIST'});
  return r.decision;
}});
assert.deepEqual(saved,{...status,recovery:'acknowledged'});
assert.deepEqual(await taskRecovery(pending,scope),saved);
assert.deepEqual(await taskReceipt(pending,scope),receipt);
assert.notDeepEqual(fs.readFileSync(journal),before);
await assert.rejects(taskRecovery(pending,scope,owner),/unavailable/);
await assert.rejects(taskOnce(pending,scope),/already_closed/);
await assert.rejects(taskOnce(pending,{...fresh,project:anchor}),/unavailable/);
await assert.rejects(taskOnce({...pending,operation:{...operation,confirm:()=>old}},fresh),/approval_invalid/);
assert.equal(sends,6);
const repeated=copyFor('second-unknown');
fs.cpSync(pending.dir,repeated.dir,{recursive:true});
const sendFresh=(a,response)=>taskOnce({...a,operation:{...operation,
  confirm:r=>{
    assert.equal(r.prior_calls,20);
    assert.equal(r.prior_retained_units,status.prior_retained_units);
    assert.equal(r.aggregate_planning_units,status.prior_retained_units+1_050_000);
    assert.equal(r.max_requests,1);
    assert.equal(r.task,fresh.task);
    return r.decision;
  },
  send:()=>{sends++;return response;}
}},fresh);
assert.equal((await sendFresh(repeated,null)).receipt.outcome,'unknown');
await assert.rejects(taskOnce(repeated,{...fresh,task:'f'.repeat(64)}),/unavailable/);
assert.equal((await taskRecovery(repeated,fresh)).recovery,'pending');
assert.equal((await taskRecovery(repeated,fresh,owner)).prior_retained_units,status.prior_retained_units+1_050_000);
assert.equal((await sendFresh(pending,answer)).receipt.outcome,'answered');
assert.equal((await inspectAccount(pending.dir,pass,anchor)).prior_retained_units,status.prior_retained_units+14);
assert.deepEqual(await taskReceipt(pending,scope),receipt);
await assert.rejects(taskOnce(pending,scope),/already_closed/);
await assert.rejects(taskOnce(pending,fresh),/already_closed/);
assert.equal(sends,8);
console.log('PASS unknown project usage retained, acknowledgment, separate decision, repeated interruption and no replay');

// Legacy planning attempts used another disclosure format and had no diagnostic.
// Only the disposable fixture is rewritten. Live send validation stays narrow.
const {openRead,readExisting,saveChatLedger}=await import('../auth/store.mjs');
const {seal,unseal}=await import('../auth/vault.mjs');
const {sessionProposal}=await import('../auth/proposal.mjs');
const legacy=copyFor('missing');
const label=readExisting(legacy.dir,pass).profile.host+'/project-session-v1';
const history=unseal(openRead(path.join(legacy.dir,'qualification-session.json')),pass,label);
const last=history.records.at(-1);
const plan={...scope,prompt:'Plan only. Create a local expense tracker.'};
last.body_sha256=sessionProposal(plan.prompt,[]).body_sha256;
delete last.diagnostic;
saveChatLedger(legacy.dir,seal(history,pass,label));
await assert.rejects(taskOnce(legacy,plan),/invalid_task_scope/);
assert.equal((await taskRecovery(legacy,plan)).recovery,'pending');
