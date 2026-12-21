// Only temporary accounts and synthetic protocol results. No transport or live grant.
import assert from 'node:assert/strict';
import test from 'node:test';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import * as q from './qualification.mjs';
import {fixture,pass,answer,token} from './session-fixture.mjs';
import {chatGrant} from './chat-grant.mjs';
import {sessionProposal} from './proposal.mjs';

const project='e'.repeat(32);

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
