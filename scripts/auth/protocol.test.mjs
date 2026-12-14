import {spawnSync} from 'node:child_process';
import {fileURLToPath} from 'node:url';
import test from 'node:test';
import assert from 'node:assert/strict';
import {generateKeyPairSync,sign,createHash} from 'node:crypto';
import {hostId,validHost,begin,challenge,callback,discovery,ENDPOINTS,SCOPES,ISSUER,RESOURCE,verifyIdentity,tokenRecord,planGranted,refreshForm,refreshed,revokeForm,signedOut} from './protocol.mjs';
import {withStore as openStore} from './store.mjs';
import {strictJson} from './strict-json.mjs';
import {seal,unseal} from './vault.mjs';
import {catalog,catalogAllowed} from './protocol.mjs';
const pass=Buffer.from('synthetic only fixture passphrase 2026');
const withStore=(dir,action)=>openStore(dir,pass,action);
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
const {privateKey,publicKey}=generateKeyPairSync('rsa',{modulusLength:2048});
const jwks={keys:[{...publicKey.export({format:'jwk'}),kid:'synthetic',alg:'RS256',use:'sig'}]};
const client='oaiapp_synthetic', subject='synthetic-subject', now=1700000000;
const enc=v=>Buffer.from(JSON.stringify(v)).toString('base64url');
function jwt(claims,head={alg:'RS256',kid:'synthetic'}){
  const body=enc(head)+'.'+enc(claims);
  return body+'.'+sign('RSA-SHA256',Buffer.from(body),privateKey).toString('base64url');
}
const claims=(a,extra={})=>({iss:ISSUER,sub:subject,aud:[client],iat:now,exp:now+3600,nonce:a.nonce,...extra});
function tokens(a,extra={}){return {id_token:jwt(claims(a)),access_token:'synthetic-access',refresh_token:'synthetic-refresh',token_type:'Bearer',expires_in:3600,scope:SCOPES.join(' '),...extra};}
function profile(host=hostId()){const a=begin(host,1455);return tokenRecord(tokens(a),a,client,jwks,host,now);}
function cb(a,extra={}){return '/auth/callback?'+new URLSearchParams({state:a.state,code:'synthetic-code',client_id:client,...extra});}
function fixture(t){const d=fs.mkdtempSync(path.join(os.tmpdir(),'atomos-auth-'));fs.chmodSync(d,0o700);t.after(()=>fs.rmSync(d,{recursive:true,force:true}));return fs.realpathSync(d);}
test('RFC 7636 challenge and fresh authorization state',()=>{
  assert.equal(challenge('dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk'),'E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM');
  const host=hostId();assert.ok(validHost(host));
  const a=begin(host,1455),b=begin(host,1455);
  for(const key of ['state','nonce','verifier']){assert.notEqual(a[key],b[key]);assert.equal(a[key].length,43);}
  const u=new URL(a.url);assert.equal(u.origin,ISSUER);
  assert.equal(u.searchParams.get('client_id'),'dynamic_agent_client');
  assert.equal(u.searchParams.get('agent_name_hint'),'AtomOS');
  assert.equal(u.searchParams.get('ext_agent_host_id'),host);
  assert.equal(u.searchParams.get('resource'),RESOURCE);
  assert.equal(u.searchParams.get('redirect_uri'),'http://127.0.0.1:1455/auth/callback');
  assert.equal(u.searchParams.get('code_challenge'),challenge(a.verifier));
  assert.equal(u.searchParams.has('code_verifier'),false);
});
test('discovery changes fail closed',()=>{
  const d={...ENDPOINTS,code_challenge_methods_supported:['S256'],id_token_signing_alg_values_supported:['RS256'],token_endpoint_auth_methods_supported:['none']};
  assert.deepEqual(discovery(d),ENDPOINTS);
  assert.throws(()=>discovery({...d,jwks_uri:'https://example.org/keys'}),/discovery_endpoint_changed/);
  assert.throws(()=>discovery({...d,id_token_signing_alg_values_supported:['none']}),/discovery_contract_changed/);
});
test('callback state, one-time use, exact redirect and issued ID',()=>{
  const a=begin(hostId(),49152);
  assert.throws(()=>callback(a,cb(a,{state:'wrong'})),/state_mismatch/);
  assert.throws(()=>callback(a,cb(a)+'&code=duplicate'),/duplicate_callback_field/);
  const c=callback(a,cb(a));
  assert.equal(c.form.get('client_id'),client);
  assert.equal(c.form.get('redirect_uri'),a.redirect);
  assert.equal(c.form.get('code_verifier'),a.verifier);
  assert.equal(c.form.has('client_secret'),false);
  assert.throws(()=>callback(a,cb(a)),/attempt_expired_or_used/);
  const b=begin(hostId(),1455,null,100);
  assert.throws(()=>callback(b,cb(b),300100),/attempt_expired_or_used/);
});
test('denial and registration mismatch do not exchange codes',()=>{
  const a=begin(hostId(),1455);
  assert.throws(()=>callback(a,'/auth/callback?'+new URLSearchParams({state:a.state,error:'access_denied'})),/authorization_denied/);
  assert.throws(()=>callback(a,cb(a)),/attempt_expired_or_used/);
  const b=begin(hostId(),1455,{client_id:client,subject});
  assert.equal(new URL(b.url).searchParams.get('agent_name_hint'),null);
  assert.throws(()=>callback(b,cb(b,{client_id:'oaiapp_other'})),/registration_mismatch/);
  const c=begin(hostId(),1455);
  assert.throws(()=>callback(c,cb(c,{client_id:'dynamic_agent_client'})),/missing_code_or_issued_id/);
});
test('RS256 validation rejects wrong signature, alg, key, issuer, audience, nonce, expiry and subject',()=>{
  const a=begin(hostId(),1455), good=jwt(claims(a));
  assert.equal(verifyIdentity(good,jwks,client,a.nonce,now).subject,subject);
  const [h,p,s]=good.split('.');
  for(const token of [h+'.'+enc(claims(a,{sub:'altered'}))+'.'+s,jwt(claims(a),{alg:'none',kid:'synthetic'}),jwt(claims(a),{alg:'RS256',kid:'unknown'}),jwt(claims(a,{iss:'https://example.org'})),jwt(claims(a,{aud:['oaiapp_other']})),jwt(claims(a,{nonce:'wrong'})),jwt(claims(a,{exp:now})),jwt(claims(a,{iat:now+60})),jwt(claims(a,{nbf:now+60}))]){
    assert.throws(()=>verifyIdentity(token,jwks,client,a.nonce,now));
  }
  assert.throws(()=>verifyIdentity(good,{keys:[jwks.keys[0],jwks.keys[0]]},client,a.nonce,now),/unknown_or_duplicate_key/);
  assert.throws(()=>verifyIdentity(good,jwks,client,a.nonce,now,'other'),/subject_mismatch/);
});
test('access-token hash and verified email are checked',()=>{
  const a=begin(hostId(),1455),access='fixture-access';
  const hash=createHash('sha256').update(access).digest().subarray(0,16).toString('base64url');
  const t=jwt(claims(a,{at_hash:hash,email:'fixture@example.invalid',email_verified:false}));
  assert.equal(verifyIdentity(t,jwks,client,a.nonce,now,null,access).email,null);
  assert.throws(()=>verifyIdentity(t,jwks,client,a.nonce,now,null,'wrong'),/access_hash_mismatch/);
});
test('token endpoint scopes, not callback scope, authorize plan use',()=>{
  const a=begin(hostId(),1455);
  const p=tokenRecord(tokens(a),a,client,jwks,a.host,now);
  assert.ok(planGranted(p));assert.equal(p.expires_at,now+3600);
  const denied=tokenRecord(tokens(a,{scope:'openid profile email'}),a,client,jwks,a.host,now);
  assert.equal(planGranted(denied),false);assert.equal(denied.access_token,undefined);
  assert.throws(()=>tokenRecord(tokens(a,{refresh_token:''}),a,client,jwks,a.host,now),/invalid_token_response/);
});
test('refresh rotates both tokens, retains identity, forbids scope escalation and subject switch',()=>{
  const p=profile();
  const f=refreshForm(p);
  assert.equal(f.get('client_id'),client);assert.equal(f.get('refresh_token'),p.refresh_token);assert.equal(f.has('scope'),false);
  const t={access_token:'next-access',refresh_token:'next-refresh',token_type:'Bearer',expires_in:3600};
  const q=refreshed(p,t,null,now+1);
  assert.equal(q.refresh_token,'next-refresh');assert.equal(q.access_token,'next-access');assert.equal(q.id_token,p.id_token);
  assert.throws(()=>refreshed(p,{...t,scope:'openid'},null,now+1),/refresh_scope_changed/);
  const a={nonce:p.nonce};
  assert.throws(()=>refreshed(p,{...t,id_token:jwt(claims(a,{sub:'other'}))},jwks,now+1),/subject_mismatch/);
  const rf=revokeForm(q);assert.equal(rf.get('token'),'next-refresh');assert.equal(rf.get('token_type_hint'),'refresh_token');
  assert.equal(signedOut(q).refresh_token,undefined);
});
test('protected atomic record, stable host, exclusive writer and preserved registration',async t=>{
  const dir=fixture(t);let first;
  await withStore(dir,async s=>{
    first=s.host;s.save(profile(first));
    assert.equal(fs.statSync(path.join(dir,'profile.json')).mode&0o777,0o600);
    assert.throws(()=>withStore(dir,()=>{}));
    assert.throws(()=>s.save({...s.profile,subject:'other'}),/profile_binding/);
  });
  await withStore(dir,s=>{assert.equal(s.host,first);assert.ok(planGranted(s.profile));s.save(signedOut(s.profile));});
  await withStore(dir,s=>{assert.equal(s.profile.status,'signed_out');assert.equal(s.profile.client_id,client);assert.equal(s.profile.access_token,undefined);});
});
test('unsafe files, missing host and unfinished registration fail closed',async t=>{
  const dir=fixture(t);
  await withStore(dir,s=>{s.markRegistration(client);});
  await withStore(dir,s=>{assert.ok(s.pendingRegistration);assert.throws(()=>s.markRegistration(client));s.finishRegistration();});
  fs.chmodSync(path.join(dir,'host.json'),0o644);
  await assert.rejects(withStore(dir,()=>{}),/unsafe_file/);
  fs.chmodSync(path.join(dir,'host.json'),0o600);
  fs.symlinkSync(path.join(dir,'host.json'),path.join(dir,'profile.json'));
  await assert.rejects(withStore(dir,()=>{}));
});
test('pending refresh discards reusable credentials across reopen',async t=>{
  const dir=fixture(t);
  await withStore(dir,s=>{s.save(profile(s.host));s.save({...signedOut(s.profile),status:'pending'});});
  await withStore(dir,s=>{assert.equal(s.profile.status,'pending');assert.equal(s.profile.refresh_token,undefined);assert.equal(planGranted(s.profile),false);});
});

