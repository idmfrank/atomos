#!/usr/bin/env node
// Separate offline review. Never load the registration, vault or network client.
import fs from 'node:fs';
import path from 'node:path';
import {createHash} from 'node:crypto';
import {strictJson} from './strict-json.mjs';

const sha = value => createHash('sha256').update(JSON.stringify(value)).digest('hex');
const markers = ['m2-4-probe.json', 'm2-4-followup.json', 'm2-4-compat.json'];

function preview() {
  const body = {
    model: 'gpt-6.3-astra',
    input: [{role: 'user', content: 'Reply with only the digit for 2 + 3.'}],
    reasoning: {effort: 'low'},
    store: false,
    stream: true
  };
  const proposal = {
    policy: 'synthetic-review-v1',
    purpose: 'Check one streamed arithmetic answer and reported usage',
    method: 'POST', destination: 'https://api.openai.com/v1/responses',
    body, expected_text: '5', deadline_ms: 30000, response_byte_limit: 262144,
    provider_output_token_cap: null, route: 'chatgpt_plan',
    max_requests: 1, retries: 0, redirects: 0, tools: 0, incremental_spend: 0
  };
  return {
    proposal, body_sha256: sha(body), proposal_sha256: sha(proposal),
    blockers: ['provider_output_limit_unsupported'],
    required_reviews: ['account_continuity', 'outstanding_usage', 'plan_and_model_access',
      'request_limits_and_pricing', 'durable_one_use_approval', 'transport_and_decoder']
  };
}

function check(condition) {
  if (!condition) throw Error('inconsistent');
}

// Only recognize the existing linked, unresolved reservation format. A different
// state requires independent review, even if a file claims settlement.
function readMarker(file) {
  const {O_RDONLY, O_NOFOLLOW, O_NONBLOCK} = fs.constants;
  const fd = fs.openSync(file, O_RDONLY | O_NOFOLLOW | O_NONBLOCK);
  try {
    const m = fs.fstatSync(fd);
    check(m.isFile() && m.uid === process.getuid() && m.nlink === 1 &&
      (m.mode & 0o7777) === 0o600 && m.size > 0 && m.size <= 65536);
    const data = Buffer.alloc(m.size + 1);
    let n = 0;
    while (n < data.length) {
      const count = fs.readSync(fd, data, n, data.length - n, null);
      if (!count) break;
      n += count;
    }
    check(n === m.size && m.ctimeMs === fs.fstatSync(fd).ctimeMs);
    const text = new TextDecoder('utf-8', {fatal: true}).decode(data.subarray(0, n));
    const record = strictJson(text);
    check(JSON.stringify(record) + '\n' === text);
    return record;
  } finally {
    fs.closeSync(fd);
  }
}

function retained(dir) {
  check(process.platform === 'linux' && path.isAbsolute(dir) && fs.realpathSync(dir) === dir);
  const {O_RDONLY, O_DIRECTORY, O_NOFOLLOW} = fs.constants;
  const fd = fs.openSync(dir, O_RDONLY | O_DIRECTORY | O_NOFOLLOW);
  try {
    const m = fs.fstatSync(fd, {bigint: true});
    check(m.uid === BigInt(process.getuid()) && (m.mode & 0o7777n) === 0o700n);
    const root = '/proc/self/fd/' + fd;
    const idle = () => {
      for (const name of ['writer.lock', 'registration-pending.json']) {
        check(!fs.lstatSync(path.join(root, name), {throwIfNoEntry: false}));
      }
    };
    idle();
    const records = markers.map(name => readMarker(path.join(root, name)));
    idle();
    check(fs.fstatSync(fd, {bigint: true}).ctimeNs === m.ctimeNs);
    const first = records[0];
    const digest = s => typeof s === 'string' && /^[a-f0-9]{64}$/.test(s);
    check(digest(first.binding) && digest(first.request_sha256) && typeof first.model === 'string' &&
      first.model.length > 0 && !Object.hasOwn(first, 'attempt'));
    let retained = 0;
    for (const [i, r] of records.entries()) {
      check(r.version === 1 && r.binding === first.binding && r.request_sha256 === first.request_sha256 &&
        r.model === first.model && Number.isSafeInteger(r.created_ms) && r.created_ms > 0 &&
        r.created_ms <= Date.now() && r.state === 'unknown' && r.outcome === 'unvalidated' &&
        r.reported_tokens === null && r.unknown_usage === true &&
        r.reserved_planning_tokens === 1024 && r.charged_planning_units === 1024);
      if (i > 0) {
        check(r.attempt === i + 1 && r.created_ms >= records[i - 1].created_ms &&
          r.previous_record_sha256 === sha(records[i - 1]) && r.prior_usage_unknown === true &&
          r.prior_retained_planning_units === retained &&
          r.cumulative_planning_units === retained + r.charged_planning_units);
      }
      retained += r.charged_planning_units;
    }
    check(records[2].original_record_sha256 === sha(first));
    return {records: records.length, retained_planning_units: retained,
      provider_usage: 'unknown', account_verified: false};
  } finally {
    fs.closeSync(fd);
  }
}

const [command, dir, ...extra] = process.argv.slice(2);
const blocked = {live_inference_enabled: false, authorized_requests: 0};
try {
  let result;
  if (command === 'preview' && dir === undefined) result = preview();
  else if (command === 'retained' && dir && !extra.length) result = retained(dir);
  else throw Error('usage');
  console.log(JSON.stringify({...blocked, ...result}, null, 2));
} catch {
  console.error(JSON.stringify({...blocked, error: 'review_unavailable'}));
  process.exitCode = 1;
}
