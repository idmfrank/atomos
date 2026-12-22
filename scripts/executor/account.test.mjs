// Execute only on a fresh disposable history with networking denied.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import { join } from 'node:path';
import { tmpdir } from 'node:os';
import { fixture, pass, answer } from '../auth/session-fixture.mjs';
import { inspectAccount, chatGrant } from '../auth/chat-grant.mjs';
import { withStore, openRead, saveChatLedger } from '../auth/store.mjs';
import { seal, unseal } from '../auth/vault.mjs';

const root = fs.mkdtempSync(join(tmpdir(), 'offline-account-'));
const dir = join(root, 'account');
const anchor = 'a'.repeat(32);
const inspect = () => inspectAccount(dir, pass, anchor);
const fingerprint = () => fs.readdirSync(dir).sort().map(name => {
  const file = join(dir, name);
  return [name, fs.statSync(file).ctimeMs, createHash('sha256').update(fs.readFileSync(file)).digest('hex')];
});

try {
  const approval = await fixture(dir);
  await assert.rejects(inspect(), /existing_session_journal_required/);
  const rpc = action => {
    if (action.kind === 'inspect') return { approval, phase: 'closed', serial: 0 };
    assert.equal(action.kind, 'open');
    return { grant: action.grant, phase: 'ready' };
  };
  await chatGrant({ dir, pass, project: anchor, rpc, limit: 1, operation: {
    includedOnly: true, confirm: review => review.grant, stopped: () => false,
  } });
  const original = fingerprint();
  const status = await inspect();
  assert.deepEqual(status, { access: 'current', prior_calls: 18, prior_retained_units: 13653100,
    prior_provider_usage: 'unknown', last_session: 'unused', capacity: 'unchecked',
    authorized_requests: 0, live_inference_enabled: false });
  await assert.rejects(inspectAccount(dir, pass, 'b'.repeat(32)), /session_history_conflict/);
  await assert.rejects(inspectAccount(dir, Buffer.alloc(32), anchor));
  assert.deepEqual(fingerprint(), original);
  const lock = join(dir, 'writer.lock');
  fs.mkdirSync(lock);
  await assert.rejects(inspect(), /account_busy/);
  fs.rmdirSync(lock);
  const file = join(dir, 'qualification-session.json');
  const host = openRead(join(dir, 'host.json')).host;
  const aad = host + '/project-session-v1';
  const journal = unseal(openRead(file), pass, aad);
  function append(record) {
    journal.records.push(record);
    saveChatLedger(dir, seal(journal, pass, aad));
  }
  append({ id: 'sample', state: 'answered', units: 14, usage: answer.usage });
  append({ id: 'hold', state: 'paused' });
  await withStore(dir, pass, s => s.save({ ...s.profile, expires_at: 1 }));
  const paused = fingerprint();
  assert.deepEqual(await inspect(), { ...status, access: 'renewal_required', prior_calls: 20,
    prior_retained_units: 14703114, last_session: 'paused' });
  assert.deepEqual(fingerprint(), paused);
  append({ id: 'bad', state: 'unknown', units: 0 });
  await assert.rejects(inspect(), /invalid_hold/);
  console.log('PASS read-only account, anchor, wrong passphrase, contention, expiry and retained holds');
} finally {
  fs.rmSync(root, { recursive: true, force: true });
}