test('strict JSON rejects escaped duplicate keys, nested duplicates and structural excess',()=>{
  assert.deepEqual(strictJson('{"a":[{"b":"\\\"x"}], "c":true}'),{a:[{b:'"x'}],c:true});
  for(const s of ['{"a":1,"a":2}','{"a":1,"\\u0061":2}','{"a":[{"b":1,"b":2}]}','['.repeat(34)+'0'+']'.repeat(34),'[1,]'])assert.throws(()=>strictJson(s));
});
test('encrypted profile has no plaintext secrets, rejects wrong key, tag, host and legacy record',async t=>{
  const dir=fixture(t);let saved;
  await withStore(dir,s=>{saved=profile(s.host);s.save(saved);});
  const file=path.join(dir,'profile.json'),raw=fs.readFileSync(file,'utf8');
  assert.ok(!raw.includes('synthetic-access')&&!raw.includes('synthetic-refresh')&&!raw.includes('synthetic-subject'));
  await assert.rejects(openStore(dir,Buffer.from('wrong synthetic fixture passphrase'),()=>{}),/vault_invalid_or_locked/);
  const envelope=JSON.parse(raw);
  assert.throws(()=>unseal(envelope,pass,hostId()),/vault_invalid_or_locked/);
  const tampered={...envelope,tag:Buffer.alloc(16).toString('base64url')};
  assert.throws(()=>unseal(tampered,pass,saved.host),/vault_invalid_or_locked/);
  assert.notEqual(seal(saved,pass,saved.host).data,envelope.data);
  fs.writeFileSync(file,JSON.stringify(saved));await assert.rejects(withStore(dir,()=>{}),/vault_invalid_or_locked/);
});
test('model catalog preserves listed ordering and denies duplicates, unsafe names and expired grants',()=>{
  const p=profile();
  assert.equal(catalogAllowed(p,now),true);
  assert.throws(()=>catalogAllowed(p,now+3600),/catalog_requires_current_grant/);
  assert.throws(()=>catalogAllowed(p,now-1),/catalog_requires_current_grant/);
  assert.throws(()=>catalogAllowed(signedOut(p),now),/catalog_requires_current_grant/);
  const a={visibility:'list',slug:'gpt-fixture',display_name:'Fixture'};
  const b={visibility:'hidden',slug:'hidden',display_name:'Hidden'};
  assert.deepEqual(catalog({models:[a,b,{...a,slug:'second'}]}),[{slug:'gpt-fixture',display_name:'Fixture'},{slug:'second',display_name:'Fixture'}]);
  assert.throws(()=>catalog({models:[a,a]}),/invalid_model_entry/);
  assert.throws(()=>catalog({models:[{...a,display_name:'bad\nname'}]}),/invalid_model_entry/);
  assert.throws(()=>catalog({data:[]}),/invalid_model_catalog/);
});

