// Run the pinned client and the release verifier. No account or external socket.
import assert from 'node:assert/strict';
import test from 'node:test';
import fs from 'node:fs';
import path from 'node:path';
import os from 'node:os';
import net from 'node:net';
import https from 'node:https';
import {syncBuiltinESMExports} from 'node:module';
import {EventEmitter} from 'node:events';
import {fileURLToPath,pathToFileURL} from 'node:url';
import {createHash} from 'node:crypto';
import {preview} from './proposal.mjs';

const here=path.dirname(fileURLToPath(import.meta.url));
const tmp=fs.mkdtempSync(path.join(os.tmpdir(),'atomos-sdk-'));
let provider,sessionProvider,network=0;
const forbid=()=>{network++;throw Error('outbound transport forbidden');};
test.before(async t=>{
  t.mock.method(net.Socket.prototype,'connect',forbid);
  t.mock.method(globalThis,'fetch',forbid);
  for (const n of fs.readdirSync(here)) if(n.endsWith('.mjs') && !n.endsWith('.test.mjs'))
    fs.copyFileSync(path.join(here,n),path.join(tmp,n));
  fs.symlinkSync(path.join(here,'node_modules'),path.join(tmp,'node_modules'),'dir');
  fs.copyFileSync(process.env.ATOMOS_QUALIFICATION_DECODER,path.join(tmp,'qualification-decode'));
  ({provider,sessionProvider}=await import(pathToFileURL(path.join(tmp,'openai-provider.mjs'))));
});
test.after(()=>{
  fs.rmSync(tmp,{recursive:true,force:true});
  assert.equal(network,0);
});
const token='disposable-access';
const id='15720439-8d31-4194-89a5-581abd74e283';
const good=fs.readFileSync(path.join(here,'../../crates/atomos-provider/fixtures/qualification.sse'),'utf8').trimEnd()+'\n\n';
const frames=good.trimEnd().split('\n\n').map(line=>JSON.parse(line.slice(6)));
const render=list=>list.map((v,i)=>'data: '+JSON.stringify({...v,sequence_number:i})+'\n\n').join('');
const prefix=[...frames.slice(0,2),{type:'response.fixture.notice'}];
const error={code:'subscription_sharing_unsupported_capability',param:'reasoning.effort',message:'private_detail'};
const failure={type:'response.failed',response:{...frames[0].response,status:'failed',error}};
const hash=v=>createHash('sha256').update(v).digest('hex');

async function run(body,{status=200,headers={},complete=true,trailers=[],profile='plan',diagnostics=false}={}) {
  let calls=0,request;
  const send=provider(profile,async (url,options)=>{
    calls++;
    request={url,...options};
    return {headersDistinct:headers,statusCode:status,rawTrailers:trailers,complete,destroy(){},
      async *[Symbol.asyncIterator](){
        const bytes=Buffer.from(body);
        for(let i=0;i<bytes.length;i+=41)yield bytes.subarray(i,i+41);
      }};
  },{diagnostics});
  const result=await send(token,id);
  assert.equal(calls,1);
  assert.equal(request.url,preview().proposal.destination);
  assert.equal(request.method,'POST');
  assert.equal(request.headers.authorization,'Bearer '+token);
  assert.equal(request.headers['x-client-request-id'],id);
  assert.equal(request.headers['content-length'],Buffer.byteLength(JSON.stringify(preview().proposal.body)));
  assert.deepEqual(Object.keys(request.headers).sort(),['accept','accept-encoding','authorization',
    'connection','content-length','content-type','x-client-request-id']);
  assert.doesNotMatch(JSON.stringify(result),/private_detail|disposable-access|resp_test|req_fixture|msg_test|15720439/);
  return result;
}

test('session streaming is bounded by events and bytes independently',async()=>{
  const text='x'.repeat(1100);
  const split=total=>{
    const items=JSON.parse(JSON.stringify(frames).replaceAll('"5"',JSON.stringify(text)));
    const n=total-items.length+1;
    items.splice(4,1,...Array.from({length:n},(_,i)=>({...frames[4],
      delta:text.slice(Math.floor(text.length*i/n),Math.floor(text.length*(i+1)/n))})));
    return render(items);
  };
  async function receive(body) {
    let calls=0;
    const send=sessionProvider('Plan a small project.',[],async()=>{
      calls++;
      return {statusCode:200,headersDistinct:{},rawTrailers:[],complete:true,destroy(){},
        async *[Symbol.asyncIterator](){yield Buffer.from(body);}};
    });
    const result=await send(token,id);
    assert.equal(calls,1);
    return result;
  }
  for (const n of [128,129,240,650,1024]) {
    const r=await receive(split(n)+'data: [DONE]\n\n');
    assert.equal(r.outcome,'answered');
    assert.equal(r.answer.text,text);
    assert.equal(r.usage.input+r.usage.output,47);
  }
  const over=await receive(split(1025));
  assert.equal(over.outcome,'invalid_stream');
  assert.equal(over.sdk_diagnostic,'event_limit');
  assert.equal(over.events_seen,1025);
  assert.equal(over.usage,undefined);
  assert.equal(over.answer,undefined);
  assert.equal((await run(split(129))).sdk_diagnostic,'stream_limit');
  const large=await receive(good.replaceAll('"5"',JSON.stringify('x'.repeat(4097))));
  assert.equal(large.sdk_diagnostic,'stream_limit');
  assert.equal(large.events_seen,frames.length);
  assert.equal(large.answer,undefined);
  const missing=await receive('');
  assert.equal(missing.events_seen,0);
  assert.equal(missing.answer,undefined);
});

test('SDK handles the fixed response with and without HTTP correlation',async()=>{
  const ok=await run(good+'data: [DONE]\n\n',{headers:{'x-request-id':['req_fixture'],'content-type':['text/event-stream']}});
  assert.equal(ok.outcome,'matched');
  assert.equal(ok.response_id_sha256,hash('resp_test'));
  assert.equal(ok.reference_sha256,hash('req_fixture'));
  assert.deepEqual(ok.usage,{input:35,output:12,cached:10,reasoning:4});
  const plain=await run(good);
  assert.equal(plain.reference_sha256,null);
  assert.equal(plain.outcome,'matched');
  assert.equal((await run(good,{profile:'basic'})).outcome,'matched');
});

test('observation stays separate when a complete stream has one opaque frame',async()=>{
  const observed=await run(render([...prefix,...frames.slice(2)]),{profile:'evidence'});
  assert.equal(observed.outcome,'invalid_stream');
  assert.equal(observed.observation.response_id_sha256,hash('resp_test'));
  assert.equal(observed.usage,undefined);
});

test('first failure survives an opaque event, later terminal and misleading success',async()=>{
  for (const [event,code,param] of [
    [failure,error.code,error.param],
    [{type:'error',...error},error.code,error.param],
    [{type:'error',error},error.code,error.param],
    [{type:'response.incomplete',response:{...frames[0].response,status:'incomplete',
      incomplete_details:{reason:'max_output_tokens'}}},'max_output_tokens',null],
    [{type:'error',code:'private_detail',param:'private_detail'},'unknown',null]
  ]) {
    const r=await run(render([...prefix,event,failure,frames.at(-1)]),{profile:'evidence'});
    assert.equal(r.observation?.usage,undefined);
    assert.equal(r.outcome,'invalid_stream');
    assert.equal(r.usage,undefined);
    assert.equal(r.decoder_diagnostic.validated_events,2);
    assert.deepEqual(r.provider_failure,{kind:event.type,status:200,code,param});
  }
});

test('HTTP admission failures and redirects cannot retry or expose arbitrary details',async()=>{
  for (const [status,outcome] of [[401,'authorization'],[403,'authorization'],[429,'rate_limited'],
      [400,'unsupported'],[503,'unavailable'],[307,'http']]) {
    const r=await run(JSON.stringify({error}),{status,headers:{'location':['https://example.invalid/']}});
    assert.equal(r.outcome,outcome);
    if(status!==307) assert.deepEqual(r.provider_failure,{kind:'http',status,code:error.code,param:error.param});
  }
  const unknown=await run('{"detail":"private_detail"}',{status:403});
  assert.equal(unknown.provider_failure.code,'unknown');
});

test('SDK success alone cannot release an invalid or truncated response',async()=>{
  for (const s of [good+good,good+'data: [DONE]\n\ndata: private_detail\n\n',good.slice(0,-7),
    good.replace('gpt-6.3-astra','wrong'),good.replace('"delta":"5"','"delta":"4"'),
    good.replace('"total_tokens":47','"total_tokens":48'),
    good.replace('"total_tokens":47','"total_tokens":0,"total_tokens":47'),
    render([...prefix,...frames.slice(2)]),render([...frames.slice(0,2),{type:'response.function_call_arguments.delta'},...frames.slice(2)]),
    'data: private_detail\n\n','x'.repeat(262145)]) {
    const r=await run(s);
    assert.equal(r.outcome,'invalid_stream');
    assert.equal(r.usage,undefined);
  }
  for(const options of [{complete:false},{trailers:['x','v']},{headers:{'content-type':['text/plain']}},
      {headers:{'content-type':['text/event-stream','text/event-stream']}},{headers:{'content-encoding':['gzip']}}])
    assert.ok(['media','invalid_stream'].includes((await run(good,options)).outcome));
});

