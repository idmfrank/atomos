// No real account directory is accepted. Run via test_qualification.py with sockets denied.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { createInterface } from 'node:readline';
import { fileURLToPath } from 'node:url';
import { renewOffline } from './qualification-auth.test.mjs';
import { fixture, pass, token, answer } from '../auth/session-fixture.mjs';
import { browserProvider } from '../auth/openai-provider.mjs';
import { chatGrant, codexPrompt, codexPreview, inspectAccount } from '../auth/chat-grant.mjs';
import { qualifiedTurn, projectTurn, ownerTurn } from './qualification.mjs';

const anchor = 'a'.repeat(32);
const root = fs.mkdtempSync(path.join(os.tmpdir(), 'codex-test-'));
const dir = path.join(root, 'history');
const account = { dir, pass, anchor };
const request = { id: 'request_0', body: { model: 'gpt-6.3-astra', stream: true, store: false,
  input: [{ type: 'message', role: 'user', content: [{ type: 'input_text', text: codexPrompt }] }] } };
const good = fs.readFileSync(fileURLToPath(new URL(
  '../../crates/atomos-provider/fixtures/qualification.sse', import.meta.url)), 'utf8').trimEnd() + '\n\n';
const expected = { model: 'gpt-6.3-astra', input: [{ role: 'user', content: codexPrompt }],
  reasoning: { effort: 'low' }, store: false, stream: true };
let sends = 0, prepares = 0;

function simulation(status = 200, stream = good) {
  const provider = browserProvider(codexPrompt, async (url, { method, headers }, wire) => {
    sends++;
    assert.equal(url, 'https://api.openai.com/v1/responses');
    assert.equal(method, 'POST');
    assert.equal(wire, JSON.stringify(expected));
    assert.equal(headers.authorization, 'Bearer ' + token);
    assert.deepEqual(Object.keys(headers).sort(), ['accept', 'accept-encoding', 'authorization',
      'connection', 'content-length', 'content-type', 'x-client-request-id']);
    return { statusCode: status, headersDistinct: {}, rawTrailers: [], complete: true,
      destroy() {}, async *[Symbol.asyncIterator]() { yield Buffer.from(stream); } };
  });
  return { allowAuth: true, includedOnly: true, idle: () => true,
    prepare: (store, model) => {
      prepares++;
      assert.equal(model, expected.model);
      return store.profile;
    },
    confirm: review => {
      assert.deepEqual(review.body, expected);
      assert.equal(review.max_requests, 1);
      assert.equal(review.app_credits, false);
      return review.decision;
    },
    send: provider,
  };
}