test('signed duplicate claims and headers rejected even with valid RSA signature',()=>{
  const a=begin(hostId(),1455);
  const body=enc({alg:'RS256',kid:'synthetic'})+'.'+Buffer.from(JSON.stringify(claims(a)).replace(/}$/,',"sub":"other"}')).toString('base64url');
  const token=body+'.'+sign('RSA-SHA256',Buffer.from(body),privateKey).toString('base64url');
  assert.throws(()=>verifyIdentity(token,jwks,client,a.nonce,now),/invalid_jwt_object/);
});
test('explicit returning plan consent uses existing registration',()=>{
  const a=begin(hostId(),1455,{client_id:client,subject,status:'signed_out',scopes:[]});
  const u=new URL(a.url);
  assert.equal(u.searchParams.get('prompt'),'consent');
  assert.equal(u.searchParams.get('client_id'),client);
  assert.equal(u.searchParams.has('agent_name_hint'),false);
});


test('catalog-specific bounded reader accepts large metadata, auth reader does not',async()=>{
  const {readJsonBody}=await import('./response-json.mjs');
  const entry={visibility:'list',slug:'fixture',display_name:'Fixture',metadata:'x'.repeat(700000),details:Array(20000).fill(1)};
  const raw=JSON.stringify({models:[entry]});
  assert.throws(()=>strictJson(raw),/json_limit/);
  await assert.rejects(readJsonBody(new Response(raw).body),/auth_response_limit/);
  assert.deepEqual(catalog(await readJsonBody(new Response(raw).body,true)),[{slug:'fixture',display_name:'Fixture'}]);
});
test('larger catalog still rejects size, duplicate keys, depth and structural excess',async()=>{
  const {readJsonBody}=await import('./response-json.mjs');
  const {CATALOG_MAX_BYTES}=await import('./strict-json.mjs');
  let consumed=0,closed=false;
  async function* big(){
    try{const chunk=Buffer.alloc(1024*1024,32);
      for(let i=0;i<10;i++){consumed++;yield chunk;}
    }finally{closed=true;}
  }
  await assert.rejects(readJsonBody(big(),true),/catalog_response_limit/);
  assert.equal(consumed,CATALOG_MAX_BYTES/(1024*1024)+1);assert.equal(closed,true);
  for(const [raw,code] of [
    ['{"models":[],"models":[]}',/catalog_json_duplicate_key/],
    ['['.repeat(34)+'0'+']'.repeat(34),/catalog_json_structure_limit/],
    [JSON.stringify(Array(262145).fill(0)),/catalog_json_structure_limit/],
    ['{"models":',/catalog_json_invalid/]
  ])await assert.rejects(readJsonBody(new Response(raw).body,true),code);
});


