// Only temporary accounts and synthetic protocol results. No transport or live grant.
import assert from 'node:assert/strict';
import test from 'node:test';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import * as q from './qualification.mjs';
import {installReturning,withStore} from './store.mjs';
import {SCOPES} from './protocol.mjs';
import {chatGrant} from './chat-grant.mjs';
import {sessionProposal} from './proposal.mjs';

const pass=Buffer.from('disposable sdk policy passphrase');
const project='e'.repeat(32);
const token='disposable-access';
const answer={outcome:'answered',answer:{text:'Sample'},response_id_sha256:'b'.repeat(64),
  supplemental_events:0,usage:{input:12,output:2,cached:0,reasoning:0}};

async function fixture(dir) {
  installReturning(dir,pass,'oaiapp_fixture','fixture',{records:3,retained_planning_units:3072,
    provider_usage:'unknown',chain_sha256:'a'.repeat(64)});
  const created=Math.floor(Date.now()/1000);
  await withStore(dir,pass,s=>s.save({...s.profile,status:'active',access_token:token,
    refresh_token:'private_detail',id_token:'fixture-id',nonce:'fixture',scopes:SCOPES,
    saved_at:created,expires_at:created+3600}));
  const prepare=s=>s.profile;
  const approve=r=>r.approval_sha256;
  const prior=send=>({prepare,confirm:approve,send,limit:2});
  const media={http_status:200,content_type:'absent',content_encoding:'absent',request_id:'absent'};
  const invalid={outcome:'invalid_stream',media_diagnostic:{...media,inspection:'invalid_stream'}};
  const detail={reason:'unsupported',body_hint:'sse_like',stage:'part',event_class:'other',
    item_class:'none',validated_events:5};
  await q.qualify(dir,pass,prior(()=>({outcome:'media'})));
  await q.diagnoseMedia(dir,pass,prior(()=>({outcome:'media',media_diagnostic:media})));
  await q.streamCheck(dir,pass,prior(()=>invalid));
  await q.streamCheck(dir,pass,prior(()=>({...invalid,decoder_diagnostic:detail})));
  const plan={...invalid,decoder_diagnostic:{...detail,stage:'in_progress',validated_events:2}};
  const rejection={...plan,observation:{decoder_diagnostic:{reason:'protocol',body_hint:'sse_like',
    stage:'terminal',event_class:'unparsed',item_class:'none',validated_events:4}}};
  const limited={...plan,provider_failure:{kind:'error',status:200,
    code:'subscription_sharing_usage_limit_exceeded',param:null}};
  const metadata=code=>({...invalid,sdk_diagnostic:code});
  const probe={...metadata('metadata_payload'),sdk_observation:'completed_expected'};
  const steps=[[q.planCheck,plan],[q.evidenceCheck,rejection],[q.sdkCheck,limited],
    [q.recoveryCheck,{...invalid,decoder_diagnostic:detail}],[q.nativeCheck,invalid],
    [q.finalCheck,metadata('metadata')],[q.metadataCheck,metadata('metadata_fields')],
    [q.snapshotCheck,metadata('metadata_payload')],[q.probeCheck,probe],
    [q.endToEndCheck,{...answer,outcome:'matched',sdk_observation:'completed_expected'}]];
  for(const [fn,result] of steps)
    await fn(dir,pass,{prepare,confirm:approve,send:()=>result,includedOnly:true,diagnostics:true});
  let approval;
  const rpc=action=>{
    if (action.kind==='inspect') return {state:'prepared',binding:'f'.repeat(64),text:'Sample'};
    if (action.kind==='claim') {approval=action.approval;return {state:'claimed'};}
    return {state:'answered'};
  };
  await q.browserCheck(dir,pass,rpc,{prepare,confirm:approve,send:()=>answer,includedOnly:true});
  return approval;
}

test('context is limited to complete pairs and an explicit new message',()=>{
  const {proposal}=sessionProposal('Next?', [['First','One'],['Second','Two']]);
  assert.deepEqual(proposal.body.input.map(i=>[i.role,i.content]),[
    ['user','First'],['assistant','One'],['user','Second'],['assistant','Two'],['user','Next?']]);
  assert.equal(proposal.body.store,false);
  assert.equal(proposal.tools,0);
  assert.equal(proposal.retries,0);
  assert.throws(()=>sessionProposal('Next?',Array(3).fill(['First','One'])));
  assert.throws(()=>sessionProposal('é'.repeat(1025),[]));
  assert.throws(()=>sessionProposal('Next?', [['user',{}]]));
});

test('standalone approval, bounded sends, pause, fresh decision and ambiguous loss',async t=>{
  const root=fs.mkdtempSync(path.join(os.tmpdir(),'chat-test-'));
  t.after(()=>fs.rmSync(root,{recursive:true,force:true}));
  const dir=path.join(root,'fixture');
  const approval=await fixture(dir);
  let state={approval,phase:'closed',serial:0},reviews=0,calls=0;
  const rpc=a=>{
    if (a.kind==='inspect') return {...state};
    if (a.kind==='open') state={approval,phase:'ready',remaining:a.limit,
      serial:a.serial,grant:a.grant,expires:a.expires};
    if (a.kind==='claim') {
      assert.equal(a.text,state.text);
      state.phase='sending';
      state.remaining--;
      state.serial++;
    }
    if (a.kind==='finish') state.phase=a.paused?'paused':a.answer?'ready':'interrupted';
    return {...state};
  };
  const operation={includedOnly:true,stopped:()=>false,prepare:s=>s.profile,
    confirm:r=>{reviews++;return r.grant;},send:async (access,id,text,pairs)=>{
      assert.equal(access,token);
      assert.equal(state.phase,'sending');
      assert.equal(text,state.text);
      assert.equal(pairs.length,Math.min(2,calls));
      calls++;
      if (calls===4) return {outcome:'rate_limited'};
      return answer;
    }};
  const args={dir,pass,project,rpc,operation};
  const first=await chatGrant(args);
  assert.equal(await first.step(),'ready');
  assert.equal(calls,0);
  for(let i=0;i<4;i++){
    Object.assign(state,{phase:'queued',key:String(i),text:'Example '+i});
    assert.equal(await first.step(),i===3?'paused':'ready');
  }
  assert.equal(reviews,1);
  assert.equal(calls,4);
  assert.equal(await first.step(),'closed');
  const status=await chatGrant({...args,operation:null});
  assert.equal(status.state,'paused');
  assert.equal(status.prior_calls,22);
  assert.equal(status.prior_retained_units,13653072+5*14+1050000);
  assert.equal(status.authorized_requests,0);
  const next=await chatGrant({...args,operation:{...operation,send:async(_,id,text,pairs)=>{
    calls++;assert.deepEqual(pairs,[]);throw Error('connection lost');
  }}});
  Object.assign(state,{phase:'queued',key:'next',text:'New message'});
  assert.equal(await next.step(),'interrupted');
  assert.equal(reviews,2);
  await assert.rejects(chatGrant(args),/session_active_or_unreconciled/);
  assert.equal(calls,5);
  assert.equal((await q.browserCheck(dir,pass,rpc)).outcome,'answered');
});
