import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import {checkPlanModel} from './atomos-auth.mjs';
import {DISCOVERY,ENDPOINTS,MODEL_CATALOG,SCOPES} from './protocol.mjs';
import {installReturning, withStore} from './store.mjs';
import {qualify, diagnoseMedia, streamCheck, planCheck, evidenceCheck} from './qualification.mjs';

const pass = Buffer.from('disposable test passphrase only');
const approve = r => r.approval_sha256;
const legacy = {outcome:'media', reference_sha256:null};
const rejected = {...legacy,media_diagnostic:{http_status:200,content_type:'absent',
  content_encoding:'absent',request_id:'absent'}};
const success = {outcome:'matched',reference_sha256:'b'.repeat(64),
  usage:{input:35,output:12,cached:10,reasoning:4}};

// Build the costly encrypted history once. Each case gets an isolated copy.
const parent = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(),'atomos-stream-')));
const dir = path.join(parent,'seed');
test.after(() => fs.rmSync(parent,{recursive:true,force:true}));
test.before(async () => {
  installReturning(dir,pass,'oaiapp_fixture','fixture',{records:3,retained_planning_units:3072,
    provider_usage:'unknown',chain_sha256:'a'.repeat(64)});
  const now = Math.floor(Date.now()/1000);
  await withStore(dir,pass,s => s.save({...s.profile,status:'active',access_token:'fixture-access',
    refresh_token:'fixture-refresh',id_token:'fixture-id',nonce:'fixture',scopes:SCOPES,
    saved_at:now,expires_at:now+3600}));
  await qualify(dir,pass,{confirm:approve,send:() => legacy});
  await diagnoseMedia(dir,pass,{confirm:approve,send:() => rejected});
});

function fixture(name) {
  const copy = path.join(parent,name);
  fs.cpSync(dir,copy,{recursive:true,errorOnExist:true,force:false});
  return copy;
}

const prepare = store => store.profile;
const reply = {...success,reference_sha256:null,response_id_sha256:'c'.repeat(64),
  supplemental_events:1};
async function closedStreams(name) {
  const d=fixture(name);
  const invalid={outcome:'invalid_stream',media_diagnostic:{...rejected.media_diagnostic,
    inspection:'invalid_stream'}};
  for (const decoder_diagnostic of [undefined,{reason:'unsupported',body_hint:'sse_like',
      stage:'part',event_class:'other',item_class:'none',validated_events:5}]) {
    await streamCheck(d,pass,{limit:2,confirm:approve,send:()=>({...invalid,decoder_diagnostic})});
  }
  return d;
}

test('new plan decision needs both closed stream receipts and separate consent',async t=>{
  let calls=0;
  const op={prepare,confirm:approve,send:()=>{calls++;return reply;}};
  await assert.rejects(planCheck(fixture('none'),pass,op),/first_stream_receipt_required/);
  const d=await closedStreams('completed');
  const files=fs.readdirSync(d);
  const originals=()=>files.map(n=>fs.readFileSync(path.join(d,n)));
  const before=originals();
  const run=operation=>planCheck(d,pass,operation);
  let time=Date.now();
  t.mock.method(Date,'now',()=>time);
  const initial=await run();
  assert.equal(initial.state,'unused');
  assert.equal(initial.prior_records,7);
  assert.equal(initial.prior_retained_units,4203072);
  const declined=await run({...op,confirm:r=>{
    assert.equal(r.authorized_requests,0);
    assert.equal(r.limits.aggregate_calls,8);
    assert.equal(r.limits.aggregate_planning_units,5253072);
    assert.equal(r.model_listed,true);
    assert.equal(r.proposal.max_requests,1);
    return 'CHECK';
  }});
  assert.equal(declined.state,'not_approved');
  await assert.rejects(run(op),/review_in_progress/);
  assert.equal(calls,0);
  time+=121000;
  const done=await run({...op,send:async (token,id)=>{
    assert.equal(token,'fixture-access');
    assert.equal(id.length,36);
    assert.ok(fs.existsSync(path.join(d,'qualification-plan-intent.json')));
    await assert.rejects(run(op),/EEXIST|busy/);
    calls++;
    return {...reply,secret:'redact'};
  }});
  assert.equal(done.completion_confirmed,true);
  assert.equal(done.verified,false);
  assert.equal(done.reference_sha256,null);
  assert.equal(done.response_id_sha256,'c'.repeat(64));
  assert.equal(done.retained_units,47);
  assert.doesNotMatch(JSON.stringify(done),/fixture|redact/);
  const status=await run();
  assert.equal(status.completion_confirmed,true);
  assert.equal(status.state,'closed');
  await assert.rejects(run({...op,prepare:assert.fail}),/plan_closed_check_status/);
  assert.equal((await streamCheck(d,pass)).state,'closed');
  assert.deepEqual(before,originals());
  fs.unlinkSync(path.join(d,'qualification-plan-receipt.json'));
  assert.equal((await run()).state,'interrupted');
  await assert.rejects(run(op),/plan_closed_check_status/);
  assert.equal(calls,1);
});

