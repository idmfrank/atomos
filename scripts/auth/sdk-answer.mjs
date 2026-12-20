// The SDK assembles both streamed text and the final response. Audit through EOF:
// the SDK may stop at [DONE], normalize fields or discard duplicate JSON keys.
import {strictJson} from './strict-json.mjs';
import {answerCheck as check} from './provider-failure.mjs';

const empty = a => Array.isArray(a) && !a.length;

function frames(bytes) {
  let wire;
  try {wire=new TextDecoder('utf-8',{fatal:true}).decode(bytes).replace(/\r\n?/g,'\n');}
  catch {check(false,'framing');}
  check(wire.endsWith('\n\n'),'framing');
  const entries=[];
  let ended=false;
  for (const block of wire.split('\n\n')) {
    if (!block) continue;
    check(Buffer.byteLength(block)<=32768,'stream_limit');
    const data=[];
    let name;
    for (const line of block.split('\n')) {
      if (!line || line.startsWith(':')) continue;
      check(!ended,'trailing_data');
      if (line.startsWith('event:')) {
        check(name===undefined,'framing');
        name=line.slice(6).replace(/^ /,'');
      } else {
        check(line.startsWith('data:'),'framing');
        data.push(line.slice(5).replace(/^ /,''));
      }
    }
    if (!data.length) {check(name===undefined,'framing'); continue;}
    check(entries.length<128,'stream_limit');
    const raw=data.join('\n');
    if (raw==='[DONE]') {check(name===undefined,'framing'); ended=true; continue;}
    let event;
    try {event=strictJson(raw);} catch {check(false,'event_json');}
    check(typeof event?.type==='string' && (name===undefined || name===event.type),'framing');
    entries.push({event,block});
    // Reject immediately. Later events cannot turn this into a success.
    if (['error','response.failed','response.incomplete'].includes(event.type)) break;
  }
  return entries;
}

// The pinned SDK understands keepalives anywhere between creation and
// completion. Unknown extensions may only be inert notices inside text.
const noticeKeys=new Set(['type','sequence_number','item_id','response_id','content_index','output_index']);
const restricted=/(error|fail|cancel|incomplete|refus|tool|call|function|mcp|shell|search|computer|interpreter|argument|complet|usage|delta|done|reasoning|steer|compaction|audio|image_generation)/;
// Keep opaque keepalive attributes out of the answer and receipt. Unknown
// response extensions still require the narrow, inert, text-only envelope.
function checkNotice(e,inside,count) {
  check(count<=4,'metadata_count');
  if (e.type!=='keepalive') {
    check(/^response\.[a-z0-9_.-]{1,96}$/.test(e.type),'metadata_type');
    check(!restricted.test(e.type),'metadata_restricted');
    check(inside,'metadata_position');
  }
  for (const [key,v] of Object.entries(e)) {
    if (noticeKeys.has(key)) continue;
    if (key==='annotation_index') check(Number.isSafeInteger(v) && v>=0,'metadata_value');
    else if (key==='annotation' || key==='metadata') check(v===null,'metadata_payload');
    else if (key==='obfuscation') check(typeof v==='string' && v.length<=256,'metadata_value');
    else {
      check(e.type==='keepalive','metadata_extension');
      check(/^[a-z][a-z0-9_]{0,63}$/.test(key) && !restricted.test(key) &&
        !/(id$|index$|status|model|output|input|token|content|text|role|message|store|response|annotation|constructor|prototype)/.test(key),
        'metadata_payload');
      check(v===null || typeof v==='boolean' || Number.isSafeInteger(v) ||
        (typeof v==='string' && v.length<=256),'metadata_value');
    }
  }
}

function textPart(p) {
  check(p?.type==='output_text' && typeof p.text==='string' &&
    (p.annotations===undefined || empty(p.annotations)) && p.refusal==null,'output');
  return p.text;
}

function message(m) {
  check(m?.type==='message' && m.role==='assistant' && m.status==='completed' &&
    Array.isArray(m.content) && m.content.length===1,'output');
  return textPart(m.content[0]);
}

function opaque(item) {
  check(item?.type==='reasoning' && empty(item.summary) &&
    (item.content==null || empty(item.content)) && /^[\w-]{1,128}$/.test(item.id) &&
    typeof item.id==='string' && (item.encrypted_content==null ||
      (typeof item.encrypted_content==='string' && /^[!-~]{1,16384}$/.test(item.encrypted_content))),'output');
}

// Check the fixed task's independent evidence. The SDK assembles the response.
// It can synthesize missing items and overwrite earlier text in its final snapshot.
function auditOutput(events,final) {
  check(Array.isArray(final.output) && [1,2].includes(final.output.length),'output');
  const msg=final.output.at(-1), text=message(msg), index=final.output.length-1;
  check(final.output_text===undefined || final.output_text===text,'text_conflict');
  const items=events.filter(e=>['response.output_item.added','response.output_item.done'].includes(e.type));
  check(items.length===2*final.output.length,'completion');
  for (const [i,e] of items.entries()) {
    const added=i%2===0, m=e.item, output=final.output[Math.floor(i/2)];
    check(e.type===(added?'response.output_item.added':'response.output_item.done'),'completion');
    check(e.output_index===Math.floor(i/2) && m && m.id===output?.id,'identity');
    if (output!==msg) {
      opaque(output);
      opaque(m);
      check(output.id!==msg.id && (output.status==null || output.status==='completed') &&
        (m.status==null || m.status===(added?'in_progress':'completed')) &&
        (added || m.encrypted_content===output.encrypted_content),'output');
    } else if (added) {
      check(m.type==='message' && m.role==='assistant' && m.status==='in_progress' && empty(m.content),'output');
    } else check(message(m)===text,'text_conflict');
  }
  return {msg,index,text,items};
}

