// Socket-activated offline peer. This program has no account, transport switch or live path.
import OpenAI from 'openai';
import {isDeepStrictEqual} from 'node:util';
import {openSync, readSync, closeSync, fstatSync} from 'node:fs';
import {createServer} from 'node:net';
import {strictJson} from './strict-json.mjs';
import {checkWire, sdkAnswer} from './sdk-answer.mjs';
import {preview} from './proposal.mjs';

function check(ok) {
  if (!ok) throw Error('offline_chat_refused');
}

function read(fd, limit) {
  const buffer = Buffer.alloc(limit + 1);
  let used = 0;
  while (used <= limit) {
    const count = readSync(fd, buffer, used, buffer.length - used);
    if (!count) break;
    used += count;
  }
  check(used > 0 && used <= limit);
  return new TextDecoder('utf-8', {fatal:true}).decode(buffer.subarray(0, used));
}

async function run(data) {
  const body = strictJson(new TextDecoder('utf-8', {fatal:true}).decode(data));
  const {proposal} = preview();
  const text = body.input[0].content;
  check(typeof text === 'string' && text.trim() && Buffer.byteLength(text) <= 2048);
  const sample = text === proposal.body.input[0].content;
  proposal.body.input[0].content = text;
  check(isDeepStrictEqual(body, proposal.body));

  const fd = openSync(new URL('./qualification.sse', import.meta.url), 'r');
  let wire;
  try { wire = read(fd, 16384).trimEnd() + '\n\n'; }
  finally { closeSync(fd); }
  // Both replies are synthetic. Never synthesize response content from input.
  if (!sample) wire = wire.replaceAll('"5"', '"Offline SDK example. No action was taken."');
  const bytes = Buffer.from(wire);
  let calls = 0;
  const client = new OpenAI({
    apiKey:'offline-only', baseURL:'https://offline.invalid/v1',
    organization:null, project:null, maxRetries:0, timeout:1500, logLevel:'off',
    fetch:async (url, init) => {
      check(++calls === 1 && String(url) === 'https://offline.invalid/v1/responses');
      check(init.method === 'POST' && isDeepStrictEqual(strictJson(init.body), body));
      return new Response(bytes, {headers:{'content-type':'text/event-stream'}});
    }
  });
  const events = [];
  for await (const event of await client.responses.create(body)) {
    check(events.length < 128);
    events.push(event);
  }
  check(calls === 1 && !checkWire(bytes, events));
  const record = JSON.stringify(sdkAnswer(events, body.model));
  check(Buffer.byteLength(record) <= 4096);
  return record;
}

// The supervisor retains the private Unix listener. Loading the SDK once
// amortizes startup over a burst without keeping an idle model process.
check(process.argv.length === 2 && fstatSync(3).isSocket());
let idle, busy = false;
function armIdle() {
  clearTimeout(idle);
  idle = setTimeout(() => server.close(), 120_000);
}
const server = createServer({allowHalfOpen:true}, socket => {
  socket.on('error', () => socket.destroy());
  if (busy) return socket.destroy();
  busy = true;
  clearTimeout(idle);
  const deadline = setTimeout(() => socket.destroy(), 2000);
  const input = Buffer.alloc(4096);
  let used = 0;
  socket.on('data', chunk => {
    if (used + chunk.length > input.length) return socket.destroy();
    used += chunk.copy(input, used);
  });
  socket.on('end', async () => {
    try {
      if (!socket.destroyed) socket.end(await run(input.subarray(0, used)));
    } catch {
      socket.destroy();
    }
  });
  socket.on('close', () => {
    clearTimeout(deadline);
    busy = false;
    armIdle();
  });
});
server.listen({fd:3}, armIdle);