test('catalog refusal, changed history, unknown usage and rate limits never trigger another send',async()=>{
  const d=await closedStreams('negative');
  let calls=0;
  const op={prepare,confirm:approve,send:()=>{calls++;return reply;}};
  await assert.rejects(planCheck(d,pass,{...op,prepare(){throw Error('model_not_listed');}}),/model_not_listed/);
  const altered=path.join(parent,'altered');
  fs.cpSync(d,altered,{recursive:true});
  await assert.rejects(planCheck(altered,pass,{...op,confirm(r){
    fs.unlinkSync(path.join(altered,'qualification-stream-1-review.json'));
    return approve(r);
  }}),/journal_conflict/);
  assert.equal(calls,0);
  for (const outcome of ['rate_limited','transport','overrun','missing_id']) {
    const copy=path.join(parent,outcome);
    fs.cpSync(d,copy,{recursive:true});
    const saved=await planCheck(copy,pass,{...op,send(){
      if(outcome==='transport')throw Error('private');
      if(outcome==='overrun')return {...reply,usage:{...reply.usage,output:128001}};
      if(outcome==='missing_id')return {...reply,response_id_sha256:null};
      return {outcome};
    }});
    assert.equal(saved.completion_confirmed,false);
    if(outcome==='transport'||outcome==='rate_limited')assert.equal(saved.retained_units,1050000);
    assert.equal((await planCheck(copy,pass)).state,'closed');
    await assert.rejects(planCheck(copy,pass,op),/plan_closed_check_status/);
  }
  assert.equal(calls,0);
});

test('renew once if needed, then check the exact slug with the new grant before review',async t=>{
  const d=fixture('catalog');
  const urls=[];
  t.mock.method(globalThis,'fetch',async(url,options)=>{
    urls.push(url);
    assert.equal(options.redirect,'error');
    if(url===DISCOVERY)return Response.json({...ENDPOINTS,code_challenge_methods_supported:['S256'],
      id_token_signing_alg_values_supported:['RS256'],token_endpoint_auth_methods_supported:['none']});
    if(url===ENDPOINTS.token_endpoint)return Response.json({token_type:'bearer',access_token:'next',
      refresh_token:'rotated',expires_in:3600});
    assert.equal(url,MODEL_CATALOG);
    assert.equal(options.method,'GET');
    assert.equal(options.headers.authorization,'Bearer next');
    return Response.json({models:[{slug:'listed',display_name:'Listed',visibility:'list'}]});
  });
  await withStore(d,pass,async store=>{
    store.save({...store.profile,expires_at:Math.floor(Date.now()/1000)+10});
    await checkPlanModel(store,'listed');
    await assert.rejects(checkPlanModel(store,'other'),/model_not_listed/);
    assert.equal(store.profile.continuity.records,3);
  });
  assert.deepEqual(urls,[DISCOVERY,ENDPOINTS.token_endpoint,MODEL_CATALOG,MODEL_CATALOG]);
});

const thirdRejection={outcome:'invalid_stream',media_diagnostic:{...rejected.media_diagnostic,
  inspection:'invalid_stream'},decoder_diagnostic:{reason:'unsupported',body_hint:'sse_like',
  stage:'in_progress',event_class:'other',item_class:'none',validated_events:2}};

test('independent observation has its own approval, hold and single encrypted receipt',async t=>{
  const d=await closedStreams('observed');
  const run=op=>evidenceCheck(d,pass,op);
  let calls=0;
  const op={prepare,confirm:approve,send:()=>{
    calls++;
    assert.ok(fs.existsSync(path.join(d,'qualification-evidence-intent.json')));
    return {...thirdRejection,observation:{usage:success.usage,opaque_events:2,
      response_id_sha256:reply.response_id_sha256,secret:'hidden'}};
  }};
  await assert.rejects(run(op),/closed_plan_rejection_required/);
  await planCheck(d,pass,{prepare,confirm:approve,send:()=>thirdRejection});
  const names=fs.readdirSync(d);
  const before=()=>names.map(name=>fs.readFileSync(path.join(d,name)));
  const saved=before();
  let now=Date.now();
  t.mock.method(Date,'now',()=>now);
  const initial=await run();
  assert.equal(initial.state,'unused');
  assert.equal(initial.previous.completion_confirmed,false);
  assert.equal(initial.prior_records,8);
  assert.equal(initial.prior_retained_units,5253072);
  assert.equal((await run({...op,confirm:r=>{
    assert.equal(r.limits.aggregate_calls,9);
    assert.equal(r.limits.aggregate_planning_units,6303072);
    assert.equal(r.authorized_requests,0);
    assert.equal(r.purpose,'terminal_evidence');
    return 'PLAN';
  }})).state,'not_approved');
  assert.equal(calls,0);
  now+=121000;
  const done=await run(op);
  assert.equal(done.terminal_confirmed,true);
  assert.equal(done.completion_confirmed,false);
  assert.equal(done.verified,false);
  assert.equal(done.outcome,'invalid_stream');
  assert.equal(done.retained_units,1050000);
  assert.equal(done.usage_status,'unknown');
  assert.equal(done.observation.opaque_events,2);
  assert.doesNotMatch(JSON.stringify(done),/hidden/);
  assert.deepEqual(before(),saved);
  assert.equal((await run()).terminal_confirmed,true);
  await assert.rejects(run({...op,prepare:assert.fail}),/evidence_closed_check_status/);
  assert.equal((await planCheck(d,pass)).state,'closed');
  fs.unlinkSync(path.join(d,'qualification-evidence-receipt.json'));
  assert.equal((await run()).state,'interrupted');
  await assert.rejects(run(op),/evidence_closed_check_status/);
  assert.equal(calls,1);
});