test('removed inference commands fail before vault prompt or file access',()=>{
  for(const command of ['qualify-once','qualify-followup-once','qualify-compat-once']){
    const result=spawnSync(process.execPath,[fileURLToPath(new URL('./atomos-auth.mjs',import.meta.url)),command,'/nonexistent-atomos-fixture'],{encoding:'utf8',timeout:5000});
    assert.equal(result.status,1);
    assert.equal(result.stdout,'');
    assert.match(result.stderr,/usage:/);
    assert.doesNotMatch(result.stderr,/interactive_tty_required|ENOENT|passphrase/);
  }
});

test('missing host never reinitializes a directory containing unrecognized state',async()=>{
  const dir=fs.mkdtempSync(path.join(os.tmpdir(),'atomos-orphan-fixture-'));
  fs.chmodSync(dir,0o700);
  const marker=path.join(dir,'unrecognized-accounting.json');
  fs.writeFileSync(marker,'retained fixture',{mode:0o600});
  try{
    await assert.rejects(()=>withStore(dir,()=>assert.fail('must not open')),/host_missing/);
    assert.equal(fs.readFileSync(marker,'utf8'),'retained fixture');
    assert.equal(fs.existsSync(path.join(dir,'host.json')),false);
    assert.equal(fs.existsSync(path.join(dir,'writer.lock')),false);
  }finally{fs.rmSync(dir,{recursive:true,force:true});}
});

const reviewTool = fileURLToPath(new URL('./qualification-review.mjs', import.meta.url));
function review(...args) {
  return spawnSync(process.execPath, [reviewTool, ...args], {encoding: 'utf8', timeout: 5000});
}
function blockedReview(...args) {
  const run = review(...args);
  assert.equal(run.status, 1);
  assert.equal(run.stdout, '');
  assert.deepEqual(JSON.parse(run.stderr), {
    live_inference_enabled: false, authorized_requests: 0, error: 'review_unavailable'
  });
}

test('qualification preview pins the entire synthetic proposal and cannot send', () => {
  const run = review('preview');
  assert.equal(run.status, 0);
  const result = JSON.parse(run.stdout);
  assert.equal(result.live_inference_enabled, false);
  assert.equal(result.authorized_requests, 0);
  assert.equal(result.proposal_sha256, '16a52cbbedfaeea323954b7ce8c59e522989d48e8645c9f49e636ea0277f7f9d');
  assert.equal(result.body_sha256, 'a49e66054add723e9539fa843274f3d2f58c6d8426989a004b282099f5f3ca79');
  const hash = x => createHash('sha256').update(JSON.stringify(x)).digest('hex');
  assert.equal(hash(result.proposal), result.proposal_sha256);
  assert.equal(hash(result.proposal.body), result.body_sha256);
  assert.equal(result.proposal.body.store, false);
  assert.equal(result.proposal.body.stream, true);
  assert.equal(Object.hasOwn(result.proposal.body, 'max_output_tokens'), false);
  assert.equal(result.proposal.provider_output_token_cap, null);
  assert.deepEqual(result.blockers, ['provider_output_limit_unsupported']);
  assert.equal(result.proposal.retries, 0);
  assert.equal(result.proposal.tools, 0);
  blockedReview('preview', 'arbitrary input');
  blockedReview('send');
});

test('retained review counts linked unknown usage without opening a profile or writing', () => {
  const dir = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'atomos-review-')));
  const file = name => path.join(dir, name);
  const write = (name, value) => fs.writeFileSync(file(name), JSON.stringify(value) + '\n', {mode: 0o600});
  const {hash, first, second, third} = reservationFixture('c'.repeat(64));
  const check = () => blockedReview('retained', dir);
  const last = 'm2-4-compat.json';
  try {
    fs.chmodSync(dir, 0o700);
    check();
    assert.deepEqual(fs.readdirSync(dir), []);
    write('m2-4-probe.json', first);
    write('m2-4-followup.json', second);
    check();
    write(last, third);
    const snapshot = () => fs.readdirSync(dir).sort().map(n =>
      [n, fs.statSync(file(n), {bigint: true}).ctimeNs, fs.readFileSync(file(n))]);
    const before = snapshot();
    const run = review('retained', dir);
    assert.equal(run.status, 0);
    assert.equal(run.stderr, '');
    assert.deepEqual(JSON.parse(run.stdout), {live_inference_enabled: false, authorized_requests: 0,
      records: 3, retained_planning_units: 3072, provider_usage: 'unknown', account_verified: false});
    assert.deepEqual(snapshot(), before);
    for (const edit of [{binding:'f'.repeat(64)}, {state:'settled'}, {unknown_usage:false},
      {previous_record_sha256:hash(first)}, {original_record_sha256:hash(second)}, {charged_planning_units:0}]) {
      write(last, {...third, ...edit});
      check();
    }
    fs.writeFileSync(file(last), '{"state":"unknown","state":"unknown"}');
    check();
    write(last, third);
    fs.mkdirSync(file('writer.lock'));
    check();
    fs.rmdirSync(file('writer.lock'));
    fs.chmodSync(file(last), 0o644);
    check();
    fs.chmodSync(file(last), 0o600);
    fs.linkSync(file(last), file('alias'));
    check();
    fs.unlinkSync(file(last));
    fs.symlinkSync('alias', file(last));
    check();
  } finally {
    fs.rmSync(dir, {recursive:true, force:true});
  }
});

