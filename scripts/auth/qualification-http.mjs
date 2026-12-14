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

function decode(input) {
  const run = spawnSync(decoder, [], {input, timeout:2000, maxBuffer:256, env:{},
    stdio:['pipe','pipe','ignore'], encoding:'ascii'});
  if (run.status === 0) {
    if (run.stdout === 'failed\n') return {outcome:'failed'};
    const m = /^(matched|mismatch|failed|refused) (\d+) (\d+) (\d+) (\d+)\n$/.exec(run.stdout);
    if (m) return {outcome:m[1], usage:{input:+m[2],output:+m[3],cached:+m[4],reasoning:+m[5]}};
  }
  return {outcome:'invalid_stream'};
}

function reference(res) {
  const values = res.headersDistinct['x-request-id'];
  const id = values?.length === 1 && values[0];
  return id && /^[A-Za-z0-9_.-]{1,128}$/.test(id)
    ? createHash('sha256').update(id).digest('hex') : null;
}

export async function readResponse(res, decodeBody = decode) {
  const single = key => res.headersDistinct[key]?.length === 1 ? res.headersDistinct[key][0] : null;
  const reference_sha256 = reference(res);
  const fail = outcome => ({outcome,reference_sha256});
  const code = res.statusCode;
  if (code === 401 || code === 403) return fail('authorization');
  if (code === 429) return fail('rate_limited');
  if ([400,404,422].includes(code)) return fail('unsupported');
  if (code !== 200) return fail(code >= 500 ? 'unavailable' : 'http');
  if (!media.test(single('content-type')) || ('content-encoding' in res.headersDistinct &&
    !/^identity$/i.test(single('content-encoding')))) return fail('media');
  const data = Buffer.alloc(proposal.response_byte_limit);
  let count = 0;
  try {
    for await (const chunk of res) {
      if (chunk.length > data.length-count) return fail('invalid_stream');
      count += chunk.copy(data, count);
    }
    if (!res.complete || res.rawTrailers.length) return fail('invalid_stream');
    return {...decodeBody(data.subarray(0, count)), reference_sha256};
  } catch { return fail('invalid_stream'); }
}

// One fresh TLS connection with no redirects, client retries, proxy or alternate route.
export function send(token) {
  return new Promise(resolve => {
    let reference_sha256 = null;
    const deadline = performance.now()+proposal.deadline_ms;
    const req = request(proposal.destination, {
      method:proposal.method, agent:false, rejectUnauthorized:true, minVersion:'TLSv1.2',
      maxHeaderSize:16384, headers:{authorization:'Bearer '+token, accept:'text/event-stream',
        'accept-encoding':'identity', 'content-type':'application/json', 'content-length':body.length,
        connection:'close'}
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
      readResponse(res).then(finish, () => finish({outcome:'invalid_stream'}));
    });
    req.end(body);
  });
}
