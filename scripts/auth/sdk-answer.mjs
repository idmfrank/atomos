// Fixed text-only qualification. SDK events are the source of the answer.
// Never authorize tools, store raw events or use intermediate text as a result.
import {strictJson} from './strict-json.mjs';

function check(ok) {
  if (!ok) throw Error('invalid_sdk_answer');
}
const empty = a => Array.isArray(a) && !a.length;

// The SDK stops at [DONE] and JSON.parse tolerates duplicate keys. Audit
// framing through EOF, without interpreting the provider's event lifecycle.
function audit(bytes,events) {
  const wire=new TextDecoder('utf-8',{fatal:true}).decode(bytes).replace(/\r\n?/g,'\n');
  check(wire.endsWith('\n\n'));
  let count=0, ended=false;
  for (const block of wire.split('\n\n')) {
    if (!block) continue;
    const data=[];
    let name;
    for (const line of block.split('\n')) {
      check(Buffer.byteLength(line)<=32768);
      if (!line || line.startsWith(':')) continue;
      check(!ended);
      if (line.startsWith('event:')) {
        check(name===undefined);
        name=line.slice(6).replace(/^ /,'');
      } else {
        check(line.startsWith('data:'));
        data.push(line.slice(5).replace(/^ /,''));
      }
    }
    if (!data.length) {check(name===undefined); continue;}
    const raw=data.join('\n');
    check(Buffer.byteLength(raw)<=32768 && count<128);
    if (raw==='[DONE]') {check(name===undefined); ended=true; continue;}
    const event=events[count++];
    check(event && (name===undefined || name===event.type));
    check(JSON.stringify(strictJson(raw))===JSON.stringify(event));
  }
  check(count===events.length);
}

// Only inert, correlated metadata inside the text part is optional. A new
// event cannot carry output, tools, usage, failure or a second identity.
function metadata(e) {
  check(e.type==='keepalive' || /^response\.[a-z0-9_.-]{1,96}$/.test(e.type));
  check(!/(error|fail|cancel|incomplete|refus|tool|call|function|mcp|shell|search|computer|interpreter|argument|complet|usage|delta|done|reasoning)/.test(e.type));
  for (const [key,v] of Object.entries(e)) {
    if (['type','sequence_number','item_id','response_id','content_index','output_index'].includes(key)) continue;
    if (key==='obfuscation' && typeof v==='string' && v.length<=256) continue;
    if (key==='annotation_index' && Number.isSafeInteger(v) && v>=0) continue;
    check(['annotation','metadata'].includes(key) && v===null);
  }
}

function textPart(p) {
  check(p.type==='output_text' && typeof p.text==='string' &&
    (p.annotations===undefined || empty(p.annotations)) && p.refusal==null);
  return p.text;
}

function message(m) {
  check(m.type==='message' && m.role==='assistant' && m.status==='completed' &&
    Array.isArray(m.content) && m.content.length===1);
  return textPart(m.content[0]);
}

function opaque(item) {
  check(item.type==='reasoning' && empty(item.summary) &&
    (item.content==null || empty(item.content)) && /^[\w-]{1,128}$/.test(item.id) &&
    typeof item.id==='string' && (item.encrypted_content==null ||
      (typeof item.encrypted_content==='string' && /^[!-~]{1,16384}$/.test(item.encrypted_content))));
}