import {prepare, accept} from './continuity.mjs';

function reservationFixture(binding) {
  const hash = x => createHash('sha256').update(JSON.stringify(x)).digest('hex');
  const first = {version: 1, created_ms: 1, binding, request_sha256: 'a'.repeat(64),
    model: 'fixture-model', state: 'unknown', outcome: 'unvalidated', unknown_usage: true,
    reported_tokens: null, reserved_planning_tokens: 1024, charged_planning_units: 1024};
  const second = {...first, attempt: 2, created_ms: 2, previous_record_sha256: hash(first),
    prior_usage_unknown: true, prior_retained_planning_units: 1024, cumulative_planning_units: 2048};
  const third = {...second, attempt: 3, created_ms: 3, original_record_sha256: hash(first),
    previous_record_sha256: hash(second), prior_retained_planning_units: 2048, cumulative_planning_units: 3072};
  return {hash, first, second, third};
}

function seedHistory(dir, host, user = subject) {
  const binding = createHash('sha256').update(JSON.stringify([host,client,user])).digest('hex');
  const {first, second, third, hash} = reservationFixture(binding);
  for (const [key, value] of [['probe', first], ['followup', second], ['compat', third]]) {
    fs.writeFileSync(path.join(dir, 'm2-4-' + key + '.json'), JSON.stringify(value) + '\n', {mode:0o600});
  }
  return hash(third);
}

const destinationPass = Buffer.from('synthetic destination passphrase');
test('registration handoff carries identity and retained charges without session credentials', async t => {
  const source = fixture(t), parent = fixture(t);
  const file = path.join(parent, 'bundle'), target = path.join(parent, 'new');
  const original = await withStore(source, s => {
    const p = {...profile(s.host),email:'fixture@example.invalid'};
    s.save(p);
    return p;
  });
  const chain = seedHistory(source,original.host);
  const snapshot = () => fs.readdirSync(source).sort().map(n => fs.readFileSync(path.join(source,n)));
  const before = snapshot();
  await prepare(source,file,pass,destinationPass);
  assert.deepEqual(snapshot(), before);
  const wire = fs.readFileSync(file,'utf8');
  assert.equal(fs.statSync(file).mode & 0o777,0o600);
  for (const v of [subject,client,original.host,original.email,chain,original.access_token,original.refresh_token])
    assert.ok(!wire.includes(v));
  const packet = unseal(JSON.parse(wire),destinationPass,'registration-continuity-v1');
  const usage = {records:3,retained_planning_units:3072,provider_usage:'unknown',chain_sha256:chain};
  assert.deepEqual(packet,{client_id:client,subject,usage,created_ms:packet.created_ms});
  assert.throws(()=>accept(target,file,pass));
  assert.equal(fs.existsSync(target),false);
  accept(target,file,destinationPass);
  assert.throws(()=>accept(target,file,destinationPass),/EEXIST/);
  await assert.rejects(prepare(source,file,pass,destinationPass),/EEXIST/);
  assert.equal(fs.readFileSync(file,'utf8'),wire);
  const reopen = fn => openStore(target,destinationPass,fn,{existing:true});
  const id = await reopen(s => {
    assert.notEqual(s.host,original.host);
    assert.deepEqual(s.profile,{version:1,host:s.host,status:'signed_out',scopes:[],
      client_id:client,subject,continuity:usage});
    assert.equal(planGranted(s.profile),false);
    const attempt = begin(s.host,1455,s.profile,now*1000);
    const query = new URL(attempt.url).searchParams;
    assert.equal(query.get('client_id'),client);
    assert.equal(query.get('ext_agent_host_id'),s.host);
    for (const hint of ['id_token_hint','login_hint','agent_name_hint']) assert.equal(query.has(hint),false);
    assert.throws(()=>callback(attempt,cb(attempt,{client_id:'oaiapp_wrong'}),now*1000),/registration_mismatch/);
    const fresh=begin(s.host,1455,s.profile,now*1000);
    const wrong=tokens(fresh,{id_token:jwt(claims(fresh,{sub:'wrong'}))});
    assert.throws(()=>tokenRecord(wrong,fresh,client,jwks,s.host,now),/subject_mismatch/);
    assert.throws(()=>s.markRegistration(client));
    const record=tokenRecord(tokens(fresh),fresh,client,jwks,s.host,now);
    assert.throws(()=>s.save({...record,subject:'wrong'}),/profile_binding/);
    s.save(record);
    return s.host;
  });
  await reopen(s => {
    assert.equal(s.host,id);
    assert.ok(planGranted(s.profile));
    assert.deepEqual(s.profile.continuity,usage);
    s.save({...signedOut(s.profile),status:'pending'});
  });
  await reopen(s => {
    assert.equal(s.profile.status,'pending');
    assert.deepEqual(s.profile.continuity,usage);
    s.save(signedOut(s.profile));
  });
  await reopen(s => assert.deepEqual(s.profile.continuity,usage));
  fs.unlinkSync(path.join(target,'profile.json'));
  await assert.rejects(openStore(target,destinationPass,()=>assert.fail()),/continuity_required/);
  assert.deepEqual(snapshot(),before);
});

