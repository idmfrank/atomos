import {request} from 'node:https';
import {createHash} from 'node:crypto';
import {spawnSync} from 'node:child_process';
import {fileURLToPath} from 'node:url';
import fs from 'node:fs';
import {preview} from './proposal.mjs';
import {require} from './protocol.mjs';

const {proposal} = preview();
const decoder = fileURLToPath(new URL('./qualification-decode', import.meta.url));
const body = Buffer.from(JSON.stringify(proposal.body));
const media = /^text\/event-stream(?:\s*;\s*charset\s*=\s*(?:"utf-8"|utf-8))?$/i;

export function preflight(review) {
  require(!['NODE_DEBUG','NODE_DEBUG_NATIVE','NODE_OPTIONS','SSLKEYLOGFILE','NODE_EXTRA_CA_CERTS',
    'NODE_TLS_REJECT_UNAUTHORIZED','NODE_USE_ENV_PROXY','SSL_CERT_FILE','SSL_CERT_DIR']
    .some(k => process.env[k]) && !process.execArgv.length, 'clean_environment_required');
  if (!review) return;
  const st = fs.lstatSync(decoder);
  require(st.isFile() && [0,process.getuid()].includes(st.uid) && !(st.mode & 0o022),
    'unsafe_decoder');
  fs.accessSync(decoder, fs.constants.X_OK);
}

// Shape is a hint from a bounded prefix only. Never parse an alternate format
// or send any provider text, unknown event name or process error to a receipt.
function bodyHint(input) {
  const head = input.subarray(0,128).toString('latin1').trimStart();
  if (/^(?:data:|event:|:)/.test(head)) return 'sse_like';
  if (head.startsWith('{') || head.startsWith('[')) return 'json_like';
  if (head.startsWith('<')) return 'markup_like';
  return 'other';
}

export function safeDecoderDiagnostic(d) {
  if (!['sse_like','json_like','markup_like','other'].includes(d?.body_hint)) return null;
  const {reason,body_hint,stage,event_class,item_class,validated_events} = d;
  if (['decoder_timeout','decoder_exit','decoder_output'].includes(reason)) return {reason,body_hint};
  if (!['io','limit','framing','json','protocol','unsupported','missing_terminal','usage','cancelled'].includes(reason) ||
      !['initial','created','queued','in_progress','reasoning','reasoning_done','item','part',
        'text_done','part_done','item_done','terminal'].includes(stage) ||
      !['extension_name','extension_payload','extension_identity','none','unparsed','other','error','reasoning_event','refusal_event','response.created',
        'response.in_progress','response.queued','response.output_text.annotation.added',
        'response.output_item.added','response.output_item.done','response.content_part.added',
        'response.content_part.done','response.output_text.delta','response.output_text.done',
        'response.completed','response.failed','response.incomplete'].includes(event_class) ||
      !['none','missing','message','reasoning','output_text','refusal','function_call','other'].includes(item_class) ||
      !Number.isSafeInteger(validated_events) || validated_events < 0 || validated_events > 128) return null;
  return {reason,body_hint,stage,event_class,item_class,validated_events};
}

function decode(input, probe = false, observe = false) {
  const args = observe ? ['--observe-answer'] : probe ? ['--plan-probe'] : [];
  const run = spawnSync(decoder, args, {input, timeout:2000, maxBuffer:256, env:{},
    stdio:['pipe','pipe','ignore'], encoding:'ascii'});
  if (run.status === 0 && !run.error) {
    if (observe) {
      const proof = /^observed (\d+) (\d+) (\d+) (\d+) (\d{1,2}) ([a-f0-9]{64})\n$/.exec(run.stdout);
      if (proof) return {usage:{input:+proof[1],output:+proof[2],cached:+proof[3],reasoning:+proof[4]},
        opaque_events:+proof[5],response_id_sha256:proof[6]};
      return {outcome:'invalid_stream'};
    }
    if (probe) {
      const proof = /^(matched|mismatch) (\d+) (\d+) (\d+) (\d+) ([0-4]) ([a-f0-9]{64})\n$/.exec(run.stdout);
      if (proof) return {outcome:proof[1],usage:{input:+proof[2],output:+proof[3],
        cached:+proof[4],reasoning:+proof[5]},supplemental_events:+proof[6],response_id_sha256:proof[7]};
      if (/^(matched|mismatch) /.test(run.stdout)) return {outcome:'invalid_stream'};
    }
    if (run.stdout === 'failed\n') return {outcome:'failed'};
    const m = /^(matched|mismatch|failed|refused) (\d+) (\d+) (\d+) (\d+)\n$/.exec(run.stdout);
    if (m) return {outcome:m[1], usage:{input:+m[2],output:+m[3],cached:+m[4],reasoning:+m[5]}};
  }
  const body_hint = bodyHint(input);
  if (run.status === 1 && !run.error) {
    const fields = /^invalid ([a-z_]+) ([a-z_]+) ([a-z_.]+) ([a-z_]+) (\d{1,3})\n$/.exec(run.stdout);
    if (fields) {
      const [,reason,stage,event_class,item_class,count] = fields;
      const diagnostic = safeDecoderDiagnostic({reason,body_hint,stage,event_class,item_class,
        validated_events:Number(count)});
      if (diagnostic) return {outcome:'invalid_stream',decoder_diagnostic:diagnostic};
    }
  }
  let reason = 'decoder_output';
  if (run.error || ![0,1].includes(run.status)) reason = 'decoder_exit';
  if (run.error?.code === 'ETIMEDOUT') reason = 'decoder_timeout';
  return {outcome:'invalid_stream',decoder_diagnostic:{reason,body_hint}};
}