test('SDK plan accepts inert text-part metadata rejected by the replay grammar',async()=>{
  // Same rejection signature as an unsupported sixth event, not a live capture.
  const note={type:'response.fixture.notice',response_id:'resp_test',item_id:'msg_test',
    output_index:0,content_index:0,metadata:null};
  const data=render([...frames.slice(0,5),note,...frames.slice(5)]);
  const {verifyBody}=await import(pathToFileURL(path.join(tmp,'qualification-http.mjs')));
  const old=verifyBody(Buffer.from(data),'plan');
  assert.equal(old.outcome,'invalid_stream');
  assert.equal(old.decoder_diagnostic.stage,'part');
  assert.equal(old.decoder_diagnostic.validated_events,5);
  const r=await run(data);
  assert.equal(r.outcome,'matched');
  assert.equal(r.supplemental_events,1);
  assert.equal(r.response_id_sha256,hash('resp_test'));
  assert.equal(r.reference_sha256,null);
  assert.deepEqual(r.usage,{input:35,output:12,cached:10,reasoning:4});
  assert.equal((await run(data.replaceAll('\n','\r\n')+'data: [DONE]\r\n\r\n')).outcome,'matched');
  assert.equal((await run(data.replace('response.fixture.notice','keepalive'))).outcome,'matched');
  assert.equal((await run(data.replaceAll('"5"','"4"'))).outcome,'mismatch');
  for (const patch of [{usage:{}},{delta:'5'},{item_id:'other'},{response_id:'other'},
    {output_index:1},{content_index:1},{part:{text:'5'}},{type:'response.unexpected_tool'},
    {type:'response.function_call_arguments.delta'},{type:'response.cancelled'}]) {
    const bad=await run(render([...frames.slice(0,5),{...note,...patch},...frames.slice(5)]));
    assert.equal(bad.outcome,'invalid_stream');
    assert.equal(bad.usage,undefined);
  }
  assert.equal((await run(render([...frames.slice(0,5),...Array(5).fill(note),
    ...frames.slice(5)]))).outcome,'invalid_stream');
});

test('SDK reads every original event including keepalives and opaque notices',async t=>{
  const {Responses}=await import('openai/resources/responses/responses');
  const original=Responses.prototype.create;
  const seen=[];
  t.mock.method(Responses.prototype,'create',async function(...args) {
    const source=await original.apply(this,args);
    return (async function*(){
      for await (const event of source) {seen.push(event.type);yield event;}
    })();
  });
  const beat={type:'keepalive',response_id:'resp_test'};
  const notice={type:'response.fixture.notice',metadata:null};
  const data=render([frames[0],beat,...frames.slice(1,4),beat,frames[4],notice,...frames.slice(5,8),beat,frames[8]]);
  const ok=await run(data);
  assert.equal(ok.outcome,'matched');
  assert.equal(ok.supplemental_events,4);
  assert.equal(seen.filter(k=>k==='keepalive').length,3);
  assert.equal(seen.includes(notice.type),true);
  assert.deepEqual(ok.usage,{input:35,output:12,cached:10,reasoning:4});
  assert.equal(ok.response_id_sha256,hash('resp_test'));
  assert.equal((await run(data.replace('"delta":"5"','"delta":"4"'))).sdk_diagnostic,'text_conflict');
  assert.equal((await run(data.replace('"total_tokens":47','"total_tokens":48'))).outcome,'invalid_stream');
});

test('SDK metadata stays opaque and cannot change the answer or usage',async()=>{
  const attrs={metadata:{text:'private_detail',usage:{total_tokens:1},role:'user',tools:[{}]},
    annotation:{text:'private_detail'},extra:[null,{nested:true}],annotation_index:-1,
    'Vendor-Tag':'private_detail',obfuscation:'x'.repeat(257),stamp:0.25};
  for (const [type,positions] of [['keepalive',[1,2,5,8]],['response.fixture.notice',[5]]]) {
    for (const pos of positions) {
      const insert=fields=>render([...frames.slice(0,pos),{type,...fields},...frames.slice(pos)]);
      const bare=await run(insert({}),{diagnostics:true});
      const r=await run(insert(attrs),{diagnostics:true});
      assert.equal(r.outcome,'matched');
      assert.equal(r.supplemental_events,1);
      assert.equal(r.sdk_observation,'completed_expected');
      assert.deepEqual(r,bare);
      assert.deepEqual(r.usage,{input:35,output:12,cached:10,reasoning:4});
      assert.equal((await run(insert(attrs).replaceAll('"5"','"4"'))).outcome,'mismatch');
    }
  }
});

test('opaque metadata cannot replace missing evidence or bypass wire bounds',async()=>{
  const notice={type:'keepalive',metadata:{text:'5',usage:frames.at(-1).response.usage}};
  const stream=render([...frames.slice(0,5),notice,...frames.slice(5)]);
  const noUsage=structuredClone(frames);
  delete noUsage.at(-1).response.usage;
  for (const [body,code] of [
    [render([...noUsage.slice(0,5),notice,...noUsage.slice(5)]),'usage'],
    [render([...frames.slice(0,5),notice,...frames.slice(5,-1)]),'completion'],
    [stream.replace('"text":"5","usage":','"text":"5","text":"5","usage":'),'event_json'],
    [stream.replace('"text":"5","usage":','"text":"'+'x'.repeat(32768)+'","usage":'),'stream_limit'],
    [stream.replace('"delta":"5"','"delta":"4"'),'text_conflict']
  ]) {
    const r=await run(body,{diagnostics:true});
    assert.equal(r.sdk_diagnostic,code);
    assert.equal(r.usage,undefined);
    assert.equal(r.outcome,'invalid_stream');
  }
});

test('SDK deltas must agree with terminal text even across multiple deltas',async()=>{
  const events=structuredClone(frames);
  events[5].text=events[6].part.text=events[7].item.content[0].text=
    events[8].response.output[0].content[0].text='55';
  events.splice(5,0,frames[4]);
  assert.equal((await run(render(events))).outcome,'mismatch');
  events[4].delta='4';
  assert.equal((await run(render(events))).sdk_diagnostic,'text_conflict');
});

test('optional SDK observation survives a local rejection without granting verification',async()=>{
  const sample=e=>render([...frames.slice(0,5),e,...frames.slice(5)]);
  const active={diagnostics:true};
  for (const attrs of [{valid:true},{annotation:{}},{metadata:{}}]) {
    const stream=sample({type:'keepalive',...attrs});
    assert.equal((await run(stream)).sdk_observation,undefined);
    const r=await run(stream,active);
    assert.equal(r.sdk_observation,'completed_expected');
    assert.equal(r.outcome,'matched');
  }
  for (const [data,code] of [
    [sample({type:'keepalive',text:'private_detail'}),'policy'],
    [sample({type:'response.fixture.notice',delta:'private_detail'}),'policy'],
    [sample({type:'keepalive',tool:'private_detail'}),'policy'],
    [good.replace('"delta":"5"','"delta":"4"'),'text_conflict'],
    [good+'data: [DONE]\n\ndata: private_detail\n\n','trailing_data'],
    [good.replace('"total_tokens":47','"total_tokens":48'),'verifier_rejected']
  ]) {
    const r=await run(data,active);
    assert.equal(r.sdk_observation,'completed_expected');
    assert.equal(r.sdk_diagnostic,code);
    assert.equal(r.outcome,'invalid_stream');
    assert.equal(r.usage,undefined);
    assert.equal(r.response_id_sha256,undefined);
  }
  assert.equal((await run(good.replaceAll('"5"','"4"'),active)).sdk_observation,'completed_other');
  assert.equal((await run(good+good,active)).sdk_observation,'multiple_completions');
  assert.equal((await run(render(frames.slice(0,-1)),active)).sdk_observation,'no_completion');
  assert.equal((await run(render([...prefix,failure,...frames.slice(2)]),active)).sdk_observation,'provider_failure');
  const missing=structuredClone(frames);
  missing.at(-1).response.output=[];
  assert.equal((await run(render(missing),active)).sdk_observation,'no_text');
  assert.equal((await run(good,{...active,complete:false})).sdk_observation,undefined);
  const {safeObservation}=await import('./provider-failure.mjs');
  for (const unsafe of ['private_detail','constructor',{},['completed_expected'],null])
    assert.equal(safeObservation(unsafe),null);
});

test('metadata rejections distinguish fixed categories and never release provider details',async()=>{
  const note={type:'response.fixture.notice'};
  const beat={type:'keepalive'};
  const {safeDiagnostic}=await import('./provider-failure.mjs');
  assert.equal(safeDiagnostic('metadata'),'metadata');
  for (const legacy of ['metadata_fields','metadata_payload','metadata_extension','metadata_value'])
    assert.equal(safeDiagnostic(legacy),legacy);
  assert.equal(safeDiagnostic('metadata_private_detail'),null);
  for (const [code,pos,events] of [
    ['metadata_position',2,[note]],['metadata_position',8,[note]],
    ['metadata_count',5,[beat,note,beat,note,beat]],
    ['metadata_type',5,[{type:'private_detail'}]],
    ['metadata_restricted',5,[{type:'response.function_call_arguments.delta'}]],
    ['metadata_restricted',2,[{type:'response.steer.accepted'}]],
    ...['delta','text','output_text','part','content','output','tool','tool_call','function_call',
      'arguments','model','status','role','refusal','incomplete_details','store',
      'input_tokens','output_tokens','total_tokens']
      .map(key=>['policy',5,[{...beat,[key]:'private_detail'}]]),
    ['identity',2,[{...beat,response_id:'private_detail'}]],
    ['identity',5,[{...beat,item_id:'private_detail'}]],
    ['policy',2,[{...beat,tools:[]}]],['policy',5,[{...beat,usage:{}}]],
    ['completion',0,[beat]],['completion',frames.length,[beat]]
  ]) {
    const r=await run(render([...frames.slice(0,pos),...events,...frames.slice(pos)]));
    assert.equal(r.sdk_diagnostic,code);
    assert.equal(safeDiagnostic(code),code);
    assert.equal(r.outcome,'invalid_stream');
    assert.equal(r.usage,undefined);
    assert.equal(r.response_id_sha256,undefined);
    assert.equal(r.supplemental_events,undefined);
  }
  const rejected=await run(render([...frames.slice(0,5),note,failure,...frames.slice(5)]));
  assert.equal(rejected.provider_failure.code,error.code);
  assert.equal(rejected.sdk_diagnostic,undefined);
});