async function exercise(approval) {
  const preview = await codexPreview(dir, pass, anchor);
  assert.equal(preview.state, 'unused');
  assert.equal(preview.authorized_requests, 0);
  assert.deepEqual(preview.terms.body, expected);
  const before = preview.terms.prior_retained_units;
  assert.equal(preview.terms.aggregate_planning_units, before + 1050000);
  for (const bad of [{ ...request, id: 'request_1' }, { body: {} },
    ...[{ stream: false }, { store: true }, { input: [] }, { model: 'other' },
      { input: [{ ...request.body.input[0], content: [{ type: 'input_text', text: 'other' }] }] }]
      .map(change => ({ ...request, body: { ...request.body, ...change } }))]) {
    assert.throws(() => projectTurn(bad));
  }
  const extra = structuredClone(request);
  extra.body.input.unshift({ type: 'message', role: 'developer', content: 'LOCAL ONLY' });
  extra.body.client_metadata = { path: 'PRIVATE' };
  extra.body.tools = [{ type: 'web_search' }];
  assert.deepEqual(projectTurn(extra).body, expected);
  await assert.rejects(ownerTurn(request, account, { ...simulation(), readerUpdated: false }));
  for (const change of [{ includedOnly: false }, { allowAuth: false }, { idle: () => false }])
    await assert.rejects(qualifiedTurn(request, account, { ...simulation(), ...change }));
  await assert.rejects(qualifiedTurn(request, { ...account, anchor: 'b'.repeat(32) }, simulation()));
  assert.equal(prepares, 0);
  await assert.rejects(qualifiedTurn(request, account, { ...simulation(), confirm: () => null }));
  await assert.rejects(qualifiedTurn(request, account, { ...simulation(),
    prepare: () => { throw Error('no catalog'); } }));
  assert.equal(sends, 0);
  assert.deepEqual(await codexPreview(dir, pass, anchor), preview);

  await renewOffline({ account, target: path.join(root, 'renewed'), request: extra, stream: good, expected });
  const cases = [
    ['paused', simulation(429, '{"error":{"code":"rate_limit_exceeded"}}')],
    ['unknown', simulation(200, good.slice(0, 120))],
    ['unknown', { ...simulation(), send: () => { throw Error('interrupted'); } }],
    ['mismatch', simulation(200, good.replaceAll('"5"', '"6"'))],
  ];
  for (const [i, [outcome, op]] of cases.entries()) {
    const copy = path.join(root, 'case-' + i);
    fs.cpSync(dir, copy, { recursive: true });
    const target = { ...account, dir: copy };
    const { receipt, result } = await qualifiedTurn(request, target, op);
    assert.equal(receipt.outcome, outcome);
    assert.deepEqual(result, { state: 'denied' });
    assert.equal(receipt.retained_units, outcome === 'mismatch' ? 47 : 1050000);
    assert.deepEqual(await codexPreview(copy, pass, anchor), receipt);
    await assert.rejects(qualifiedTurn(request, target, simulation()), /closed/);
  }

  // The actual app server supplies the request. Exercise the pinned SDK and
  // independent verifier before releasing the exact answer back to the client.
  console.log('ready');
  const input = createInterface({ input: process.stdin });
  const { value: line } = await input[Symbol.asyncIterator]().next();
  input.close();
  const count = sends;
  const { receipt, result } = await qualifiedTurn(JSON.parse(line), account, simulation());
  assert.equal(receipt.outcome, 'matched');
  assert.equal(sends, count + 1);
  console.log(JSON.stringify({ ...result, ledger: receipt.outcome }));
  assert.deepEqual(await codexPreview(dir, pass, anchor), receipt);
  assert.equal((await inspectAccount(dir, pass, anchor)).prior_retained_units, before + 47);
  await assert.rejects(qualifiedTurn(request, account, simulation()), /closed/);
  assert.equal(sends, count + 1);

  let seen = false, browser = { phase: 'closed', approval, serial: 0 };
  const session = await chatGrant({ dir, pass, project: anchor, limit: 1,
    rpc: a => {
      if (a.kind === 'inspect') return { ...browser };
      assert.equal(a.serial, a.kind === 'finish' ? 1 : 0);
      if (a.kind === 'open') {
        browser = { ...browser, phase: 'queued', grant: a.grant, remaining: 1, expires: a.expires,
          text: 'Synthetic browser regression', key: 'sample' };
        return { phase: 'ready', grant: a.grant };
      }
      if (a.kind === 'claim') return { phase: 'sending', grant: a.grant, serial: 1 };
      assert.equal(a.kind, 'finish');
      assert.deepEqual(a.answer, answer.answer);
      return { phase: 'closed', grant: a.grant };
    }, operation: { includedOnly: true, stopped: () => false, prepare: s => s.profile,
      send: () => answer, confirm: review => {
      assert.equal(review.prior_retained_units, before + 47);
      assert.equal(review.prior_calls, preview.terms.prior_calls + 1);
      seen = true;
      return review.grant;
    } } });
  assert(seen && session);
  assert.equal(await session.step(), 'closed');
  const after = await inspectAccount(dir, pass, anchor);
  assert.equal(after.prior_calls, preview.terms.prior_calls + 2);
  assert.equal(after.prior_retained_units, before + 47 + 14);
  assert.deepEqual(after.codex, receipt);
  console.log('settled');
}

try {
  const approval = await fixture(dir);
  const rpc = a => a.kind === 'inspect' ? { phase: 'closed', approval, serial: 0 }
    : { phase: 'ready', grant: a.grant };
  await chatGrant({ dir, pass, project: anchor, rpc, limit: 1,
    operation: { includedOnly: true, stopped: () => false, confirm: r => r.grant } });
  await exercise(approval);
} finally {
  fs.rmSync(root, { recursive: true, force: true });
}