// Fixed labels only. Never copy raw header values to the receipt.
function classify(values, classifyOne) {
  if (values === undefined) return 'absent';
  if (values.length !== 1) return 'multiple';
  return classifyOne(values[0]);
}

function contentType(value) {
  if (media.test(value)) return 'event_stream';
  const base = value.split(';',1)[0].trim().toLowerCase();
  if (base === 'text/event-stream') {
    return /^text\/event-stream\s*;\s*charset\s*=\s*[^;]+$/i.test(value)
      ? 'unsupported_charset' : 'unsupported_parameters';
  }
  if (base === 'application/json') return 'json';
  if (base === 'application/problem+json') return 'problem_json';
  if (base === 'text/html') return 'html';
  if (base === 'text/plain') return 'plain_text';
  return 'other';
}

function contentEncoding(value) {
  if (/^identity$/i.test(value)) return 'identity';
  if (value.includes(',')) return 'multiple';
  const coding = value.toLowerCase();
  return ['gzip','br','deflate','zstd'].includes(coding) ? coding : 'other';
}

function reference(res) {
  const values = res.headersDistinct['x-request-id'];
  const id = values?.length === 1 && values[0];
  return id && /^[A-Za-z0-9_.-]{1,128}$/.test(id)
    ? createHash('sha256').update(id).digest('hex') : null;
}

export async function readResponse(res, decodeBody = decode) {
  const reference_sha256 = reference(res);
  const fail = outcome => ({outcome,reference_sha256});
  const code = res.statusCode;
  if (code === 401 || code === 403) return fail('authorization');
  if (code === 429) return fail('rate_limited');
  if ([400,404,422].includes(code)) return fail('unsupported');
  if (code !== 200) return fail(code >= 500 ? 'unavailable' : 'http');
  const headers = res.headersDistinct;
  const content_type = classify(headers['content-type'], contentType);
  const content_encoding = classify(headers['content-encoding'], contentEncoding);
  const request_id = classify(headers['x-request-id'], () => reference_sha256 ? 'hashed' : 'invalid');
  const diagnostic = {http_status:code, content_type, content_encoding, request_id};
  // Only this fixed, explicitly streamed request may inspect an untyped body.
  // An empty, repeated or conflicting field is never treated as absent.
  const untyped = content_type === 'absent' && proposal.body.stream === true;
  if ((!untyped && content_type !== 'event_stream') || !['absent','identity'].includes(content_encoding))
    return {...fail('media'), media_diagnostic:diagnostic};

  const inspected = (reply, inspection) => untyped
    ? {...reply, media_diagnostic:{...diagnostic,inspection}} : reply;
  const invalid = reason => inspected(fail('invalid_stream'), reason);
  const data = Buffer.alloc(proposal.response_byte_limit);
  let count = 0;
  try {
    for await (const chunk of res) {
      if (chunk.length > data.length-count) return invalid('oversize');
      count += chunk.copy(data, count);
    }
    if (!res.complete || res.rawTrailers.length) return invalid('incomplete');
    if (!count) return invalid('empty');
    // The same Rust decoder must validate every frame, including the terminal.
    const decoded = decodeBody(data.subarray(0, count));
    return inspected({...decoded,reference_sha256},
      decoded.outcome === 'invalid_stream' ? 'invalid_stream' : 'decoded');
  } catch { return invalid('incomplete'); }
}

// One fresh TLS connection with no redirects, client retries, proxy or alternate route.
export const readPlanResponse = res => readResponse(res, data => decode(data,true));
// Both readers use the same complete bounded buffer. No retry or second connection.
// Keep invalid_stream intact, including the first failure of the strict reader.
export const readEvidence = res => readResponse(res, data => {
  const strict = decode(data,true);
  if (strict.outcome !== 'invalid_stream' ||
      !['unsupported','protocol'].includes(strict.decoder_diagnostic?.reason)) return strict;
  return {...strict,observation:decode(data,false,true)};
});
export const sendEvidence = (token, id) => exchange(token, id, readEvidence);
export const send = (token, id) => exchange(token, id, readResponse);
export const sendPlan = (token, id) => exchange(token, id, readPlanResponse);
function exchange(token, clientRequestId, reader) {
  require(typeof clientRequestId === 'string' &&
    /^[a-f0-9]{8}-[a-f0-9]{4}-4[a-f0-9]{3}-[89ab][a-f0-9]{3}-[a-f0-9]{12}$/.test(clientRequestId),
    'invalid_client_request_id');
  return new Promise(resolve => {
    let reference_sha256 = null;
    const deadline = performance.now()+proposal.deadline_ms;
    const req = request(proposal.destination, {
      method:proposal.method, agent:false, rejectUnauthorized:true, minVersion:'TLSv1.2',
      maxHeaderSize:16384, headers:{authorization:'Bearer '+token, accept:'text/event-stream',
        'accept-encoding':'identity', 'content-type':'application/json', 'content-length':body.length,
        'x-client-request-id':clientRequestId, connection:'close'}
    });
    const timer = setTimeout(() => finish({outcome:'timeout'}), proposal.deadline_ms);
    function finish(result) {
      clearTimeout(timer);
      resolve(performance.now() >= deadline ? {outcome:'timeout', reference_sha256} :
        {reference_sha256, ...result});
      req.destroy();
    }
    req.on('error', () => finish({outcome:'transport'}));
    req.once('upgrade', (_res, socket) => { socket.destroy(); finish({outcome:'http'}); });
    req.once('response', res => {
      reference_sha256 = reference(res);
      res.on('error', () => {});
      reader(res).then(finish, () => finish({outcome:'invalid_stream'}));
    });
    req.end(body);
  });
}