test('SDK plan needs one complete text answer and trustworthy usage',async()=>{
  const change=fn=>{const a=structuredClone(frames);fn(a);return render(a);};
  const last=fn=>change(a=>fn(a.at(-1).response));
  for (const data of [
    change(a=>a.splice(4,4)), change(a=>a.splice(1,0,frames[0])),
    change(a=>a[5].text='4'), change(a=>a[6].part.text='4'),
    change(a=>a[7].item.content[0].text='4'), change(a=>a[7].item.id='different'),
    last(r=>r.output.push({type:'function_call'})), last(r=>r.output=[]),
    last(r=>r.output[0].content[0].type='refusal'), last(r=>r.output[0].role='user'),
    last(r=>r.output[0].content.push({type:'output_text',text:'5'})),
    last(r=>r.output_text='4'), last(r=>r.id='changed'), last(r=>r.store=true),
    last(r=>r.model='other'), last(r=>r.status='incomplete'), last(r=>r.error={}),
    last(r=>r.tools=[{type:'function'}]), last(r=>delete r.usage),
    last(r=>r.usage.input_tokens_details.cache_write_tokens=1),
    last(r=>r.usage.output_tokens_details.reasoning_tokens=13),
    last(r=>r.usage.input_tokens_details.cached_tokens=36),
    last(r=>r.usage.output_tokens=1.25), last(r=>r.usage.input_tokens=Number.MAX_SAFE_INTEGER+1),
    good.replace('"sequence_number":5','"sequence_number":6'),
    good.replace('"delta":"5"','"de\\u006cta":"4","delta":"5"'),
    good.replace('data: ','event: error\ndata: '),good.trimEnd(),good+'data: [DONE]\n\ndata: [DONE]\n\n'
  ]) {
    const r=await run(data);
    assert.equal(r.outcome,'invalid_stream');
    assert.equal(r.usage,undefined);
    assert.equal(r.response_id_sha256,undefined);
  }
});

test('SDK plan preserves the first usage failure despite later apparent success',async()=>{
  const code='subscription_sharing_usage_limit_exceeded';
  for (const event of [{type:'error',code},{type:'response.failed',response:{error:{code}}}]) {
    const r=await run(render([...frames.slice(0,5),event,...frames.slice(5)]));
    assert.equal(r.provider_failure.code,code);
    assert.equal(r.usage,undefined);
    assert.equal(r.outcome,'invalid_stream');
  }
  const http=await run(JSON.stringify({error:{code}}),{status:429});
  assert.equal(http.outcome,'rate_limited');
  assert.equal(http.provider_failure.code,code);
});

test('only the normalized record reaches the Rust plan verifier',async t=>{
  const {default:child}=await import('node:child_process');
  const original=child.spawnSync;
  const seen=[];
  const stub=t.mock.method(child,'spawnSync',(file,args,options)=>{
    seen.push({args,record:JSON.parse(options.input.toString())});
    return original(file,args,options);
  });
  syncBuiltinESMExports();
  try {
    const a=structuredClone(frames);
    for (const event of a) if ('output_index' in event) event.output_index=1;
    const item={type:'reasoning',id:'opaque',summary:[],encrypted_content:'private_detail'};
    a.at(-1).response.output.unshift(item);
    a.splice(2,0,{type:'response.output_item.added',output_index:0,item},
      {type:'response.output_item.done',output_index:0,item});
    assert.equal((await run(render(a))).outcome,'matched');
    assert.equal(seen.length,1);
    assert.deepEqual(seen[0].args,['--sdk-answer']);
    assert.doesNotMatch(JSON.stringify(seen),/data:|response\.created|private_detail|disposable-access/);
    assert.equal(seen[0].record.text,'5');
    a[3].item={...item,summary:[{text:'private_detail'}]};
    assert.equal((await run(render(a))).outcome,'invalid_stream');
    assert.equal(seen.length,1);
  } finally {
    stub.mock.restore();
    syncBuiltinESMExports();
  }
});

test('a final snapshot cannot replace missing or duplicate item evidence',async()=>{
  for (const mutate of [
    a=>a.splice(7,1), a=>a.splice(7,0,frames[7]), a=>a.splice(2,0,frames[2]),
    a=>a.splice(4,0,...a.splice(1,1)), a=>a[4].item={type:'function_call',name:'private_detail'}
  ]) {
    const a=structuredClone(frames);
    mutate(a);
    const r=await run(render(a));
    assert.equal(r.outcome,'invalid_stream');
    assert.ok(['completion','policy'].includes(r.sdk_diagnostic));
    assert.equal(r.usage,undefined);
  }
  const named=frames.map(e=>'event: '+e.type+'\ndata: '+JSON.stringify(e)+'\n\n').join('');
  assert.equal((await run(named)).outcome,'matched');
});

test('SDK errors and disagreement with the original events cannot release an answer',async t=>{
  const {Responses}=await import('openai/resources/responses/responses');
  const original=Responses.prototype.create;
  let calls=0;
  t.mock.method(Responses.prototype,'create',async function(...args) {
    const source=await original.apply(this,args);
    calls++;
    return (async function*(){
      for await (const e of source) {
        if (calls===1) throw Error('private_detail');
        if (calls===2 && e.type==='response.completed') e.response.output_text='private_detail';
        if (calls===3 && e.type==='response.output_text.delta') continue;
        yield e;
      }
    })();
  });
  const first=await run(good,{diagnostics:true});
  assert.equal(first.sdk_observation,'sdk_error');
  assert.equal(first.sdk_diagnostic,'sdk_stream');
  assert.equal((await run(good)).sdk_diagnostic,'sdk_disagreement');
  assert.equal((await run(good)).sdk_diagnostic,'sdk_disagreement');
  assert.equal((await run(good)).outcome,'matched');
  assert.equal(calls,4);
});

test('offline stage codes distinguish wire, policy, completion, text, usage and verification',async()=>{
  const mutate=fn=>{const a=structuredClone(frames);fn(a);return render(a);};
  for (const [code,body] of [
    ['body',''],['framing',good.trimEnd()],['event_json','data: private_detail\n\n'],
    ['trailing_data',good+'data: [DONE]\n\ndata: private_detail\n\n'],
    ['stream_limit','data: '+'x'.repeat(32769)+'\n\n'],
    ['stream_limit',mutate(a=>{
      a[4].delta='é'.repeat(2048);
      a.splice(5,0,frames[4]);
    })],
    ['sequence',good.replace('"sequence_number":5','"sequence_number":6')],
    ['identity',good.replace('gpt-6.3-astra','private_detail')],
    ['completion',render(frames.slice(0,-1))],
    ['policy',mutate(a=>a.splice(5,0,{type:'response.fixture.notice',text:'private_detail'}))],
    ['text_conflict',good.replace('"delta":"5"','"delta":"4"')],
    ['policy',mutate(a=>a.at(-1).response.tools=[{}])],
    ['output',mutate(a=>a.at(-1).response.output[0].type='function_call')],
    ['usage',mutate(a=>delete a.at(-1).response.usage)],
    ['verifier_rejected',good.replace('"total_tokens":47','"total_tokens":48')],
  ]) {
    const r=await run(body);
    assert.equal(r.sdk_diagnostic,code,code);
    assert.equal(r.outcome,'invalid_stream');
    assert.equal(r.usage,undefined);
    assert.equal(r.response_id_sha256,undefined);
  }
  const {safeDiagnostic}=await import('./provider-failure.mjs');
  for (const code of ['private_detail','constructor',{},['sequence'],null])
    assert.equal(safeDiagnostic(code),null);
  const first=await run(render([...prefix,failure,...frames.slice(2)]));
  assert.equal(first.provider_failure.code,error.code);
  assert.equal(first.sdk_diagnostic,undefined);
});

test('verifier process and output errors remain distinct without releasing text',async t=>{
  const {default:child}=await import('node:child_process');
  const stub=t.mock.method(child,'spawnSync',()=>({status:null,error:Error('private_detail')}));
  syncBuiltinESMExports();
  try {
    assert.equal((await run(good)).sdk_diagnostic,'verifier_unavailable');
    stub.mock.mockImplementation(()=>({status:0,stdout:'private_detail'}));
    assert.equal((await run(good)).sdk_diagnostic,'verifier_output');
  } finally {
    stub.mock.restore();
    syncBuiltinESMExports();
  }
});

test('bad ID and network loss cannot trigger another attempt',async()=>{
  let calls=0;
  const send=provider('plan',async()=>{calls++;throw Error('private_detail');});
  await assert.rejects(send(token,'bad'),/invalid_client_request_id/);
  assert.equal(calls,0);
  assert.deepEqual(await send(token,id),{outcome:'transport'});
  assert.equal(calls,1);
});