export function auditPlan(bytes,model) {
  const entries=frames(bytes);
  const events=entries.map(({event})=>event);
  const first=events[0], last=events.at(-1);
  if (['error','response.failed','response.incomplete'].includes(last?.type)) return {failure:last};
  check(first?.type==='response.created' && last?.type==='response.completed' &&
    last.response?.status==='completed','completion');
  check([0,1].includes(first.sequence_number) &&
    events.every((e,i)=>e.sequence_number===first.sequence_number+i),'sequence');
  const created=first.response?.id;
  const {msg,index,text,items}=auditOutput(events,last.response);
  const omit=new Set();
  let notes=0, deltaCount=0, deltaBytes=0;
  const unique=type=>{
    const hits=events.filter(e=>e.type===type);
    check(hits.length===1,'completion');
    return hits[0];
  };
  const begin=unique('response.content_part.added'), end=unique('response.output_text.done');
  const part=unique('response.content_part.done');
  check(items.at(-2).sequence_number<begin.sequence_number && end.sequence_number<part.sequence_number &&
    part.sequence_number<items.at(-1).sequence_number,'completion');
  check(textPart(begin.part)==='' && textPart(part.part)===text && end.text===text,'text_conflict');
  for (const e of events) {
    const kind=e.type;
    check(e.error==null && e.usage==null && e.tools==null && e.tool_calls==null,'policy');
    check(e.response_id===undefined || e.response_id===created,'identity');
    if (items.includes(e)) {
      check(e.response===undefined,'completion');
      continue;
    }
    check(e.item===undefined,'policy');
    if (['response.created','response.queued','response.in_progress','response.completed'].includes(kind)) {
      unique(kind);
      const r=e.response;
      check(r?.object==='response' && r.model===model && r.id===created,'identity');
      check(r.error==null && r.incomplete_details==null && (r.store===undefined || r.store===false) &&
        (r.tools==null || empty(r.tools)),'policy');
      if (e!==last) {
        check(e.sequence_number<items[0].sequence_number && empty(r.output) && r.usage==null,'completion');
        check(e===first ? ['queued','in_progress'].includes(r.status) : r.status===kind.slice(9),'completion');
      }
    } else {
      check(e.response===undefined && (e.item_id===undefined || e.item_id===msg.id) &&
        (e.output_index===undefined || e.output_index===index) &&
        (e.content_index===undefined || e.content_index===0),'identity');
      const inside=e.sequence_number>begin.sequence_number && e.sequence_number<end.sequence_number;
      if (e===begin || e===end || e===part || kind==='response.output_text.delta') {
        check(e.item_id===msg.id && e.output_index===index && e.content_index===0,'identity');
        if (kind==='response.output_text.delta') {
          check(inside && typeof e.delta==='string' && e.delta.length,'text_conflict');
          deltaBytes+=Buffer.byteLength(e.delta);
          check(deltaBytes<=4096,'stream_limit');
          deltaCount++;
        }
      } else {
        checkNotice(e,inside,++notes);
        if (kind!=='keepalive') omit.add(e);
      }
    }
  }
  check(deltaCount && text,'text_conflict');
  check(Buffer.byteLength(text)<=4096,'stream_limit');
  // Preserve the original wire unless the pinned SDK cannot consume a notice.
  const body=omit.size ? entries.filter(x=>!omit.has(x.event)).map(x=>x.block).join('\n\n')+'\n\n' : bytes;
  return {body,created,itemId:msg.id,text,deltaCount,notes};
}

// Capture the SDK's delta snapshot before a terminal event can overwrite it.
export async function sdkAnswer(stream,getEvidence) {
  let streamed, count=0;
  stream.on('response.output_text.delta',event=>{ streamed=event.snapshot; count++; });
  const final=await stream.finalResponse();
  const evidence=getEvidence();
  const msg=final.output?.at(-1), text=message(msg);
  check(final.status==='completed' && final.output_text===text && text===evidence.text &&
    streamed===text && count===evidence.deltaCount,'text_conflict');
  const u=final.usage, input=u?.input_tokens_details, output=u?.output_tokens_details;
  check([u?.input_tokens,u?.output_tokens,u?.total_tokens,input?.cached_tokens,output?.reasoning_tokens]
    .every(Number.isSafeInteger) && (input.cache_write_tokens===undefined || input.cache_write_tokens===0),'usage');
  return {created_id:evidence.created,response_id:final.id,model:final.model,status:final.status,
    item_id:evidence.itemId,message_id:msg.id,role:msg.role,kind:msg.content[0].type,text,
    streamed_text:streamed,supplemental_events:evidence.notes,usage:{
      input_tokens:u.input_tokens,output_tokens:u.output_tokens,total_tokens:u.total_tokens,
      input_tokens_details:{cached_tokens:input.cached_tokens},
      output_tokens_details:{reasoning_tokens:output.reasoning_tokens}}};
}