test('handoff rejects missing, pending, mismatched and expired state before installation',async t=>{
  const source=fixture(t), parent=fixture(t), file=path.join(parent,'bundle'), target=path.join(parent,'new');
  const attempt=()=>prepare(source,file,pass,destinationPass);
  await assert.rejects(attempt(),/existing_registration_required/);
  assert.deepEqual(fs.readdirSync(source),[]);
  const host=await withStore(source,s=>{s.save(profile(s.host));return s.host;});
  await assert.rejects(attempt());
  seedHistory(source,host,'someone-else');
  await assert.rejects(attempt());
  seedHistory(source,host);
  fs.writeFileSync(path.join(source,'unknown-ledger'), 'unresolved');
  await assert.rejects(attempt());
  fs.unlinkSync(path.join(source,'unknown-ledger'));
  await assert.rejects(prepare(source,file,pass,pass),/distinct_passphrase/);
  await withStore(source,s=>s.save({...signedOut(s.profile),status:'pending'}));
  await assert.rejects(attempt(),/registration_not_ready/);
  assert.equal(fs.existsSync(file),false);
  const stale=seal({client_id:client,subject,created_ms:Date.now()-900001,usage:{}},
    destinationPass,'registration-continuity-v1');
  fs.writeFileSync(file,JSON.stringify(stale),{mode:0o600});
  assert.throws(()=>accept(target,file,destinationPass),/expired_transfer/);
  assert.equal(fs.existsSync(target),false);
});

test('registration requires an explicit offline choice and an interactive terminal',()=>{
  for (const [args,expected] of [
    [['prepare','source','file'],/explicit_offline_confirmation_required/],
    [['accept','dir','file','--confirm-offline-continuity'],/interactive_tty_required/]
  ]) {
    const run=spawnSync(process.execPath,[fileURLToPath(new URL('./registration.mjs',import.meta.url)),...args],
      {encoding:'utf8',timeout:5000});
    assert.equal(run.status,1);
    assert.equal(run.stdout,'');
    assert.match(run.stderr,expected);
  }
});

import {installReturning} from './store.mjs';
import {qualify} from './qualification.mjs';
import {readResponse, safeDecoderDiagnostic} from './qualification-http.mjs';

async function returning(t) {
  const dir = path.join(fixture(t),'returning');
  installReturning(dir, pass, client, subject, {records:3, retained_planning_units:3072,
    provider_usage:'unknown', chain_sha256:'a'.repeat(64)});
  await withStore(dir, s => s.save({...profile(s.host),expires_at:Math.floor(Date.now()/1000)+3600}));
  return dir;
}

const matched = {outcome:'matched', reference_sha256:'b'.repeat(64),
  usage:{input:35,output:12,cached:10,reasoning:4}};
const approve = r => r.approval_sha256;

test('one encrypted intent precedes send and survives sign-out and restart', async t => {
  const dir = await returning(t);
  let sends = 0, review;
  assert.equal((await qualify(dir,pass)).state,'unused');
  const result = await qualify(dir,pass,{
    confirm(r) {
      review = r;
      assert.ok(fs.existsSync(path.join(dir,'qualification-review.json')));
      assert.equal(r.body_sha256,'a49e66054add723e9539fa843274f3d2f58c6d8426989a004b282099f5f3ca79');
      assert.equal(r.reserved_units+r.prior_retained_units, r.limits.aggregate_planning_units);
      assert.equal(r.limits.app_credits,false);
      assert.equal(r.limits.incremental_spend,0);
      assert.equal(r.proposal.provider_output_token_cap,null);
      return approve(r);
    },
    send(token, id) {
      assert.equal(token,'synthetic-access');
      assert.equal(id,review.request_headers['X-Client-Request-Id']);
      assert.match(id,/^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/);
      assert.ok(fs.existsSync(path.join(dir,'qualification-intent.json')));
      assert.throws(() => qualify(dir,pass), /EEXIST/);
      sends++;
      return matched;
    }
  });
  assert.equal(sends,1);
  assert.equal(result.verified,true);
  assert.equal(result.retained_units,47);
  assert.equal(result.prior_provider_usage,'unknown');
  assert.equal(result.prior_retained_units,3072);
  assert.doesNotMatch(JSON.stringify([review,result]),/synthetic-access|synthetic-subject|synthetic-refresh/);
  await assert.rejects(qualify(dir,pass,{confirm:approve,send(){sends++;}}),/already_consumed/);
  await withStore(dir, s => s.save(signedOut(s.profile)));
  assert.deepEqual(await qualify(dir,pass),result);
  assert.equal(sends,1);
  // Simulate an abrupt stop after intent but before receipt.
  fs.unlinkSync(path.join(dir,'qualification-receipt.json'));
  const stopped = await qualify(dir,pass);
  assert.equal(stopped.state,'interrupted');
  assert.equal(stopped.usage_status,'unknown');
  assert.equal(stopped.retained_units,1050000);
  await assert.rejects(qualify(dir,pass,{confirm:approve}),/already_consumed/);
});