export function sdkAnswer(bytes, events, model) {
  audit(bytes,events);
  const first=events[0], last=events.at(-1);
  check(first.type==='response.created' && last.type==='response.completed');
  const start=first.response, final=last.response;
  check([0,1].includes(first.sequence_number) && Array.isArray(final.output));
  check(final.output.length===1 || final.output.length===2);
  const index=final.output.length-1, msg=final.output[index], text=message(msg);
  if (index) {
    const reasoning=final.output[0];
    opaque(reasoning);
    check(reasoning.id!==msg.id && (reasoning.status==null || reasoning.status==='completed'));
  }
  let streamed='', item, notes=0;
  const seen=new Set();
  for (const [i,e] of events.entries()) {
    check(e.sequence_number===first.sequence_number+i && typeof e.type==='string');
    check(e.error==null && e.usage==null && e.tools==null && e.tool_calls==null &&
      (e.response_id===undefined || e.response_id===start.id));
    if (['response.created','response.queued','response.in_progress','response.completed'].includes(e.type)) {
      const r=e.response;
      check(r.object==='response' && r.model===model && r.id===start.id && r.error==null &&
        r.incomplete_details==null && (r.store===undefined || r.store===false) &&
        (r.tools==null || empty(r.tools)) && !seen.has(e.type));
      seen.add(e.type);
      if (e===last) {
        check(r.output_text===undefined || r.output_text===text);
        continue;
      }
      check(!item && empty(r.output) && r.usage==null && (e===first ?
        ['queued','in_progress'].includes(r.status) : r.status===e.type.slice(9)));
      continue;
    }
    check(e.response===undefined);
    if (e.type==='response.output_item.added' || e.type==='response.output_item.done') {
      const added=e.type.endsWith('.added'), m=e.item;
      const key=e.type+e.output_index;
      check(!seen.has(key));
      seen.add(key);
      if (index && e.output_index===0) {
        opaque(m);
        check(!item && m.id===final.output[0].id && (m.status==null ||
          m.status===(added?'in_progress':'completed')));
        if (!added) check(seen.has('response.output_item.added0') &&
          m.encrypted_content===final.output[0].encrypted_content);
        continue;
      }
      check(e.output_index===index && m.id===msg.id && (!index || seen.has('response.output_item.done0')));
      if (added) {
        check(m.type==='message' && m.role==='assistant' && m.status==='in_progress' && empty(m.content));
        item=m;
      } else check(item && seen.has('response.content_part.done') && message(m)===text);
      continue;
    }
    check(item && !seen.has('response.output_item.done'+index));
    check((e.item_id===undefined || e.item_id===item.id) &&
      (e.output_index===undefined || e.output_index===index) &&
      (e.content_index===undefined || e.content_index===0));
    if (!['response.content_part.added','response.output_text.delta','response.output_text.done',
      'response.content_part.done'].includes(e.type)) {
      check(seen.has('response.content_part.added') && !seen.has('response.output_text.done') && ++notes<=4);
      metadata(e);
      continue;
    }
    check(e.item_id===item.id && e.output_index===index && e.content_index===0 && !seen.has(e.type));
    if (e.type==='response.output_text.delta') {
      check(seen.has('response.content_part.added') && !seen.has('response.output_text.done') &&
        typeof e.delta==='string' && e.delta.length);
      streamed+=e.delta;
      check(Buffer.byteLength(streamed)<=4096);
      continue;
    }
    if (e.type==='response.content_part.added') check(textPart(e.part)==='');
    if (e.type==='response.output_text.done') check(streamed && e.text===streamed);
    if (e.type==='response.content_part.done') check(seen.has('response.output_text.done') && textPart(e.part)===text);
    seen.add(e.type);
  }
  check(seen.has('response.output_item.done'+index));
  const u=final.usage, input=u.input_tokens_details, output=u.output_tokens_details;
  check([u.input_tokens,u.output_tokens,u.total_tokens,input.cached_tokens,output.reasoning_tokens]
    .every(Number.isSafeInteger) && (input.cache_write_tokens===undefined || input.cache_write_tokens===0));
  return {created_id:start.id,response_id:final.id,model:final.model,status:final.status,
    item_id:item.id,message_id:msg.id,role:msg.role,kind:msg.content[0].type,text,
    streamed_text:streamed,supplemental_events:notes,usage:{
      input_tokens:u.input_tokens,output_tokens:u.output_tokens,total_tokens:u.total_tokens,
      input_tokens_details:{cached_tokens:input.cached_tokens},
      output_tokens_details:{reasoning_tokens:output.reasoning_tokens}}};
}
