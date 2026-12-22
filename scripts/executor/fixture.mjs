// This is the only executable broker entry. No account path or destination option.
import assert from 'node:assert/strict';
import { randomBytes } from 'node:crypto';
import { mkdtempSync, rmSync, readFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { createInterface } from 'node:readline';
import { catalogAllowed, refreshed, SCOPES } from '../auth/protocol.mjs';
import { installReturning, withStore } from '../auth/store.mjs';
import { Broker, MODEL, RESERVE } from './broker.mjs';

process.umask(0o077);
const dir = mkdtempSync(tmpdir() + '/trial-');
const pass = randomBytes(32), vault = dir + '/account';
const continuity = { records: 3, retained_planning_units: 3072, provider_usage: 'unknown',
  chain_sha256: 'a'.repeat(64) };
const now = Math.floor(Date.now() / 1000);
const fake = randomBytes(32).toString('hex');
const grant = { id: 'trial', project: 'fixture', task: 'packing', until: now + 300,
  included: true, credits: false, capped: true, calls: 2, prior: 3072,
  chain: continuity.chain_sha256, ceiling: 3072 + 2 * RESERVE };
const body = { model: MODEL, stream: true, store: false, input: [{ role: 'user', content: 'sample' }] };
const ask = { project: grant.project, task: grant.task, id: 'first', body };
const next = { ...ask, id: 'second', body: { ...body, input: [{ role: 'user', content: 'again' }] } };
const answer = { status: 200, completed: true, text: 'PACKING', usage: { input: 20, output: 4 } };

async function test(profile) {
  const fresh = () => mkdtempSync(dir + '/journal-');
  let n = 0;
  const send = async (_, secret) => {
    assert.equal(secret, fake);
    n++;
    return answer;
  };
  for (const change of [{ included: false }, { credits: true }, { capped: false },
                        { calls: 0 }, { until: now }, { prior: 1 }, { chain: 'b'.repeat(64) }])
    assert.throws(() => new Broker(fresh(), { ...grant, ...change }, profile, send));
  const d = fresh();
  let clock = now;
  const b = new Broker(d, grant, profile, send, () => clock);
  assert.throws(() => new Broker(d, { ...grant, task: 'another' }, profile, send));
  assert.throws(() => new Broker(d, grant, { ...profile, subject: 'other' }, send));
  for (const change of [{ project: 'other' }, { task: 'other' }, { id: '' }])
    assert.equal((await b.request({ ...ask, ...change })).state, 'denied');
  for (const change of [{ model: 'other' }, { store: true }, { stream: false }, { url: 'override' },
      { tools: [{ type: 'web_search' }] }, { input: [{ role: 'system' }] },
      { tools: [{ type: 'namespace', tools: [{ type: 'file_search' }] }] },
      { input: [{ type: 'additional_tools', tools: [{ type: 'mcp' }] }] },
      { instructions: 'x'.repeat(262144) }])
    assert.equal((await b.request({ ...ask, body: { ...body, ...change } })).state, 'denied');
  clock += 301;
  assert.equal((await b.request(ask)).state, 'expired');
  assert.equal(n, 0);
  b.close();

  const stale = new Broker(fresh(), grant, { ...profile, scopes: [] }, send);
  assert.equal((await stale.request(ask)).state, 'locked');
  stale.close();
  const budget = new Broker(fresh(), { ...grant, ceiling: grant.prior + RESERVE }, profile, send);
  assert.equal((await budget.request(ask)).text, answer.text);
  assert.equal((await budget.request(next)).state, 'exhausted');
  budget.close();

  const journal = fresh();
  const active = new Broker(journal, grant, profile, send);
  const peer = new Broker(journal, grant, profile, send);
  const first = active.request(ask);
  assert.equal((await peer.request(next)).state, 'pending');
  assert.equal((await first).text, answer.text);
  assert.equal((await peer.request({ ...next, id: ask.id })).state, 'duplicate');
  assert.equal((await peer.request({ ...ask, id: next.id })).state, 'duplicate');
  assert.equal((await peer.request(next)).text, answer.text);
  assert.equal((await peer.request({ ...ask, id: 'extra', body: { ...body, instructions: 'more' } })).state,
    'exhausted');
  active.close();
  peer.close();
  assert.equal(n, 3);
  const raw = readFileSync(journal + '/broker.sqlite');
  for (const secret of [fake, profile.refresh_token, answer.text, 'sample', 'again'])
    assert(!raw.includes(secret));

  for (const [result, expected] of [
    [{ status: 429 }, 'paused'],
    [{ status: 200, code: 'subscription_sharing_usage_limit_exceeded' }, 'paused'],
    [{ ...answer, completed: false }, 'uncertain'],
    [{ ...answer, text: fake }, 'uncertain'],
    [{ ...answer, usage: null }, 'uncertain'],
    [{ ...answer, usage: { input: 100, output: -1 } }, 'uncertain'],
    [null, 'uncertain'],
  ]) {
    const path = fresh();
    const trial = new Broker(path, grant, profile, async () => {
      if (result === null) throw Error(fake);
      return result;
    });
    assert.deepEqual(await trial.request(ask), { state: expected });
    trial.close();
    const restart = new Broker(path, grant, profile, send);
    assert.deepEqual(restart.status(), { state: expected, calls: 1, retained: grant.prior + RESERVE });
    assert.equal((await restart.request(next)).state, expected);
    restart.close();
  }
  const stopping = new Broker(fresh(), grant, profile, async () => answer);
  const flight = stopping.request(ask);
  stopping.stop();
  assert.equal((await flight).state, 'stopped');
  assert.equal(stopping.status().retained, grant.prior + RESERVE);
  stopping.close();
  assert.equal(n, 3);
}

async function main() {
  installReturning(vault, pass, 'oaiapp_fixture', 'fixture', continuity);
  await withStore(vault, pass, s => s.save({ ...s.profile, status: 'active', access_token: fake,
    refresh_token: 'disposable-refresh', id_token: 'fixture-id', nonce: 'fixture', scopes: SCOPES,
    saved_at: now, expires_at: now + 3600 }));
  const profile = await withStore(vault, pass, s => s.profile);
  assert(catalogAllowed(profile, now));
  assert.throws(() => catalogAllowed(profile, now + 3601));
  const renewed = refreshed(profile, { token_type: 'Bearer', access_token: 'disposable-new',
    refresh_token: 'new-refresh', expires_in: 3600 }, null, now + 1);
  assert.deepEqual(renewed.continuity, continuity);
  if (process.argv[2] === 'test') return test(profile);
  if (['interrupt', 'recover'].includes(process.argv[2])) {
    // The supervisor supplies one disposable directory and the same grant deadline.
    const lease = { ...grant, until: Number(process.argv[3]) };
    const journal = new Broker(process.cwd(), lease, profile, async () => {
      if (process.argv[2] !== 'interrupt') throw Error('unexpected replay');
      console.log('reserved');
      return new Promise(() => {});
    });
    if (process.argv[2] === 'interrupt') await journal.request(ask);
    else {
      assert.deepEqual(journal.status(), { state: 'pending', calls: 1, retained: grant.prior + RESERVE });
      assert.equal((await journal.request(next)).state, 'pending');
    }
    journal.close();
    return;
  }
  assert.equal(process.argv[2], 'stdio');
  let count = 0;
  const broker = new Broker(dir, grant, profile, async (request, secret) => {
    assert.equal(secret, fake);
    assert(!JSON.stringify(request).includes(fake));
    return { ...answer, text: ++count === 1 ? 'PACKING' : 'RECORDED' };
  });
  console.log('ready');
  for await (const line of createInterface({ input: process.stdin })) {
    if (Buffer.byteLength(line) > 262144) throw Error('too large');
    const { id, body } = JSON.parse(line);
    const result = await broker.request({ project: grant.project, task: grant.task, id, body });
    console.log(JSON.stringify({ ...result, ledger: broker.status() }));
  }
  broker.close();
}

try { await main(); }
finally { rmSync(dir, { recursive: true, force: true }); }
