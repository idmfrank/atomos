// Offline admission boundary. The trusted supervisor owns the grant and transport.
// No listener, account lookup, token return, automatic retry or live transport.
import { createHash } from 'node:crypto';
import { lstatSync, realpathSync } from 'node:fs';
import { join } from 'node:path';
import { DatabaseSync } from 'node:sqlite';
import { inspectAccount } from '../auth/chat-grant.mjs';
import { catalogAllowed } from '../auth/protocol.mjs';

export const MODEL = 'gpt-6.3-astra';
export const RESERVE = 1_050_000;
const identifier = x => typeof x === 'string' && /^[a-zA-Z0-9_-]{1,80}$/.test(x);
const integer = Number.isSafeInteger;
const localTools = new Set(['function', 'custom', 'namespace']);
const keys = new Set(['model', 'instructions', 'input', 'tools', 'tool_choice',
  'parallel_tool_calls', 'reasoning', 'store', 'stream', 'include', 'prompt_cache_key',
  'text', 'client_metadata']);

// Owner integration ends at a zero-authority preview. Never open a second
// writable ledger against the same account or reuse the transfer-era totals.
export async function accountPreview(dir, pass, anchor) {
  const status = await inspectAccount(dir, pass, anchor);
  const total = status.prior_retained_units + RESERVE;
  if (!integer(total) || status.authorized_requests !== 0 || status.live_inference_enabled !== false)
    throw Error('invalid preview');
  return { ...status, model: MODEL, reserved_per_request: RESERVE, projected_units_for_one: total };
}

function valid(body) {
  if (body?.model !== MODEL || body.stream !== true || body.store !== false ||
      Object.keys(body).some(k => !keys.has(k)) || !Array.isArray(body.input) ||
      !body.input.length || body.input.some(i => !i || i.role === 'system')) return false;
  const tools = body.tools ?? [];
  const local = t => localTools.has(t?.type) &&
    (t.type !== 'namespace' || (Array.isArray(t.tools) && t.tools.every(local)));
  return Array.isArray(tools) && tools.every(local) && body.input.every(i =>
    i.type !== 'additional_tools' || (Array.isArray(i.tools) && i.tools.every(local)));
}

function checkGrant(g, now) {
  if (!identifier(g.id) || !identifier(g.project) || !identifier(g.task) ||
      !integer(g.calls) || g.calls < 1 || g.calls > 8 ||
      !integer(g.until) || g.until <= now || g.until > now + 14_400 ||
      g.included !== true || g.credits !== false || g.capped !== true ||
      !integer(g.prior) || g.prior < 0 || !integer(g.ceiling) ||
      g.ceiling < g.prior + RESERVE) throw Error('grant denied');
}

// One private journal per installation. One active lease across all projects.
// A pending debit survives process death. A replacement cannot erase a pause.
export class Broker {
  #db;
  #grant;
  #profile;
  #simulate;
  #clock;
  #flight;
  constructor(directory, grant, profile, simulate, clock = () => Math.floor(Date.now() / 1000)) {
    const stat = lstatSync(directory);
    if (realpathSync(directory) !== directory || !stat.isDirectory() || stat.uid !== process.getuid() || (stat.mode & 0o077))
      throw Error('private directory required');
    checkGrant(grant, clock());
    if (profile?.continuity?.retained_planning_units !== grant.prior ||
        profile.continuity.chain_sha256 !== grant.chain || !/^[a-f0-9]{64}$/.test(grant.chain))
      throw Error('history mismatch');
    this.#grant = Object.freeze({ ...grant });
    if (!profile.client_id || !profile.subject) throw Error('account required');
    this.#profile = structuredClone(profile);
    this.#simulate = simulate;
    this.#clock = clock;
    const db = this.#db = new DatabaseSync(join(directory, 'broker.sqlite'));
    db.exec('PRAGMA synchronous=FULL; PRAGMA busy_timeout=1000;' +
      'CREATE TABLE IF NOT EXISTS lease (slot INTEGER PRIMARY KEY CHECK(slot=1),' +
      ' grant TEXT NOT NULL, state TEXT NOT NULL);' +
      'CREATE TABLE IF NOT EXISTS debit (key TEXT PRIMARY KEY, state TEXT NOT NULL,' +
      ' units INTEGER NOT NULL, digest TEXT UNIQUE NOT NULL);');
    const binding = createHash('sha256').update(JSON.stringify([
      profile.client_id, profile.subject, Object.keys(grant).sort().map(k => [k, grant[k]]),
    ])).digest('hex');
    db.prepare("INSERT OR IGNORE INTO lease VALUES (1, ?, 'ready')").run(binding);
    if (db.prepare('SELECT grant FROM lease').get().grant !== binding) {
      db.close();
      throw Error('grant mismatch');
    }
  }

