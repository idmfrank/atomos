// Owner-only cold path. Hold the existing writer lock through review and settlement.
import fs from 'node:fs';
import path from 'node:path';
import {createHash, randomBytes} from 'node:crypto';
import {openRead, withStore} from './store.mjs';
import {seal, unseal} from './vault.mjs';
import {catalogAllowed, require} from './protocol.mjs';
import {preview} from './proposal.mjs';

const hash = value => createHash('sha256').update(JSON.stringify(value)).digest('hex');
const limits = Object.freeze({policy:'personal-plan-once-v1', task:'arithmetic',
  max_input:922000, max_output_including_reasoning:128000, max_tools:0,
  new_calls:1, aggregate_calls:4, aggregate_planning_units:1053072,
  incremental_spend:0, app_credits:false, app_limit_below_100_percent:true});
const {proposal, proposal_sha256, body_sha256} = preview();
const reservation = limits.max_input + limits.max_output_including_reasoning;
const ttl = 120000;

// Separate encrypted records survive sign-out and older auth-only clients.
// An incomplete exclusive create blocks recovery instead of authorizing another send.
function journal(dir, pass, host) {
  const file = key => path.join(dir, 'qualification-' + key + '.json');
  const aad = key => host + '/qualification/' + key;
  return {
    read(key) {
      const name = file(key);
      if (!fs.lstatSync(name, {throwIfNoEntry:false})) return null;
      return unseal(openRead(name), pass, aad(key));
    },
    write(key, record) {
      const data = JSON.stringify(seal(record, pass, aad(key))) + '\n';
      const fd = fs.openSync(file(key), 'wx', 0o600);
      try { fs.writeFileSync(fd, data); fs.fsyncSync(fd); }
      finally { fs.closeSync(fd); }
      const parent = fs.openSync(dir, 'r');
      try { fs.fsyncSync(parent); } finally { fs.closeSync(parent); }
    }
  };
}

// Project only recognized categories into the encrypted receipt and owner output.
// Older receipts have no diagnostic. Never infer missing evidence from an outcome.
function safeMedia(d) {
  if (d?.http_status !== 200) return null;
  const {content_type,content_encoding,request_id} = d;
  if (!['absent','multiple','event_stream','unsupported_charset','unsupported_parameters',
    'json','problem_json','html','plain_text','other'].includes(content_type) ||
    !['absent','multiple','identity','gzip','br','deflate','zstd','other'].includes(content_encoding) ||
    !['absent','multiple','hashed','invalid'].includes(request_id)) return null;
  return {http_status:200,content_type,content_encoding,request_id};
}

function result(reply) {
  const ref = reply?.reference_sha256;
  const reference_sha256 = typeof ref === 'string' && /^[0-9a-f]{64}$/.test(ref) ? ref : null;
  const outcome = ['matched','mismatch','refused','failed','authorization','unsupported',
    'rate_limited','unavailable','http','media','timeout','invalid_stream','transport']
    .includes(reply?.outcome) ? reply.outcome : 'transport';
  const unknown = {outcome, reference_sha256, usage:null, usage_status:'unknown',
    retained_units:reservation, verified:false};
  if (outcome === 'media') {
    const diagnostic = safeMedia(reply.media_diagnostic);
    return diagnostic ? {...unknown, media_diagnostic:diagnostic} : unknown;
  }
  if (!reply?.usage || !['matched','mismatch','refused','failed'].includes(outcome)) return unknown;
  const {input, output, cached, reasoning} = reply.usage;
  if (![input,output,cached,reasoning,input+output].every(n => Number.isSafeInteger(n) && n >= 0)
      || cached > input || reasoning > output || !input || (outcome === 'matched' && !output))
    return unknown;
  const over = input > limits.max_input || output > limits.max_output_including_reasoning;
  return {outcome, reference_sha256, usage:{input,output,cached,reasoning},
    usage_status:over ? 'overrun' : 'reported', retained_units:input+output,
    verified:!over && outcome === 'matched' && !!reference_sha256};
}

export function qualify(dir, pass, operation = null) {
  return withStore(dir, pass, async store => {
    const p = store.profile, prior = p.continuity;
    require(prior && !store.pendingRegistration, 'returning_account_required');
    const log = journal(dir, pass, p.host);
    if (operation) {
      const expected = new Set(['host.json','profile.json','writer.lock',
        'qualification-review.json','qualification-intent.json','qualification-receipt.json']);
      const entries = fs.opendirSync(dir);
      try {
        for (let entry; (entry = entries.readSync()); )
          require(expected.delete(entry.name), 'unreviewed_store_state');
      } finally { entries.closeSync(); }
    }
    const binding = hash([p.host,p.client_id,p.subject,prior]);
    const waiting = log.read('review'), intent = log.read('intent'), receipt = log.read('receipt');
    const summary = {prior_records:prior.records, prior_provider_usage:prior.provider_usage,
      prior_retained_units:prior.retained_planning_units, authorized_requests:0};
    if (waiting || intent || receipt) {
      require(waiting?.binding === binding && (!intent || intent.review === hash(waiting)) &&
        (!receipt || (intent && receipt.intent === hash(intent))), 'journal_conflict');
      if (intent || receipt || !operation) {
        require(!operation, 'already_consumed_check_status');
        const state = receipt ? 'closed' : intent ? 'interrupted' : 'no_authority';
        return {...summary, state, ...(receipt?.result ?? (intent ? result(null) : {}))};
      }
      // A stale review carries no approval. Never resume or accept its challenge.
      require(Date.now() >= waiting.expires_ms, 'review_in_progress');
      fs.unlinkSync(path.join(dir, 'qualification-review.json'));
    }
    if (!operation) return {...summary, state:'unused'};
    const check = now => {
      catalogAllowed(p, Math.floor(now/1000));
      require(p.expires_at*1000 > now + proposal.deadline_ms + 5000, 'grant_too_short');
      require(prior.records + 1 <= limits.aggregate_calls &&
        prior.retained_planning_units + reservation <= limits.aggregate_planning_units &&
        proposal_sha256 === '16a52cbbedfaeea323954b7ce8c59e522989d48e8645c9f49e636ea0277f7f9d',
        'policy_conflict');
    };
    const created_ms = Date.now(), start = performance.now();
    check(created_ms);
    const review = {state:'waiting_approval', binding, proposal_sha256, body_sha256,
      limits, created_ms, expires_ms:created_ms+ttl, nonce:randomBytes(16).toString('hex')};
    log.write('review', review);
    const digest = hash(review);
    const accepted = await operation.confirm({...summary, proposal:structuredClone(proposal),
      body_sha256, limits, reserved_units:reservation, expires_ms:review.expires_ms, approval_sha256:digest});
    const current = () => {
      const now = Date.now();
      return now >= created_ms && now < review.expires_ms && performance.now()-start < ttl;
    };
    if (accepted !== digest || !current()) return {...summary, state:'not_approved'};
    check(Date.now());
    const consumed = {review:digest, state:'consumed', reserved:reservation, usage:'unknown'};
    log.write('intent', consumed);
    // Nothing after this point can reopen the one use, even on process loss.
    let reply;
    try {
      check(Date.now());
      if (current()) reply = await operation.send(p.access_token);
    } catch { /* Keep the full reservation. Never log an exception from transport. */ }
    const settled = result(reply);
    log.write('receipt', {intent:hash(consumed), result:settled});
    return {...summary, state:'closed', ...settled};
  }, {existing:true});
}
