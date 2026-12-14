import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import {fileURLToPath} from 'node:url';
import test from 'node:test';
import {SCOPES} from './protocol.mjs';
import {installReturning, withStore} from './store.mjs';
import {qualify, diagnoseMedia, streamCheck} from './qualification.mjs';

const pass = Buffer.from('disposable test passphrase only');
const approve = r => r.approval_sha256;
const legacy = {outcome:'media', reference_sha256:null};
const rejected = {...legacy,media_diagnostic:{http_status:200,content_type:'absent',
  content_encoding:'absent',request_id:'absent'}};
const success = {outcome:'matched',reference_sha256:'b'.repeat(64),
  usage:{input:35,output:12,cached:10,reasoning:4}};
const blocked = {confirm:assert.fail,send:assert.fail};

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

test('separate approvals count holds across restart and cannot exceed the selected ceiling', async t => {
  const dir = fixture('two');
  const files = fs.readdirSync(dir);
  const originals = () => files.map(f => fs.readFileSync(path.join(dir,f)));
  const prior = originals();
  const run = operation => streamCheck(dir,pass,operation);
  const initial = await run();
  assert.equal(initial.state,'disabled');
  assert.equal(initial.limit,0);
  assert.equal(initial.authorized_requests,0);
  let time = Date.now(), first, calls = 0;
  t.mock.method(Date,'now',() => time);
  const unknown = await run({limit:2,confirm(r){
    assert.equal(r.prior_records,5);
    assert.equal(r.prior_retained_units,2103072);
    assert.equal(r.limits.aggregate_calls,7);
    assert.equal(r.limits.aggregate_planning_units,4203072);
    assert.equal(r.reserved_units,1050000);
    assert.deepEqual(r.previous.media_diagnostic,rejected.media_diagnostic);
    assert.equal(r.proposal.retries,0);
    assert.equal(r.limits.incremental_spend,0);
    assert.equal(r.limits.app_credits,false);
    first = approve(r);
    return first;
  },send(){
    assert.ok(fs.existsSync(path.join(dir,'qualification-stream-1-intent.json')));
    calls++;
    throw Error('private');
  }});
  assert.equal(calls,1);
  assert.equal(unknown.usage_status,'unknown');
  assert.equal(unknown.retained_units,1050000);
  assert.equal((await run()).state,'available');
  await assert.rejects(run({...blocked,limit:1}),/stream_limit_locked/);
  const replay = await run({limit:2,confirm:() => first,send:assert.fail});
  assert.equal(replay.state,'not_approved');
  time += 120001;
  const report = await run({limit:2,confirm(r){
    assert.notEqual(approve(r),first);
    assert.equal(r.previous.usage_status,'unknown');
    assert.equal(r.prior_records,6);
    assert.equal(r.prior_retained_units,3153072);
    return approve(r);
  },send(){ calls++; return success; }});
  assert.equal(calls,2);
  assert.equal(report.verified,true);
  assert.equal(report.retained_units,47);
  const status = await run();
  assert.equal(status.state,'closed');
  assert.equal(status.prior_retained_units,3153119);
  await assert.rejects(run({...blocked,limit:2}),/stream_closed/);
  assert.deepEqual(originals(),prior);
  assert.equal((await diagnoseMedia(dir,pass)).outcome,'media');
  assert.doesNotMatch(JSON.stringify(status),/fixture|private/);
});

test('a limit of one cannot be increased and a missing receipt never restores capacity', async t => {
  const dir = fixture('one');
  const run = operation => streamCheck(dir,pass,operation);
  await assert.rejects(run({...blocked,limit:3}),/stream_limit_required/);
  const diag = {reason:'protocol',body_hint:'sse_like',stage:'initial',
    event_class:'response.created',item_class:'none',validated_events:0};
  const result = await run({limit:1,confirm:approve,send:() => ({
    outcome:'invalid_stream',decoder_diagnostic:{...diag,private:'redact'},usage:success.usage})});
  assert.deepEqual(result.decoder_diagnostic,diag);
  assert.equal(result.usage,null);
  assert.equal(result.verified,false);
  assert.equal(result.retained_units,1050000);
  await assert.rejects(run({...blocked,limit:2}),/stream_closed/);
  fs.unlinkSync(path.join(dir,'qualification-stream-1-receipt.json'));
  const status = await run();
  assert.equal(status.state,'interrupted');
  assert.equal(status.prior_retained_units,3153072);
  await assert.rejects(run({...blocked,limit:1}),/stream_closed/);
});

test('only the interactive review command accepts an explicit limit', () => {
  const tool = fileURLToPath(new URL('./qualify-once.mjs',import.meta.url));
  for (const args of [['stream-status','unused','1'],['stream-review','unused'],
    ['stream-review','unused','3'],['stream-review','unused','2','yes'],['stream-review','unused','1']]) {
    const r = spawnSync(process.execPath,[tool,...args],{input:'yes\n',encoding:'utf8',timeout:3000});
    assert.equal(r.status,1);
    assert.match(r.stderr,/interactive_tty_required|expected_status_or_review/);
  }
});
