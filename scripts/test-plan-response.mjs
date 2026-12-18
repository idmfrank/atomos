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
  const {readPlanResponse,readResponse}=await import(pathToFileURL(path.join(folder,'qualification-http.mjs')));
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
  for (const args of [['plan-status'],['plan-review'],['plan-review','--check-model-and-renew-if-needed']]){
    const result=spawnSync(process.execPath,[path.join(folder,'qualify-once.mjs'),args[0],folder,...args.slice(1)],
      {input:'yes\n',encoding:'utf8',timeout:4000});
    assert.equal(result.status,1);
    assert.match(result.stderr,/interactive_tty_required|expected_status_or_review/);
  }
  console.log('PASS offline plan response, request correlation, interruption and noninteractive denial');
} finally {fs.rmSync(folder,{recursive:true,force:true});}