test('changed approval, expiry and clock rollback cannot dispatch', async t => {
  const dir = await returning(t), base = Date.now();
  let time = base, sends = 0, previous;
  t.mock.method(Date,'now',() => time);
  const run = confirm => qualify(dir,pass,{confirm, send(){sends++;}});
  const first = await run(r => { previous=approve(r); return null; });
  assert.equal(first.state,'not_approved');
  time += 120001;
  assert.equal((await run(() => previous)).state,'not_approved');
  time += 120001;
  assert.equal((await run(r => {time += 120001; return approve(r);})).state,'not_approved');
  assert.equal((await run(r => {time--; return approve(r);})).state,'not_approved');
  assert.equal(sends,0);
  assert.ok(!fs.existsSync(path.join(dir,'qualification-intent.json')));
});

test('lost response, missing reference and component overrun cannot verify', async t => {
  for (const [reply,status,units] of [[null,'unknown',1050000],
    [{...matched,reference_sha256:null,media_diagnostic:{http_status:200,content_type:'absent',
      content_encoding:'absent',request_id:'absent',inspection:'decoded',extra:'private fixture'}},'reported',47],
    [{...matched,usage:{...matched.usage,output:128001}},'overrun',128036]]) {
    const dir = await returning(t);
    const result = await qualify(dir,pass,{confirm:approve,send() {
      if (!reply) throw Error('private fixture');
      return reply;
    }});
    assert.equal(result.verified,false);
    assert.equal(result.usage_status,status);
    if (status === 'reported') {
      assert.equal(result.reference_sha256,null);
      assert.equal(result.media_diagnostic.inspection,'decoded');
      assert.deepEqual(result.usage,matched.usage);
    }
    assert.equal(result.retained_units,units);
    assert.doesNotMatch(JSON.stringify(result),/private fixture/);
  }
});

test('qualification requires an interactive owner and valid unexpired grant', async t => {
  const tool = fileURLToPath(new URL('./qualify-once.mjs',import.meta.url));
  for (const args of [['review','unused'],['review','unused','yes'],['send','unused']]) {
    const r = spawnSync(process.execPath,[tool,...args],{encoding:'utf8',timeout:3000});
    assert.equal(r.status,1);
    assert.match(r.stderr,/interactive_tty_required|expected_status_or_review/);
  }
  const dir = await returning(t);
  await withStore(dir, s => s.save({...s.profile,expires_at:Math.floor(Date.now()/1000)+15}));
  await assert.rejects(qualify(dir,pass,{confirm:approve}),/grant_too_short/);
  assert.equal((await qualify(dir,pass)).state,'unused');
});

test('HTTP status, media, final framing, reference and size precede answer verification', async () => {
  const headersDistinct = {'content-type':['text/event-stream; charset=utf-8'],'x-request-id':['req_test']};
  const stream = {statusCode:200,headersDistinct,complete:true,rawTrailers:[],
    async *[Symbol.asyncIterator]() { yield Buffer.from('part'); yield Buffer.from('two'); }};
  let decodes = 0;
  const decode = b => { decodes++; assert.equal(b.toString(),'parttwo'); return matched; };
  const read = patch => readResponse({...stream,...patch},decode);
  assert.equal((await read({})).reference_sha256,createHash('sha256').update('req_test').digest('hex'));
  assert.equal((await read({headersDistinct:{...headersDistinct,'x-request-id':['a','b']}})).reference_sha256,null);
  for (const [code,outcome] of [[401,'authorization'],[403,'authorization'],[429,'rate_limited'],
    [404,'unsupported'],[302,'http'],[500,'unavailable']])
    assert.equal((await read({statusCode:code})).outcome,outcome);
  for (const headers of [{'content-type':['']},{'content-type':['text/event-stream','text/event-stream']},
    {...headersDistinct,'content-encoding':['gzip']}])
    assert.equal((await read({headersDistinct:headers})).outcome,'media');
  for (const patch of [{complete:false},{rawTrailers:['key','value']},
    {async *[Symbol.asyncIterator]() {yield Buffer.alloc(262145);}}])
    assert.equal((await read(patch)).outcome,'invalid_stream');
  assert.equal(decodes,2);
});