  close() { this.#db.close(); }

  status() {
    const row = this.#db.prepare('SELECT state, (SELECT count(*) FROM debit) AS calls,' +
      ' (SELECT coalesce(sum(units),0) FROM debit) AS units FROM lease').get();
    return { state: row.state, calls: row.calls, retained: this.#grant.prior + row.units };
  }

  #atomic(action) {
    this.#db.exec('BEGIN IMMEDIATE');
    try {
      const result = action();
      this.#db.exec('COMMIT');
      return result;
    } catch (e) {
      this.#db.exec('ROLLBACK');
      throw e;
    }
  }

  stop() {
    this.#db.exec("UPDATE lease SET state='stopped' WHERE state IN ('ready','pending')");
    this.#flight?.abort();
  }

  async request({ project, task, id, body }) {
    const g = this.#grant;
    if (project !== g.project || task !== g.task || !identifier(id))
      return { state: 'denied' };
    let raw;
    try {
      raw = JSON.stringify(body);
      if (Buffer.byteLength(raw) > 262144 || !valid(body)) return { state: 'denied' };
    } catch { return { state: 'denied' }; }
    const digest = createHash('sha256').update(raw).digest('hex');
    const db = this.#db;
    const admission = this.#atomic(() => {
      const s = this.status();
      if (s.state !== 'ready') return s.state;
      if (db.prepare('SELECT 1 FROM debit WHERE key=? OR digest=?').get(id, digest))
        return 'duplicate';
      const now = this.#clock();
      if (now >= g.until) return 'expired';
      if (s.calls >= g.calls || s.retained + RESERVE > g.ceiling) return 'exhausted';
      try {
        if (!catalogAllowed(this.#profile, now)) return 'locked';
      } catch { return 'locked'; }
      db.prepare("INSERT INTO debit VALUES (?, 'pending', ?, ?)").run(id, RESERVE, digest);
      db.exec("UPDATE lease SET state='pending'");
      return 'accepted';
    });
    if (admission !== 'accepted') return { state: admission };

    let state = 'uncertain', units = RESERVE, response, timer;
    const abort = this.#flight = new AbortController();
    try {
      // The adapter returns a typed terminal result. Never parse provider streams here.
      const result = await Promise.race([
        new Promise((_, reject) => {
          abort.signal.addEventListener('abort', () => reject(Error('interrupted')), { once: true });
          timer = setTimeout(() => abort.abort(), Math.min(30, g.until - this.#clock()) * 1000);
        }),
        this.#simulate(JSON.parse(raw), this.#profile.access_token, abort.signal),
      ]);
      const u = result.usage;
      if (result.status === 429 || result.code === 'subscription_sharing_usage_limit_exceeded')
        state = 'paused';
      else if (result.status === 200 && result.completed === true && !result.code &&
               integer(u?.input) && u.input >= 0 && u.input <= 922000 &&
               integer(u.output) && u.output >= 0 && u.output <= 128000 &&
               u.input + u.output > 0 && typeof result.text === 'string' &&
               Buffer.byteLength(result.text) <= 65536 && result.text.length > 0 &&
               ![this.#profile.access_token, this.#profile.refresh_token, this.#profile.id_token]
                 .some(secret => secret && result.text.includes(secret))) {
        units = u.input + u.output;
        state = 'ready';
        response = { text: result.text, usage: { input: u.input, output: u.output } };
      }
    } catch { /* Delivery is ambiguous. Retain the full reservation. */ }
    finally {
      clearTimeout(timer);
      this.#flight = undefined;
    }
    return this.#atomic(() => {
      if (this.status().state !== 'pending') return { state: 'stopped' };
      db.prepare('UPDATE debit SET state=?, units=? WHERE key=?')
        .run(response ? 'completed' : state, units, id);
      db.prepare('UPDATE lease SET state=?').run(state);
      return { state, ...response };
    });
  }
}
