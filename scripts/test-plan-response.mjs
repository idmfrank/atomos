// Exercise the shipped decoder over synthetic HTTP fragments, without a socket or account.
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {spawnSync} from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import {fileURLToPath,pathToFileURL} from 'node:url';

const here=path.dirname(fileURLToPath(import.meta.url));
const bin=process.env.ATOMOS_QUALIFICATION_DECODER;
assert.ok(bin && path.isAbsolute(bin) && fs.statSync(bin).isFile());
const folder=fs.mkdtempSync(path.join(os.tmpdir(),'atomos-response-'));
try {
  for (const file of fs.readdirSync(path.join(here,'auth'))) {
    if (file.endsWith('.mjs') && !file.endsWith('.test.mjs'))
      fs.copyFileSync(path.join(here,'auth',file),path.join(folder,file));
  }
  fs.copyFileSync(bin,path.join(folder,'qualification-decode'));
  const {readPlanResponse,readResponse,readEvidence}=await import(pathToFileURL(path.join(folder,'qualification-http.mjs')));
  const body=fs.readFileSync(path.join(here,'../crates/atomos-provider/fixtures/qualification.sse'),'utf8').trimEnd()+'\n\n';
  const http=(s=body,headersDistinct={},complete=true)=>({
    headersDistinct,statusCode:200,complete,rawTrailers:[],
    async *[Symbol.asyncIterator]() {
      const b=Buffer.from(s);
      for(let i=0;i<b.length;i+=23)yield b.subarray(i,i+23);
    }
  });
  const expected=createHash('sha256').update('resp_test').digest('hex');
  const plain=await readPlanResponse(http());
  assert.equal(plain.response_id_sha256,expected);
  assert.equal(plain.reference_sha256,null);
  assert.deepEqual(plain.usage,{input:35,output:12,cached:10,reasoning:4});
  const frames=body.trimEnd().split('\n\n').map(line=>JSON.parse(line.slice(6)));
  frames.splice(5,0,{type:'response.output_text.metadata',item_id:'msg_test',content_index:0,
    output_index:0,metadata:null});
  const wire=frames.map((v,i)=>'data: '+JSON.stringify({...v,sequence_number:i})+'\n\n').join('');
  const baseline=await readResponse(http(wire));
  assert.equal(baseline.outcome,'invalid_stream');
  assert.equal(baseline.decoder_diagnostic.validated_events,5);
  const plan=await readPlanResponse(http(wire+'data: [DONE]\n\n',
    {'x-request-id':['req_fixture'],'content-type':['text/event-stream']}));
  assert.equal(plan.supplemental_events,1);
  assert.equal(plan.outcome,'matched');
  assert.equal(plan.response_id_sha256,expected);
  assert.notEqual(plan.reference_sha256,expected);
  assert.doesNotMatch(JSON.stringify(plan),/resp_test|req_fixture|msg_test/);
  for (const res of [http(body,{},false),http(body.slice(0,-8)),http(body+body),
    http(body,{'content-type':['text/plain']}),http(body,{'content-encoding':['gzip']}),
    http(wire.replace('"metadata":null','"usage":{}')),http(wire.replace('"metadata":null','"tool":{}')),
    http(wire.replace('"total_tokens":47','"total_tokens":0')),
    http(wire.replace('response.output_text.metadata','response.function_call_arguments.delta'))]) {
    const rejected=await readPlanResponse(res);
    assert.ok(['invalid_stream','media'].includes(rejected.outcome));
    assert.equal(rejected.usage,undefined);
    assert.equal(rejected.response_id_sha256,undefined);
  }
  // Two different unknown event positions, one response, no second HTTP read.
  const series=body.trimEnd().split('\n\n').map(line=>JSON.parse(line.slice(6)));
  const render=list=>list.map((v,i)=>'data: '+JSON.stringify({...v,sequence_number:i})+'\n\n').join('');
  const extra={type:'response.fixture.notice',opaque:'private_fixture'};
  const check=async list=>readEvidence(http(render(list)));
  series.splice(5,0,extra);
  const late=await check(series);
  assert.equal(late.decoder_diagnostic.validated_events,5);
  assert.equal(late.observation.opaque_events,1);
  series.splice(2,0,extra);
  const combined=await check(series);
  assert.equal(combined.outcome,'invalid_stream');
  assert.equal(combined.decoder_diagnostic.stage,'in_progress');
  assert.equal(combined.decoder_diagnostic.validated_events,2);
  assert.equal(combined.observation.opaque_events,2);
  assert.equal(combined.observation.response_id_sha256,expected);
  assert.deepEqual(combined.observation.usage,plain.usage);
  assert.equal(combined.usage,undefined);
  assert.doesNotMatch(JSON.stringify(combined),/fixture|resp_test|msg_test/);
  assert.equal((await readEvidence(http())).outcome,'matched');
  const compact=structuredClone(series);
  delete compact.at(-1).response.output;
  assert.equal((await check(compact)).observation.opaque_events,2);
  const bad=async s=>{
    const r=await readEvidence(http(s));
    assert.equal(r.outcome,'invalid_stream');
    assert.equal(r.observation?.usage,undefined);
    assert.equal(r.observation?.response_id_sha256,undefined);
  };
  const observed=render(series);
  for (const s of [
    observed.replace('"sequence_number":2','"sequence_number":4'),
    observed.replace('"delta":"5"','"delta":"4"'),
    observed.replaceAll('"5"','"4"'),
    observed.replace('"total_tokens":47','"total_tokens":0'),
    observed.replace('"status":"completed","store":false','"status":"incomplete","store":false'),
    observed.replace('"store":false','"store":true'),
    observed.replace('"resp_test"','"wrong"'),
    observed.replace('"msg_test"','"wrong"'),
    observed.replace('gpt-6.3-astra','wrong'),
    observed.replace('"opaque":','"opaque":null,"opaque":'),
    observed.slice(0,-5), observed+body,render(series.slice(0,-1)),
    render(compact.filter(v=>v.type!=='response.output_item.done')),
    render([...series.slice(0,2),...Array(33).fill(extra),...series.slice(3)])
  ]) await bad(s);
  for(const changed of [{type:'response.function_call_arguments.delta'},{type:'response.failed'},
    {type:'response.web_search_call.in_progress'},{type:'error'},{response_id:'wrong'},
    {usage:{}},{item:{}},{output_index:3},{delta:'5'},{error:'secret'},{text:'5'}]){
    const copy=structuredClone(series);
    copy[2]={...extra,...changed};
    await bad(render(copy));
    if (changed.type==='error' || changed.type==='response.failed') continue;
    const reason=(await check(copy)).observation.decoder_diagnostic.event_class;
    assert.equal(reason,changed.type ? 'extension_name' :
      changed.response_id || changed.output_index ? 'extension_identity' : 'extension_payload');
  }
  for (const args of [['sdk-review'],['sdk-status'],['sdk-status','extra'],
    ['sdk-review','--check-model-and-renew-if-needed'],['sdk-review','--check-model-and-renew-if-needed','yes'],
    ['evidence-review','--check-model-and-renew-if-needed'],['evidence-status'],['plan-status'],['plan-review'],['plan-review','--check-model-and-renew-if-needed']]){
    const result=spawnSync(process.execPath,[path.join(folder,'qualify-once.mjs'),args[0],folder,...args.slice(1)],
      {input:'yes\n',encoding:'utf8',timeout:4000});
    assert.equal(result.status,1);
    assert.match(result.stderr,/interactive_tty_required|expected_status_or_review/);
  }
  console.log('PASS offline plan response, request correlation, interruption and noninteractive denial');
} finally {fs.rmSync(folder,{recursive:true,force:true});}