test('media rejection classifies headers independently without reading or echoing data', async () => {
  const sse = ['text/event-stream'];
  const cases = [
    [undefined,['gzip'],undefined,'absent','gzip','absent'],
    [[''],undefined,undefined,'other','absent','absent'],
    [[...sse,...sse],['identity'],['a','b'],'multiple','identity','multiple'],
    [['text/event-stream; charset=private'],['GZip'],['bad id'],'unsupported_charset','gzip','invalid'],
    [['text/event-stream; private=secret'],['gzip','br'],undefined,'unsupported_parameters','multiple','absent'],
    [['Application/JSON; charset=utf-8'],['br'],['fixture-id'],'json','br','hashed'],
    [['application/problem+json'],['deflate'],undefined,'problem_json','deflate','absent'],
    [['text/html'],['zstd'],undefined,'html','zstd','absent'],
    [['text/plain'],['gzip, br'],undefined,'plain_text','multiple','absent'],
    [['private'],['secret'],undefined,'other','other','absent'],
    [sse,['gzip'],undefined,'event_stream','gzip','absent'],
    [sse,['identity','identity'],undefined,'event_stream','multiple','absent']
  ];
  for (const [type,encoding,id,content_type,content_encoding,request_id] of cases) {
    const headersDistinct = {};
    if (type) headersDistinct['content-type'] = type;
    if (encoding) headersDistinct['content-encoding'] = encoding;
    if (id) headersDistinct['x-request-id'] = id;
    let reads = 0;
    const reply = await readResponse({statusCode:200,headersDistinct,
      async *[Symbol.asyncIterator]() { reads++; yield Buffer.from('private'); }});
    assert.equal(reads,0);
    assert.deepEqual(reply,{outcome:'media',reference_sha256:request_id === 'hashed'
      ? createHash('sha256').update('fixture-id').digest('hex') : null,
      media_diagnostic:{http_status:200,content_type,content_encoding,request_id}});
    const denied = await readResponse({statusCode:429,headersDistinct});
    assert.equal(denied.outcome,'rate_limited');
    assert.equal(Object.hasOwn(denied,'media_diagnostic'),false);
  }
});

test('media evidence survives reopening with full usage hold and one-use protection', async t => {
  const dir = await returning(t);
  const reply = await readResponse({statusCode:200,headersDistinct:{
    'content-type':['text/html; private=secret'],'x-request-id':['private id']}});
  reply.media_diagnostic.extra = 'secret';
  reply.usage = matched.usage;
  const result = await qualify(dir,pass,{confirm:approve,send:() => reply});
  assert.deepEqual(result.media_diagnostic,{http_status:200,content_type:'html',
    content_encoding:'absent',request_id:'invalid'});
  assert.equal(result.state,'closed');
  assert.equal(result.outcome,'media');
  assert.equal(result.verified,false);
  assert.equal(result.authorized_requests,0);
  assert.equal(result.usage_status,'unknown');
  assert.equal(result.usage,null);
  assert.equal(result.prior_retained_units,3072);
  assert.equal(result.retained_units,1050000);
  assert.doesNotMatch(JSON.stringify(result),/private|secret/);
  assert.deepEqual(await qualify(dir,pass),result);
  await assert.rejects(qualify(dir,pass,{confirm:approve,send:assert.fail}),/already_consumed/);
});

test('only complete bounded untyped bodies reach the same event decoder', async () => {
  let calls = 0;
  const wire = fs.readFileSync(new URL('../../crates/atomos-provider/fixtures/qualification.sse',import.meta.url));
  const bytes = Buffer.concat([wire,Buffer.from('\n')]);
  const read = (chunks,patch={}) => readResponse({statusCode:200,headersDistinct:{},
    complete:true,rawTrailers:[],async *[Symbol.asyncIterator]() { yield* chunks; },...patch},
    b => { calls++; return b.equals(bytes) ? matched : {outcome:'invalid_stream'}; });
  const parsed = await read([bytes.subarray(0,3),bytes.subarray(3)]);
  assert.deepEqual(parsed,{...matched,reference_sha256:null,media_diagnostic:{http_status:200,
    content_type:'absent',content_encoding:'absent',request_id:'absent',inspection:'decoded'}});
  const ref = await read([bytes],{headersDistinct:{'content-encoding':['IDENTITY'],'x-request-id':['fixture']}});
  assert.equal(ref.reference_sha256,createHash('sha256').update('fixture').digest('hex'));
  assert.equal(ref.media_diagnostic.request_id,'hashed');
  for (const [chunks,patch,reason] of [
    [[],{},'empty'],[[bytes],{complete:false},'incomplete'],
    [[bytes],{rawTrailers:['content-type','text/event-stream']},'incomplete'],
    [[Buffer.alloc(262144),Buffer.from('x')],{},'oversize'],
    [[],{async *[Symbol.asyncIterator]() { yield bytes; throw Error('private'); }},'incomplete']
  ]) {
    const reply = await read(chunks,patch);
    assert.equal(reply.outcome,'invalid_stream');
    assert.equal(reply.media_diagnostic.inspection,reason);
    assert.equal(reply.usage,undefined);
    assert.doesNotMatch(JSON.stringify(reply),/private/);
  }
  assert.equal(calls,2);
  const broken = await read([Buffer.from('<html>private</html>')]);
  assert.equal(broken.outcome,'invalid_stream');
  assert.equal(broken.media_diagnostic.inspection,'invalid_stream');
  assert.equal(calls,3);
});

test('decoder diagnostics restrict labels and counts before disclosure', () => {
  const valid = {reason:'usage',body_hint:'sse_like',stage:'item_done',
    event_class:'response.completed',item_class:'none',validated_events:8};
  assert.deepEqual(safeDecoderDiagnostic({...valid,extra:'private'}),valid);
  for (const key of Object.keys(valid))
    assert.equal(safeDecoderDiagnostic({...valid,[key]:'private'}),null);
  for (const n of [-1,129,1.5,null])
    assert.equal(safeDecoderDiagnostic({...valid,validated_events:n}),null);
  assert.deepEqual(safeDecoderDiagnostic({...valid,reason:'decoder_timeout'}),
    {reason:'decoder_timeout',body_hint:'sse_like'});
});