test('sanitized SDK failure survives an encrypted receipt and cannot be replayed',async()=>{
  const at=n=>import(pathToFileURL(path.join(tmp,n)));
  const {installReturning,withStore}=await at('store.mjs');
  const {SCOPES}=await at('protocol.mjs');
  const {qualify}=await at('qualification.mjs');
  const pass=Buffer.from('strictly disposable passphrase');
  const dir=path.join(tmp,'account');
  installReturning(dir,pass,'oaiapp_fixture','fixture',{records:3,retained_planning_units:3072,
    provider_usage:'unknown',chain_sha256:'a'.repeat(64)});
  const now=Math.floor(Date.now()/1000);
  await withStore(dir,pass,s=>s.save({...s.profile,status:'active',access_token:token,
    refresh_token:'private_detail',id_token:'fixture-id',nonce:'fixture',scopes:SCOPES,
    saved_at:now,expires_at:now+3600}));
  let calls=0;
  const send=provider('basic',async()=>{
    calls++;
    assert.ok(fs.existsSync(path.join(dir,'qualification-intent.json')));
    return {headersDistinct:{},statusCode:200,rawTrailers:[],complete:true,destroy(){},
      async *[Symbol.asyncIterator](){yield Buffer.from(render([...prefix,failure,frames.at(-1)]));}};
  });
  const operation={confirm:r=>r.approval_sha256,send};
  const receipt=await qualify(dir,pass,operation);
  assert.deepEqual(receipt.provider_failure,{kind:'response.failed',status:200,code:error.code,param:error.param});
  assert.equal(receipt.usage_status,'unknown');
  assert.equal(receipt.retained_units,1050000);
  assert.equal(receipt.verified,false);
  assert.equal(receipt.authorized_requests,0);
  assert.doesNotMatch(JSON.stringify(receipt),/private_detail|disposable-access|msg_test|resp_test/);
  assert.deepEqual(await qualify(dir,pass),receipt);
  await assert.rejects(qualify(dir,pass,operation),/already_consumed/);
  assert.equal(calls,1);
});

test('default HTTPS path writes only the approved body and binds the deadline',async t=>{
  // Stub the TLS boundary before calling the real sender. No DNS or sockets.
  let writes=0,seen;
  const stub=t.mock.method(https,'request',(url,options,respond)=>{
    const req=new EventEmitter();
    req.end=body=>{
      writes++;
      seen={url,options,body};
      respond({headersDistinct:{},statusCode:200,rawTrailers:[],complete:true,destroy(){},
        async *[Symbol.asyncIterator](){yield Buffer.from(good);}});
    };
    return req;
  });
  syncBuiltinESMExports();
  try {
    const answer=await provider('plan')(token,id);
    assert.equal(answer.outcome,'matched');
    assert.equal(writes,1);
    assert.equal(seen.url,preview().proposal.destination);
    assert.equal(hash(seen.body),'a49e66054add723e9539fa843274f3d2f58c6d8426989a004b282099f5f3ca79');
    assert.equal(seen.options.agent,false);
    assert.equal(seen.options.rejectUnauthorized,true);
    assert.equal(seen.options.minVersion,'TLSv1.2');
    assert.ok(seen.options.signal instanceof AbortSignal);
  } finally {
    stub.mock.restore();
    syncBuiltinESMExports();
  }
});

