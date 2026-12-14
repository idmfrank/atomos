import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import {fileURLToPath} from 'node:url';
import test from 'node:test';
import {SCOPES} from './protocol.mjs';
import {installReturning, withStore} from './store.mjs';
import {qualify, diagnoseMedia} from './qualification.mjs';

const pass = Buffer.from('disposable test passphrase only');
const approve = r => r.approval_sha256;
const legacy = {outcome:'media', reference_sha256:null};
const detailed = {...legacy, media_diagnostic:{http_status:200,content_type:'json',
  content_encoding:'identity',request_id:'absent'}};
const success = {outcome:'matched',reference_sha256:'b'.repeat(64),
  usage:{input:35,output:12,cached:10,reasoning:4}};
const blocked = {confirm:assert.fail,send:assert.fail};

async function fixture(t) {
  const parent = fs.mkdtempSync(path.join(os.tmpdir(),'atomos-diagnostic-'));
  t.after(() => fs.rmSync(parent,{recursive:true,force:true}));
  const dir = path.join(fs.realpathSync(parent),'fixture');
  installReturning(dir,pass,'oaiapp_fixture','fixture',{records:3,retained_planning_units:3072,
    provider_usage:'unknown',chain_sha256:'a'.repeat(64)});
  const now = Math.floor(Date.now()/1000);
  await withStore(dir,pass,s => s.save({...s.profile,status:'active',access_token:'fixture-access',
    refresh_token:'fixture-refresh',id_token:'fixture-id',nonce:'fixture',scopes:SCOPES,
    saved_at:now,expires_at:now+3600}));
  return dir;
}

test('diagnosis preserves the original chain, consumes one separate decision and never reopens', async t => {
  const dir = await fixture(t);
  await assert.rejects(diagnoseMedia(dir,pass,blocked),/original_media_receipt_required/);
  let originalDigest, initialId, diagnosticId;
  const old = await qualify(dir,pass,{
    confirm(r) { initialId = r.request_headers['X-Client-Request-Id']; originalDigest = approve(r); return originalDigest; },send:() => legacy});
  const files = fs.readdirSync(dir);
  const contents = () => files.map(name => fs.readFileSync(path.join(dir,name)));
  const initial = contents();
  let time = Date.now(), calls = 0;
  t.mock.method(Date,'now',() => time);
  const denied = await diagnoseMedia(dir,pass,{confirm:() => originalDigest,send:assert.fail});
  assert.equal(denied.state,'not_approved');
  time += 120001;
  const expired = await diagnoseMedia(dir,pass,{confirm(r){ time += 120001; return approve(r); },send:assert.fail});
  assert.equal(expired.state,'not_approved');
  const report = await diagnoseMedia(dir,pass,{
    confirm(r) {
      diagnosticId = r.request_headers['X-Client-Request-Id'];
      assert.notEqual(diagnosticId,initialId);
      assert.equal(r.prior_records,4);
      assert.equal(r.prior_retained_units,1053072);
      assert.equal(r.prior_provider_usage,'unknown');
      assert.equal(r.limits.aggregate_calls,5);
      assert.equal(r.limits.aggregate_planning_units,2103072);
      assert.equal(r.reserved_units,1050000);
      assert.equal(r.limits.incremental_spend,0);
      assert.equal(r.limits.app_credits,false);
      assert.equal(r.proposal.retries,0);
      assert.equal(r.body_sha256,'a49e66054add723e9539fa843274f3d2f58c6d8426989a004b282099f5f3ca79');
      return approve(r);
    },
    send(token,id) {
      assert.equal(id,diagnosticId);
      assert.ok(fs.existsSync(path.join(dir,'qualification-diagnostic-intent.json')));
      calls++;
      return detailed;
    }
  });
  assert.equal(calls,1);
  assert.equal(report.verified,false);
  assert.equal(report.usage_status,'unknown');
  assert.deepEqual(report.media_diagnostic,detailed.media_diagnostic);
  assert.equal(report.prior_retained_units+report.retained_units,2103072);
  assert.deepEqual(await diagnoseMedia(dir,pass),report);
  assert.deepEqual(await qualify(dir,pass),old);
  await assert.rejects(diagnoseMedia(dir,pass,blocked),/already_consumed/);
  await assert.rejects(qualify(dir,pass,blocked),/unreviewed_store_state|already_consumed/);
  fs.unlinkSync(path.join(dir,'qualification-diagnostic-receipt.json'));
  const interrupted = await diagnoseMedia(dir,pass);
  assert.equal(interrupted.state,'interrupted');
  assert.equal(interrupted.retained_units,1050000);
  await assert.rejects(diagnoseMedia(dir,pass,blocked),/already_consumed/);
  assert.deepEqual(contents(),initial);
});

test('only a closed undiagnosed media failure can precede a diagnostic decision', async t => {
  for (const reply of [success,detailed,{outcome:'transport'},{...legacy,reference_sha256:'b'.repeat(64)}]) {
    const dir = await fixture(t);
    await qualify(dir,pass,{confirm:approve,send:() => reply});
    await assert.rejects(diagnoseMedia(dir,pass,blocked),/original_media_receipt_required/);
    assert.equal(fs.existsSync(path.join(dir,'qualification-diagnostic-review.json')),false);
  }
});

test('loss of the original receipt during review blocks intent and send', async t => {
  const dir = await fixture(t);
  await qualify(dir,pass,{confirm:approve,send:() => legacy});
  await assert.rejects(diagnoseMedia(dir,pass,{
    confirm(r) {
      fs.unlinkSync(path.join(dir,'qualification-receipt.json'));
      return approve(r);
    },send:assert.fail
  }),/original_media_receipt_required/);
  assert.equal(fs.existsSync(path.join(dir,'qualification-diagnostic-intent.json')),false);
  await assert.rejects(diagnoseMedia(dir,pass,blocked),/original_media_receipt_required/);
});

test('new commands cannot take approval on the command line or via pipes', () => {
  const tool = fileURLToPath(new URL('./qualify-once.mjs',import.meta.url));
  for (const args of [['diagnostic-status','unused'],['diagnostic-review','unused'],
      ['diagnostic-review','unused','yes']]) {
    const r = spawnSync(process.execPath,[tool,...args],{input:'yes\n',encoding:'utf8',timeout:3000});
    assert.equal(r.status,1);
    assert.match(r.stderr,/interactive_tty_required|expected_status_or_review/);
  }
});