test('SDK decisions bind the exact preceding receipts and permit only one reviewed send each',async t=>{
  const at=n=>import(pathToFileURL(path.join(tmp,n)));
  const {installReturning,withStore}=await at('store.mjs');
  const {SCOPES}=await at('protocol.mjs');
  const {qualify,diagnoseMedia,streamCheck,planCheck,evidenceCheck,sdkCheck,recoveryCheck,nativeCheck,finalCheck,metadataCheck,snapshotCheck,probeCheck,endToEndCheck}=await at('qualification.mjs');
  const pass=Buffer.from('disposable sdk policy passphrase');
  const dir=path.join(tmp,'sdk-history');
  installReturning(dir,pass,'oaiapp_fixture','fixture',{records:3,retained_planning_units:3072,
    provider_usage:'unknown',chain_sha256:'a'.repeat(64)});
  let now=Date.now();
  t.mock.method(Date,'now',()=>now);
  const created=Math.floor(now/1000);
  await withStore(dir,pass,s=>s.save({...s.profile,status:'active',access_token:token,
    refresh_token:'private_detail',id_token:'fixture-id',nonce:'fixture',scopes:SCOPES,
    saved_at:created,expires_at:created+3600}));
  const copy=name=>{
    const d=path.join(tmp,name);
    fs.cpSync(dir,d,{recursive:true,force:false,errorOnExist:true});
    return d;
  };
  const prepare=s=>s.profile;
  const approve=r=>r.approval_sha256;
  const prior=send=>({prepare,confirm:approve,send,limit:2});
  const media={http_status:200,content_type:'absent',content_encoding:'absent',request_id:'absent'};
  const invalid={outcome:'invalid_stream',media_diagnostic:{...media,inspection:'invalid_stream'}};
  const detail={reason:'unsupported',body_hint:'sse_like',stage:'part',event_class:'other',
    item_class:'none',validated_events:5};
  await qualify(dir,pass,prior(()=>({outcome:'media'})));
  await diagnoseMedia(dir,pass,prior(()=>({outcome:'media',media_diagnostic:media})));
  await streamCheck(dir,pass,prior(()=>invalid));
  await streamCheck(dir,pass,prior(()=>({...invalid,decoder_diagnostic:detail})));
  const plan={...invalid,decoder_diagnostic:{...detail,stage:'in_progress',validated_events:2}};
  await planCheck(dir,pass,prior(()=>plan));
  let surprises=0;
  const deny=()=>{surprises++;throw Error('unexpected operation');};
  const blocked={prepare:deny,confirm:deny,send:deny};
  await assert.rejects(sdkCheck(dir,pass,blocked),/closed_evidence_rejection_required/);
  const other=copy('different-ninth');
  await evidenceCheck(other,pass,prior(()=>plan));
  await assert.rejects(sdkCheck(other,pass,blocked),/closed_evidence_rejection_required/);
  const ninth={...plan,observation:{decoder_diagnostic:{reason:'protocol',body_hint:'sse_like',
    stage:'terminal',event_class:'unparsed',item_class:'none',validated_events:4}}};
  await evidenceCheck(dir,pass,prior(()=>ninth));
  const failed=copy('sdk-failed');
  const limited=copy('sdk-limited');
  const changed=copy('sdk-changed');
  const names=fs.readdirSync(dir);
  const history=()=>names.map(n=>fs.readFileSync(path.join(dir,n)));
  const saved=history();
  const status=await sdkCheck(dir,pass);
  assert.equal(status.state,'unused');
  assert.equal(status.authorized_requests,0);
  assert.equal(status.prior_records,9);
  assert.equal(status.prior_retained_units,6303072);
  assert.deepEqual(status.previous.observation,ninth.observation);
  const declined=await sdkCheck(dir,pass,{prepare,send:deny,confirm:r=>{
    assert.equal(r.purpose,'sdk_qualification');
    assert.equal(r.model_listed,true);
    assert.equal(r.limits.new_calls,1);
    assert.equal(r.limits.aggregate_calls,10);
    assert.equal(r.limits.aggregate_planning_units,7353072);
    assert.equal(r.limits.incremental_spend,0);
    assert.equal(r.limits.app_credits,false);
    assert.equal(r.proposal.retries,0);
    assert.equal(r.proposal.tools,0);
    assert.equal(r.body_sha256,'a49e66054add723e9539fa843274f3d2f58c6d8426989a004b282099f5f3ca79');
    return 'EVIDENCE';
  }});
  assert.equal(declined.state,'not_approved');
  await assert.rejects(sdkCheck(dir,pass,blocked),/review_in_progress/);
  now+=121000;
  await assert.rejects(sdkCheck(changed,pass,{prepare,send:deny,confirm:r=>{
    fs.unlinkSync(path.join(changed,'qualification-evidence-receipt.json'));
    return approve(r);
  }}),/journal_conflict/);
  let calls=0;
  const operation=(d,wire)=>({prepare,confirm:approve,send:provider('plan',async()=>{
    calls++;
    assert.ok(fs.existsSync(path.join(d,'qualification-sdk-intent.json')));
    return {headersDistinct:{},statusCode:200,rawTrailers:[],complete:true,destroy(){},
      async *[Symbol.asyncIterator](){yield Buffer.from(wire);}};
  })});
  const done=await sdkCheck(dir,pass,operation(dir,good));
  assert.equal(done.completion_confirmed,true);
  assert.equal(done.verified,false);
  assert.equal(done.usage_status,'reported');
  assert.equal(done.retained_units,47);
  assert.equal(done.authorized_requests,0);
  assert.equal((await sdkCheck(dir,pass)).completion_confirmed,true);
  await assert.rejects(sdkCheck(dir,pass,blocked),/sdk_closed_check_status/);
  assert.equal((await evidenceCheck(dir,pass)).state,'closed');
  assert.deepEqual(history(),saved);
  const bad=await sdkCheck(failed,pass,operation(failed,render([...prefix,failure,frames.at(-1)])));
  assert.equal(bad.completion_confirmed,false);
  assert.equal(bad.provider_failure.code,error.code);
  assert.equal(bad.retained_units,1050000);
  assert.equal(bad.usage_status,'unknown');
  assert.deepEqual((await sdkCheck(failed,pass)).provider_failure,bad.provider_failure);
  assert.doesNotMatch(JSON.stringify(bad),/private_detail|disposable-access|resp_test/);
  fs.unlinkSync(path.join(failed,'qualification-sdk-receipt.json'));
  assert.equal((await sdkCheck(failed,pass)).state,'interrupted');
  await assert.rejects(sdkCheck(failed,pass,blocked),/sdk_closed_check_status/);
  assert.equal(surprises,0);
  assert.equal(calls,2); // One each in two independent disposable histories.
  const reject={...blocked,includedOnly:true};
  await assert.rejects(recoveryCheck(dir,pass,reject),/closed_sdk_limit_required/);
  await assert.rejects(recoveryCheck(failed,pass,reject),/closed_sdk_limit_required/);
  const code='subscription_sharing_usage_limit_exceeded';
  const wire=render([...prefix,{type:'error',code,message:'private_detail'}]);
  // Reconstruct the old sealed rejection, including its independent decoder
  // diagnostic. The current SDK path must never synthesize a past parser stage.
  const historical=operation(limited,wire);
  const {verifyBody}=await at('qualification-http.mjs');
  const limit=await sdkCheck(limited,pass,{...historical,send:async (...args)=>{
    const reply=await historical.send(...args);
    assert.equal(reply.provider_failure.code,code);
    assert.equal(reply.usage,undefined);
    assert.equal(reply.decoder_diagnostic,undefined);
    return {...reply,...verifyBody(Buffer.from(wire),'plan')};
  }});
  assert.equal(limit.state,'closed');
  assert.equal(limit.usage_state,'paused');
  assert.equal(limit.pause_reason,'usage_limit');
  assert.equal((await sdkCheck(limited,pass)).pause_reason,'usage_limit');
  assert.equal(calls,3);
  const files=fs.readdirSync(limited);
  const sealed=()=>files.map(n=>hash(fs.readFileSync(path.join(limited,n))));
  const before=sealed();
  const paused=await recoveryCheck(limited,pass);
  assert.equal(paused.state,'unused');
  assert.equal(paused.usage_state,'paused');
  assert.equal(paused.authorized_requests,0);
  assert.equal(paused.prior_records,10);
  assert.equal(paused.prior_retained_units,7353072);
  assert.deepEqual(paused.previous.provider_failure,{kind:'error',status:200,code,param:null});
  await assert.rejects(recoveryCheck(limited,pass,blocked),/included_usage_check_required/);
  const recovery={includedOnly:true,prepare,confirm:approve,send:deny};
  // The earlier build emitted a rejection at the content part. Reuse
  // the authenticated ten-record fixture, never a live journal.
  const native=path.join(tmp,'native');
  fs.cpSync(limited,native,{recursive:true});
  const declinedAgain=await recoveryCheck(limited,pass,{...recovery,confirm:r=>{
    assert.equal(r.purpose,'usage_recovery');
    assert.equal(r.limits.aggregate_calls,11);
    assert.equal(r.limits.aggregate_planning_units,8403072);
    assert.equal(r.limits.app_credits,false);
    assert.equal(r.limits.app_limit_below_100_percent,true);
    assert.equal(r.proposal.retries,0);
    assert.equal(r.proposal.incremental_spend,0);
    return null;
  }});
  assert.equal(declinedAgain.usage_state,'paused');
  await assert.rejects(recoveryCheck(limited,pass,reject),/review_in_progress/);
  now+=121000;
  const repeat=path.join(tmp,'repeat-limit');
  fs.cpSync(limited,repeat,{recursive:true});
  const resume=(d,data)=>recoveryCheck(d,pass,{...recovery,send:provider('plan',async()=>{
    calls++;
    assert.ok(fs.existsSync(path.join(d,'qualification-recovery-intent.json')));
    return {headersDistinct:{},statusCode:200,rawTrailers:[],complete:true,destroy(){},
      async *[Symbol.asyncIterator](){yield Buffer.from(data);}};
  })});
  const again=await resume(repeat,wire);
  assert.equal(again.usage_state,'paused');
  assert.equal(again.state,'closed');
  assert.equal(again.retained_units,1050000);
  await assert.rejects(recoveryCheck(repeat,pass,reject),/recovery_closed_check_status/);
  const answer=await resume(limited,good);
  assert.equal(answer.completion_confirmed,true);
  assert.equal(answer.usage_state,undefined);
  assert.equal(answer.retained_units,47);
  assert.deepEqual(await recoveryCheck(limited,pass),
    Object.fromEntries(Object.entries(answer).filter(([k])=>k!=='model_listed')));
  assert.deepEqual(sealed(),before);
  await assert.rejects(recoveryCheck(limited,pass,reject),/recovery_closed_check_status/);
  fs.unlinkSync(path.join(limited,'qualification-recovery-receipt.json'));
  assert.equal((await recoveryCheck(limited,pass)).state,'interrupted');
  await assert.rejects(recoveryCheck(limited,pass,reject),/recovery_closed_check_status/);
  assert.equal(calls,5);
  assert.equal(surprises,0);

  // A different eleventh result or a missing receipt must stop before discovery.
  await assert.rejects(nativeCheck(repeat,pass,reject),/closed_recovery_rejection_required/);
  await assert.rejects(nativeCheck(limited,pass,reject),/closed_recovery_rejection_required/);
  await recoveryCheck(native,pass,{...recovery,send:()=>({...invalid,decoder_diagnostic:detail})});
  const finalDir=path.join(tmp,'final-response');
  fs.cpSync(native,finalDir,{recursive:true});
  const originals=fs.readdirSync(native);
  const signature=()=>originals.map(n=>hash(fs.readFileSync(path.join(native,n))));
  const priorSignature=signature();
  const rejectedNative=path.join(tmp,'closed-native');
  fs.cpSync(native,rejectedNative,{recursive:true});
  const badNative=await nativeCheck(rejectedNative,pass,{...recovery,confirm:approve,
    send:async()=>({...await run(good.trimEnd()),exception:'private_detail'})});
  assert.equal(badNative.sdk_diagnostic,'framing');
  assert.equal(badNative.state,'closed');
  assert.equal(badNative.retained_units,1050000);
  assert.equal(badNative.completion_confirmed,false);
  assert.equal(badNative.usage_status,'unknown');
  assert.doesNotMatch(JSON.stringify(badNative),/private_detail/);
  assert.equal((await nativeCheck(rejectedNative,pass)).sdk_diagnostic,'framing');
  await assert.rejects(nativeCheck(rejectedNative,pass,reject),/native_closed_check_status/);
  const status24c=await nativeCheck(native,pass);
  assert.equal(status24c.state,'unused');
  assert.equal(status24c.purpose,'native_answer');
  assert.equal(status24c.prior_records,11);
  assert.equal(status24c.prior_retained_units,8403072);
  assert.equal(status24c.authorized_requests,0);
  assert.deepEqual(status24c.previous.decoder_diagnostic,detail);
  assert.equal(status24c.preview.reserved_units,1050000);
  assert.equal(status24c.preview.limits.aggregate_calls,12);
  assert.equal(status24c.preview.limits.aggregate_planning_units,9453072);
  assert.equal(status24c.preview.limits.app_credits,false);
  assert.equal(status24c.preview.limits.app_limit_below_100_percent,true);
  assert.equal(status24c.preview.limits.new_calls,1);
  assert.equal(status24c.preview.limits.incremental_spend,0);
  assert.deepEqual(status24c.preview.proposal,preview().proposal);
  assert.doesNotMatch(JSON.stringify(status24c),/approval_sha256|request_headers|disposable-access/);
  await assert.rejects(nativeCheck(native,pass,blocked),/included_usage_check_required/);
  const refused=await nativeCheck(native,pass,{...recovery,confirm:()=>null});
  assert.equal(refused.state,'not_approved');
  assert.deepEqual(signature(),priorSignature);
  assert.equal(fs.existsSync(path.join(native,'qualification-native-intent.json')),false);
  await assert.rejects(nativeCheck(native,pass,reject),/review_in_progress/);
  now+=121000;
  const conflict=path.join(tmp,'native-conflict');
  fs.cpSync(native,conflict,{recursive:true});
  await assert.rejects(nativeCheck(conflict,pass,{...recovery,confirm:r=>{
    fs.unlinkSync(path.join(conflict,'qualification-recovery-receipt.json'));
    return approve(r);
  }}),/journal_conflict/);
  const data=render([...frames.slice(0,5),{type:'response.fixture.notice'},...frames.slice(5)]);
  const completed=await nativeCheck(native,pass,{...recovery,confirm:r=>{
    assert.deepEqual(r.proposal,status24c.preview.proposal);
    assert.deepEqual(r.limits,status24c.preview.limits);
    return approve(r);
  },send:provider('plan',async()=>{
    calls++;
    assert.ok(fs.existsSync(path.join(native,'qualification-native-intent.json')));
    return {headersDistinct:{},statusCode:200,rawTrailers:[],complete:true,destroy(){},
      async *[Symbol.asyncIterator](){yield Buffer.from(data);}};
  })});
  assert.equal(completed.state,'closed');
  assert.equal(completed.completion_confirmed,true);
  assert.equal(completed.verified,false);
  assert.equal(completed.supplemental_events,1);
  assert.equal(completed.retained_units,47);
  assert.equal((await nativeCheck(native,pass)).completion_confirmed,true);
  assert.equal((await recoveryCheck(native,pass)).state,'closed');
  await assert.rejects(nativeCheck(native,pass,reject),/native_closed_check_status/);
  fs.unlinkSync(path.join(native,'qualification-native-receipt.json'));
  const lost=await nativeCheck(native,pass);
  assert.equal(lost.state,'interrupted');
  assert.equal(lost.retained_units,1050000);
  await assert.rejects(nativeCheck(native,pass,reject),/native_closed_check_status/);
  assert.deepEqual(signature(),priorSignature);
  assert.equal(calls,6);
  assert.equal(surprises,0);

  // Only the original, undiagnosed native rejection can precede this decision.
  await assert.rejects(finalCheck(native,pass,reject),/closed_native_rejection_required/);
  await assert.rejects(finalCheck(rejectedNative,pass,reject),/closed_native_rejection_required/);
  await nativeCheck(finalDir,pass,{...recovery,send:()=>invalid});
  const finalFiles=fs.readdirSync(finalDir);
  const originalHashes=()=>finalFiles.map(n=>hash(fs.readFileSync(path.join(finalDir,n))));
  const finalSaved=originalHashes();
  const offline=await finalCheck(finalDir,pass);
  assert.equal(offline.purpose,'final_response');
  assert.equal(offline.state,'unused');
  assert.equal(offline.prior_records,12);
  assert.equal(offline.prior_retained_units,9453072);
  assert.equal(offline.prior_provider_usage,'unknown');
  assert.equal(offline.authorized_requests,0);
  assert.equal(offline.previous.sdk_diagnostic,undefined);
  assert.equal(offline.preview.reserved_units,1050000);
  assert.deepEqual(offline.preview.proposal,preview().proposal);
  assert.deepEqual(offline.preview.limits,{...status24c.preview.limits,
    policy:'personal-plan-final-once-v1',task:'final_response',aggregate_calls:13,
    aggregate_planning_units:10503072});
  assert.doesNotMatch(JSON.stringify(offline),/approval_sha256|request_headers|disposable-access/);
  assert.deepEqual(fs.readdirSync(finalDir).sort(),[...finalFiles].sort());
  await assert.rejects(finalCheck(finalDir,pass,blocked),/included_usage_check_required/);
  const no=await finalCheck(finalDir,pass,{...recovery,confirm:()=>null});
  assert.equal(no.state,'not_approved');
  assert.equal(fs.existsSync(path.join(finalDir,'qualification-final-intent.json')),false);
  await assert.rejects(finalCheck(finalDir,pass,reject),/review_in_progress/);
  now+=121000;
  const finalChanged=path.join(tmp,'final-changed');
  fs.cpSync(finalDir,finalChanged,{recursive:true});
  await assert.rejects(finalCheck(finalChanged,pass,{...recovery,confirm:r=>{
    fs.unlinkSync(path.join(finalChanged,'qualification-native-receipt.json'));
    return approve(r);
  }}),/journal_conflict/);
  // Exercise the exact legacy shape and the refined code in separate stores.
  for (const code of ['metadata','metadata_fields']) {
    const copyDir=path.join(tmp,'receipt-'+code);
    fs.cpSync(finalDir,copyDir,{recursive:true});
    // These sealed codes predate the SDK snapshot path.
    const failed=await finalCheck(copyDir,pass,{...recovery,send:async()=>
      ({...invalid,sdk_diagnostic:code})});
    assert.equal(failed.sdk_diagnostic,code);
    assert.equal(failed.state,'closed');
    assert.equal(failed.usage_status,'unknown');
    assert.equal(failed.retained_units,1050000);
    assert.equal(failed.completion_confirmed,false);
    assert.equal(failed.authorized_requests,0);
    assert.equal((await finalCheck(copyDir,pass)).sdk_diagnostic,code);
    await assert.rejects(finalCheck(copyDir,pass,reject),/final_closed_check_status/);
  }
  const finalReceipt=await finalCheck(finalDir,pass,{...recovery,confirm:r=>{
    assert.deepEqual(r.proposal,offline.preview.proposal);
    assert.deepEqual(r.limits,offline.preview.limits);
    return approve(r);
  },send:provider('plan',async()=>{
    calls++;
    assert.ok(fs.existsSync(path.join(finalDir,'qualification-final-intent.json')));
    return {headersDistinct:{},statusCode:200,rawTrailers:[],complete:true,destroy(){},
      async *[Symbol.asyncIterator](){yield Buffer.from(data);}};
  })});
  assert.equal(finalReceipt.state,'closed');
  assert.equal(finalReceipt.completion_confirmed,true);
  assert.equal(finalReceipt.verified,false);
  assert.equal(finalReceipt.retained_units,47);
  assert.equal((await finalCheck(finalDir,pass)).completion_confirmed,true);
  assert.equal((await nativeCheck(finalDir,pass)).state,'closed');
  await assert.rejects(finalCheck(finalDir,pass,reject),/final_closed_check_status/);
  fs.unlinkSync(path.join(finalDir,'qualification-final-receipt.json'));
  const interrupted=await finalCheck(finalDir,pass);
  assert.equal(interrupted.state,'interrupted');
  assert.equal(interrupted.retained_units,1050000);
  await assert.rejects(finalCheck(finalDir,pass,reject),/final_closed_check_status/);
  assert.deepEqual(originalHashes(),finalSaved);
  assert.equal(calls,7);
  assert.equal(surprises,0);

  // Only a closed, generic metadata rejection may precede this one-use decision.
  const metadataDir=path.join(tmp,'receipt-metadata');
  await assert.rejects(metadataCheck(finalDir,pass,reject),/closed_final_metadata_required/);
  await assert.rejects(metadataCheck(path.join(tmp,'receipt-metadata_fields'),pass,reject),
    /closed_final_metadata_required/);
  const priorFiles=fs.readdirSync(metadataDir).sort();
  const fingerprint=()=>priorFiles.map(n=>hash(fs.readFileSync(path.join(metadataDir,n))));
  const unchanged=fingerprint();
  const metaStatus=await metadataCheck(metadataDir,pass);
  assert.equal(metaStatus.state,'unused');
  assert.equal(metaStatus.purpose,'metadata_check');
  assert.equal(metaStatus.previous.sdk_diagnostic,'metadata');
  assert.equal(metaStatus.prior_records,13);
  assert.equal(metaStatus.prior_retained_units,10503072);
  assert.equal(metaStatus.prior_provider_usage,'unknown');
  assert.equal(metaStatus.authorized_requests,0);
  assert.deepEqual(metaStatus.preview,{...offline.preview,limits:{...offline.preview.limits,
    policy:'personal-plan-metadata-once-v1',task:'metadata_check',aggregate_calls:14,
    aggregate_planning_units:11553072}});
  assert.doesNotMatch(JSON.stringify(metaStatus),/approval_sha256|request_headers|disposable-access/);
  assert.deepEqual(fs.readdirSync(metadataDir).sort(),priorFiles);
  await assert.rejects(metadataCheck(metadataDir,pass,blocked),/included_usage_check_required/);
  const decline=await metadataCheck(metadataDir,pass,{...recovery,confirm:()=>null});
  assert.equal(decline.state,'not_approved');
  assert.equal(fs.existsSync(path.join(metadataDir,'qualification-metadata-intent.json')),false);
  await assert.rejects(metadataCheck(metadataDir,pass,reject),/review_in_progress/);
  now+=121000;
  const tampered=path.join(tmp,'changed-final');
  fs.cpSync(metadataDir,tampered,{recursive:true});
  await assert.rejects(metadataCheck(tampered,pass,{...recovery,confirm:r=>{
    fs.unlinkSync(path.join(tampered,'qualification-final-receipt.json'));
    return approve(r);
  }}),/journal_conflict/);

  // Reopen an original fourteen-attempt rejection without reclassifying it.
  const closedDir=path.join(tmp,'closed-metadata');
  fs.cpSync(metadataDir,closedDir,{recursive:true});
  const different=path.join(tmp,'different-fields');
  fs.cpSync(closedDir,different,{recursive:true});
  const originalFailure=await metadataCheck(closedDir,pass,{...recovery,send:async()=>
    ({...invalid,sdk_diagnostic:'metadata_fields'})});
  const closedStatus=await metadataCheck(closedDir,pass);
  assert.deepEqual({...closedStatus,model_listed:true},originalFailure);
  assert.equal(closedStatus.sdk_diagnostic,'metadata_fields');
  assert.equal(closedStatus.prior_records+1,14);
  assert.equal(closedStatus.prior_retained_units+closedStatus.retained_units,11553072);
  assert.equal(closedStatus.authorized_requests,0);
  await assert.rejects(metadataCheck(closedDir,pass,reject),/metadata_closed_check_status/);

  // Rehearse a keepalive outside text. The legacy code does not identify the actual event.
  const heartbeat=render([...frames.slice(0,2),{type:'keepalive'},...frames.slice(2)]);
  const checked=await metadataCheck(metadataDir,pass,{...recovery,confirm:r=>{
    assert.deepEqual(r.proposal,metaStatus.preview.proposal);
    assert.deepEqual(r.limits,metaStatus.preview.limits);
    return approve(r);
  },send:provider('plan',async()=>{
    calls++;
    assert.ok(fs.existsSync(path.join(metadataDir,'qualification-metadata-intent.json')));
    return {headersDistinct:{},statusCode:200,rawTrailers:[],complete:true,destroy(){},
      async *[Symbol.asyncIterator](){yield Buffer.from(heartbeat);}};
  })});
  assert.equal(checked.state,'closed');
  assert.equal(checked.completion_confirmed,true);
  assert.equal(checked.verified,false);
  assert.equal(checked.supplemental_events,1);
  assert.equal(checked.retained_units,47);
  assert.equal((await metadataCheck(metadataDir,pass)).completion_confirmed,true);
  assert.equal((await finalCheck(metadataDir,pass)).sdk_diagnostic,'metadata');
  await assert.rejects(metadataCheck(metadataDir,pass,reject),/metadata_closed_check_status/);
  fs.unlinkSync(path.join(metadataDir,'qualification-metadata-receipt.json'));
  const missing=await metadataCheck(metadataDir,pass);
  assert.equal(missing.state,'interrupted');
  assert.equal(missing.retained_units,1050000);
  await assert.rejects(metadataCheck(metadataDir,pass,reject),/metadata_closed_check_status/);
  assert.deepEqual(fingerprint(),unchanged);
  assert.equal(calls,8);
  assert.equal(surprises,0);

  // A missing metadata receipt and a different sealed diagnosis both stop
  // before discovery. No later policy can reopen a consumed decision.
  await assert.rejects(snapshotCheck(metadataDir,pass,reject),/closed_metadata_fields_required/);
  await metadataCheck(different,pass,{...recovery,send:async()=>
    ({...invalid,sdk_diagnostic:'metadata_value'})});
  await assert.rejects(snapshotCheck(different,pass,reject),/closed_metadata_fields_required/);

  const earlier=fs.readdirSync(closedDir).sort();
  const hashes=()=>earlier.map(n=>hash(fs.readFileSync(path.join(closedDir,n))));
  const original=hashes();
  const snapshotStatus=await snapshotCheck(closedDir,pass);
  assert.equal(snapshotStatus.state,'unused');
  assert.equal(snapshotStatus.purpose,'snapshot_check');
  assert.equal(snapshotStatus.authorized_requests,0);
  assert.equal(snapshotStatus.prior_records,14);
  assert.equal(snapshotStatus.prior_provider_usage,'unknown');
  assert.equal(snapshotStatus.prior_retained_units,11553072);
  assert.equal(snapshotStatus.previous.sdk_diagnostic,'metadata_fields');
  assert.deepEqual(snapshotStatus.preview,{...metaStatus.preview,limits:{...metaStatus.preview.limits,
    policy:'personal-plan-snapshot-once-v1',task:'snapshot_check',aggregate_calls:15,
    aggregate_planning_units:12603072}});
  assert.doesNotMatch(JSON.stringify(snapshotStatus),/approval_sha256|request_headers|disposable-access/);
  assert.deepEqual(fs.readdirSync(closedDir).sort(),earlier);
  assert.deepEqual(hashes(),original);
  await assert.rejects(snapshotCheck(closedDir,pass,blocked),/included_usage_check_required/);
  const snapshotRefused=await snapshotCheck(closedDir,pass,{...recovery,confirm:()=>null});
  assert.equal(snapshotRefused.state,'not_approved');
  assert.equal(fs.existsSync(path.join(closedDir,'qualification-snapshot-intent.json')),false);
  await assert.rejects(snapshotCheck(closedDir,pass,reject),/review_in_progress/);
  now+=121000;
  const snapshotConflict=path.join(tmp,'changed-metadata');
  fs.cpSync(closedDir,snapshotConflict,{recursive:true});
  await assert.rejects(snapshotCheck(snapshotConflict,pass,{...recovery,confirm:r=>{
    fs.unlinkSync(path.join(snapshotConflict,'qualification-metadata-receipt.json'));
    return approve(r);
  }}),/journal_conflict/);

  // This synthetic attribute tests compatibility, without inferring the old field.
  const probeDir=path.join(tmp,'probe-history');
  fs.cpSync(closedDir,probeDir,{recursive:true});
  const diagnosticDir=path.join(tmp,'diagnostic-decline');
  fs.cpSync(closedDir,diagnosticDir,{recursive:true});
  // Preserve a historical receipt exactly. The current reader ignores the
  // opaque notice payload and must never rewrite a previous settlement.
  const legacyPayload={...invalid,sdk_observation:'completed_expected',sdk_diagnostic:'metadata_payload'};
  const rejectedSDK=await snapshotCheck(diagnosticDir,pass,{...recovery,send:()=>legacyPayload});
  assert.equal(rejectedSDK.outcome,'invalid_stream');
  assert.equal(rejectedSDK.sdk_observation,'completed_expected');
  assert.equal(rejectedSDK.sdk_diagnostic,'metadata_payload');
  assert.equal(rejectedSDK.usage_status,'unknown');
  assert.equal(rejectedSDK.retained_units,1050000);
  assert.equal(rejectedSDK.completion_confirmed,false);
  assert.equal(rejectedSDK.verified,false);
  const persisted=await snapshotCheck(diagnosticDir,pass);
  assert.deepEqual({...persisted,model_listed:true},rejectedSDK);
  assert.doesNotMatch(JSON.stringify(persisted),/private_detail|disposable-access/);
  await assert.rejects(snapshotCheck(diagnosticDir,pass,reject),/snapshot_closed_check_status/);

  const probeReject={...reject,diagnostics:true};
  await assert.rejects(probeCheck(diagnosticDir,pass,probeReject),/closed_snapshot_payload_required/);
  const previous=await snapshotCheck(probeDir,pass,{...recovery,send:()=>
    ({...invalid,sdk_diagnostic:'metadata_payload'})});
  const beforeProbe=fs.readdirSync(probeDir).sort();
  const probeHistory=()=>beforeProbe.map(n=>hash(fs.readFileSync(path.join(probeDir,n))));
  const savedProbe=probeHistory();
  const probeStatus=await probeCheck(probeDir,pass);
  assert.equal(probeStatus.state,'unused');
  assert.equal(probeStatus.purpose,'sdk_probe');
  assert.equal(probeStatus.authorized_requests,0);
  assert.equal(probeStatus.prior_records,15);
  assert.equal(probeStatus.prior_retained_units,12603072);
  assert.equal(probeStatus.previous.sdk_diagnostic,'metadata_payload');
  assert.deepEqual(probeStatus.preview,{...snapshotStatus.preview,limits:{...snapshotStatus.preview.limits,
    policy:'personal-plan-sdk-probe-once-v1',task:'sdk_probe',aggregate_calls:16,
    aggregate_planning_units:13653072,sdk_diagnostics:true}});
  assert.doesNotMatch(JSON.stringify(probeStatus),/approval_sha256|request_headers|disposable-access/);
  assert.deepEqual(fs.readdirSync(probeDir).sort(),beforeProbe);
  await assert.rejects(probeCheck(probeDir,pass,blocked),/included_usage_check_required/);
  await assert.rejects(probeCheck(probeDir,pass,reject),/sdk_diagnostics_required/);
  const probe={...recovery,diagnostics:true};
  const declinedProbe=await probeCheck(probeDir,pass,{...probe,confirm:()=>null});
  assert.equal(declinedProbe.state,'not_approved');
  assert.equal(fs.existsSync(path.join(probeDir,'qualification-probe-intent.json')),false);
  await assert.rejects(probeCheck(probeDir,pass,probeReject),/review_in_progress/);
  now+=121000;
  const probeConflict=path.join(tmp,'probe-conflict');
  fs.cpSync(probeDir,probeConflict,{recursive:true});
  await assert.rejects(probeCheck(probeConflict,pass,{...probe,confirm:r=>{
    fs.unlinkSync(path.join(probeConflict,'qualification-snapshot-receipt.json'));
    return approve(r);
  }}),/journal_conflict/);
  // A different SDK observation on the same rejection cannot authorize the next check.
  const otherProbe=path.join(tmp,'probe-other');
  fs.cpSync(probeDir,otherProbe,{recursive:true});
  await probeCheck(otherProbe,pass,{...probe,send:()=>({...legacyPayload,sdk_observation:'completed_other'})});
  await assert.rejects(endToEndCheck(otherProbe,pass,probeReject),/closed_probe_match_required/);
  let probes=0;
  const outcome=await probeCheck(probeDir,pass,{...probe,confirm:r=>{
    assert.deepEqual(r.limits,probeStatus.preview.limits);
    assert.deepEqual(r.proposal,probeStatus.preview.proposal);
    return approve(r);
  },send:()=>{
    probes++;
    assert.ok(fs.existsSync(path.join(probeDir,'qualification-probe-intent.json')));
    return legacyPayload;
  }});
  assert.equal(probes,1);
  assert.equal(outcome.sdk_observation,'completed_expected');
  assert.equal(outcome.sdk_diagnostic,'metadata_payload');
  assert.equal(outcome.completion_confirmed,false);
  assert.equal(outcome.verified,false);
  assert.equal(outcome.retained_units,1050000);
  assert.equal(outcome.usage_status,'unknown');
  assert.deepEqual({...await probeCheck(probeDir,pass),model_listed:true},outcome);
  assert.deepEqual({...await snapshotCheck(probeDir,pass),model_listed:true},previous);
  await assert.rejects(probeCheck(probeDir,pass,probeReject),/probe_closed_check_status/);
  const endDir=path.join(tmp,'end-to-end');
  fs.cpSync(probeDir,endDir,{recursive:true});
  fs.unlinkSync(path.join(probeDir,'qualification-probe-receipt.json'));
  const lostProbe=await probeCheck(probeDir,pass);
  assert.equal(lostProbe.state,'interrupted');
  assert.equal(lostProbe.retained_units,1050000);
  await assert.rejects(probeCheck(probeDir,pass,probeReject),/probe_closed_check_status/);
  assert.deepEqual(probeHistory(),savedProbe);

  const structured=render([...frames.slice(0,2),
    {type:'keepalive',metadata:{text:'private_detail'}},...frames.slice(2)]);
  await assert.rejects(endToEndCheck(probeDir,pass,probeReject),/closed_probe_match_required/);
  const savedFiles=fs.readdirSync(endDir).sort();
  const originalChain=()=>savedFiles.map(n=>hash(fs.readFileSync(path.join(endDir,n))));
  const chainBefore=originalChain();
  const endPreview=await endToEndCheck(endDir,pass);
  assert.equal(endPreview.state,'unused');
  assert.equal(endPreview.purpose,'end_to_end');
  assert.equal(endPreview.prior_records,16);
  assert.equal(endPreview.prior_retained_units,13653072);
  assert.equal(endPreview.prior_provider_usage,'unknown');
  assert.equal(endPreview.authorized_requests,0);
  assert.equal(endPreview.previous.sdk_observation,'completed_expected');
  assert.equal(endPreview.previous.sdk_diagnostic,'metadata_payload');
  assert.deepEqual(endPreview.preview,{...probeStatus.preview,limits:{...probeStatus.preview.limits,
    policy:'personal-plan-end-to-end-once-v1',task:'end_to_end',aggregate_calls:17,
    aggregate_planning_units:14703072}});
  assert.doesNotMatch(JSON.stringify(endPreview),/approval_sha256|request_headers|disposable-access/);
  assert.deepEqual(fs.readdirSync(endDir).sort(),savedFiles);
  assert.deepEqual(originalChain(),chainBefore);
  await assert.rejects(endToEndCheck(endDir,pass,blocked),/included_usage_check_required/);
  await assert.rejects(endToEndCheck(endDir,pass,reject),/sdk_diagnostics_required/);
  const declinedEnd=await endToEndCheck(endDir,pass,{...probe,confirm:()=>null});
  assert.equal(declinedEnd.state,'not_approved');
  assert.equal(fs.existsSync(path.join(endDir,'qualification-endtoend-intent.json')),false);
  await assert.rejects(endToEndCheck(endDir,pass,probeReject),/review_in_progress/);
  now+=121000;
  const endConflict=path.join(tmp,'end-conflict');
  fs.cpSync(endDir,endConflict,{recursive:true});
  await assert.rejects(endToEndCheck(endConflict,pass,{...probe,confirm:r=>{
    fs.unlinkSync(path.join(endConflict,'qualification-probe-receipt.json'));
    return approve(r);
  }}),/journal_conflict/);
  let sentEnd=0;
  const endResult=await endToEndCheck(endDir,pass,{...probe,confirm:r=>{
    assert.deepEqual(r.proposal,endPreview.preview.proposal);
    assert.deepEqual(r.limits,endPreview.preview.limits);
    return approve(r);
  },send:provider('plan',async()=>{
    sentEnd++;
    assert.ok(fs.existsSync(path.join(endDir,'qualification-endtoend-intent.json')));
    return {headersDistinct:{'x-request-id':['req_fixture']},statusCode:200,rawTrailers:[],
      complete:true,destroy(){},async *[Symbol.asyncIterator](){yield Buffer.from(structured);}};
  },{diagnostics:true})});
  assert.equal(sentEnd,1);
  assert.equal(endResult.state,'closed');
  assert.equal(endResult.sdk_observation,'completed_expected');
  assert.equal(endResult.outcome,'matched');
  assert.equal(endResult.completion_confirmed,true);
  assert.equal(endResult.verified,true);
  assert.equal(endResult.reference_sha256,hash('req_fixture'));
  assert.equal(endResult.usage_status,'reported');
  assert.equal(endResult.retained_units,47);
  assert.doesNotMatch(JSON.stringify(endResult),/private_detail|req_fixture|disposable-access/);
  assert.deepEqual({...await endToEndCheck(endDir,pass),model_listed:true},endResult);
  {
    const browserDir=path.join(tmp,'browser');
    fs.cpSync(endDir,browserDir,{recursive:true});
    const {browserCheck}=await at('qualification.mjs');
    const {browserProvider}=await at('openai-provider.mjs');
    const draft={state:'prepared',binding:'c'.repeat(64),text:'Name one sample color.'};
    let phase='prepared',sentBrowser=0,answer,claim;
    const project=action=>{
      if (action.kind==='inspect') return {...draft,state:phase};
      assert.equal(action.binding,draft.binding);
      if (action.kind==='claim') {
        assert.ok(fs.existsSync(path.join(browserDir,'qualification-browser-intent.json')));
        assert.equal(phase,'prepared');
        claim=action.approval;
        phase='claimed';
      } else {
        assert.equal(action.kind,'finish');
        assert.equal(phase,'claimed');
        assert.equal(action.approval,claim);
        assert.ok(fs.existsSync(path.join(browserDir,'qualification-browser-receipt.json')));
        answer=action.answer;
        phase='answered';
      }
      return {state:phase};
    };
    const status=await browserCheck(browserDir,pass,project);
    assert.equal(status.state,'prepared');
    assert.equal(status.prior_retained_units,13653072+47);
    assert.equal(status.preview.limits.aggregate_planning_units,14703072+47);
    assert.equal(status.authorized_requests,0);
    assert.equal(status.preview.proposal.body.input[0].content,draft.text);
    assert.throws(()=>browserProvider('multi\nline'));
    assert.throws(()=>browserProvider('x'.repeat(513)));
    const turn={includedOnly:true,prepare,confirm:r=>{
      assert.deepEqual(r.proposal,status.preview.proposal);
      return approve(r);
    },send:(token,id,text)=>browserProvider(text,async(url,options,wire)=>{
      sentBrowser++;
      assert.equal(phase,'claimed');
      assert.equal(wire,JSON.stringify(status.preview.proposal.body));
      return {headersDistinct:{},statusCode:200,rawTrailers:[],complete:true,destroy(){},
        async *[Symbol.asyncIterator](){yield Buffer.from(structured.replaceAll('"5"','"Azure"'));}};
    })(token,id)};
    await assert.rejects(browserCheck(browserDir,pass,project,{...turn,includedOnly:false}),/included_usage_check_required/);
    const changed=path.join(tmp,'changed-draft');
    fs.cpSync(browserDir,changed,{recursive:true});
    let edited=false;
    await assert.rejects(browserCheck(changed,pass,action=>edited ? {...draft,text:'Changed'} : project(action),
      {...turn,confirm:r=>{edited=true;return approve(r);}}),/journal_conflict/);
    assert.equal(sentBrowser,0);
    assert.equal(fs.existsSync(path.join(changed,'qualification-browser-intent.json')),false);
    const closed=await browserCheck(browserDir,pass,project,turn);
    assert.equal(closed.outcome,'answered');
    assert.equal(closed.completion_confirmed,true);
    assert.equal(closed.verified,false);
    assert.equal(answer.text,'Azure');
    assert.doesNotMatch(JSON.stringify(closed),/Azure|sample color|disposable-access/);
    assert.deepEqual(await browserCheck(browserDir,pass,project),closed);
    await assert.rejects(browserCheck(browserDir,pass,project,turn),/browser_closed_check_status/);
    assert.equal(sentBrowser,1);
    fs.unlinkSync(path.join(browserDir,'qualification-browser-receipt.json'));
    const lost=await browserCheck(browserDir,pass,project);
    assert.equal(lost.state,'interrupted');
    assert.equal(lost.retained_units,1050000);
    await assert.rejects(browserCheck(browserDir,pass,project,turn),/browser_closed_check_status/);
    assert.equal(sentBrowser,1);
  }
  assert.deepEqual({...await probeCheck(endDir,pass),model_listed:true},outcome);
  await assert.rejects(endToEndCheck(endDir,pass,probeReject),/endtoend_closed_check_status/);
  fs.unlinkSync(path.join(endDir,'qualification-endtoend-receipt.json'));
  const lostEnd=await endToEndCheck(endDir,pass);
  assert.equal(lostEnd.state,'interrupted');
  assert.equal(lostEnd.retained_units,1050000);
  await assert.rejects(endToEndCheck(endDir,pass,probeReject),/endtoend_closed_check_status/);
  assert.deepEqual(originalChain(),chainBefore);

  const accepted=await snapshotCheck(closedDir,pass,{...recovery,confirm:r=>{
    assert.deepEqual(r.proposal,snapshotStatus.preview.proposal);
    assert.deepEqual(r.limits,snapshotStatus.preview.limits);
    return approve(r);
  },send:provider('plan',async()=>{
    calls++;
    assert.ok(fs.existsSync(path.join(closedDir,'qualification-snapshot-intent.json')));
    return {headersDistinct:{},statusCode:200,rawTrailers:[],complete:true,destroy(){},
      async *[Symbol.asyncIterator](){yield Buffer.from(structured);}};
  },{diagnostics:true})});
  assert.doesNotMatch(JSON.stringify(accepted),/private_detail/);
  assert.equal(accepted.sdk_observation,'completed_expected');
  assert.equal((await snapshotCheck(closedDir,pass)).sdk_observation,'completed_expected');
  assert.equal(accepted.state,'closed');
  assert.equal(accepted.completion_confirmed,true);
  assert.equal(accepted.verified,false);
  assert.equal(accepted.usage_status,'reported');
  assert.equal(accepted.retained_units,47);
  assert.equal(accepted.supplemental_events,1);
  assert.equal((await snapshotCheck(closedDir,pass)).completion_confirmed,true);
  assert.deepEqual(await metadataCheck(closedDir,pass),closedStatus);
  await assert.rejects(snapshotCheck(closedDir,pass,reject),/snapshot_closed_check_status/);
  fs.unlinkSync(path.join(closedDir,'qualification-snapshot-receipt.json'));
  await assert.rejects(probeCheck(closedDir,pass,probeReject),/closed_snapshot_payload_required/);
  const snapshotLost=await snapshotCheck(closedDir,pass);
  assert.equal(snapshotLost.state,'interrupted');
  assert.equal(snapshotLost.retained_units,1050000);
  await assert.rejects(snapshotCheck(closedDir,pass,reject),/snapshot_closed_check_status/);
  assert.deepEqual(hashes(),original);
  assert.equal(calls,9);
  assert.equal(surprises,0);
});
