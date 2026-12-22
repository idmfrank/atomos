// Owner-only cold path. Hold the existing writer lock through review and settlement.
import fs from 'node:fs';
import path from 'node:path';
import {createHash, randomBytes, randomUUID} from 'node:crypto';
import {openRead, withStore} from './store.mjs';
import {seal, unseal} from './vault.mjs';
import {catalogAllowed, require} from './protocol.mjs';
import {safeFailure,safeDiagnostic,safeObservation} from './provider-failure.mjs';
import {safeDecoderDiagnostic} from './qualification-http.mjs';
import {preview,browserProposal} from './proposal.mjs';

const hash = value => createHash('sha256').update(JSON.stringify(value)).digest('hex');
const initialLimits = Object.freeze({policy:'personal-plan-once-v1', task:'arithmetic',
  max_input:922000, max_output_including_reasoning:128000, max_tools:0,
  new_calls:1, aggregate_calls:4, aggregate_planning_units:1053072,
  incremental_spend:0, app_credits:false, app_limit_below_100_percent:true});
const diagnosticLimits = Object.freeze({...initialLimits, policy:'personal-plan-media-once-v1',
  task:'diagnose_media', aggregate_calls:5, aggregate_planning_units:2103072});
const {proposal, proposal_sha256, body_sha256} = preview();
const reservation = initialLimits.max_input + initialLimits.max_output_including_reasoning;
const ttl = 120000;

// Separate encrypted records survive sign-out and older auth-only clients.
// An incomplete exclusive create blocks recovery instead of authorizing another send.
function journal(dir, pass, host, prefix = '') {
  const file = key => path.join(dir, 'qualification-' + prefix + key + '.json');
  const aad = key => host + '/qualification/' + prefix + key;
  return {
    expireReview() { fs.unlinkSync(file('review')); },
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
  const clean = {http_status:200,content_type,content_encoding,request_id};
  if (content_type === 'absent' &&
      ['empty','oversize','incomplete','invalid_stream','decoded'].includes(d.inspection))
    clean.inspection = d.inspection;
  return clean;
}

function result(reply) {
  const settled = settlement(reply);
  const diagnostic = safeMedia(reply?.media_diagnostic);
  if (diagnostic && (settled.outcome === 'media' || diagnostic.inspection))
    settled.media_diagnostic = diagnostic;
  if (settled.outcome === 'invalid_stream') {
    const detail = safeDecoderDiagnostic(reply?.decoder_diagnostic);
    if (detail) settled.decoder_diagnostic = detail;
  }
  const failure = safeFailure(reply?.provider_failure);
  if (failure && !['matched','mismatch','refused'].includes(settled.outcome))
    settled.provider_failure = failure;
  return settled;
}

function settlement(reply) {
  const ref = reply?.reference_sha256;
  const reference_sha256 = typeof ref === 'string' && /^[0-9a-f]{64}$/.test(ref) ? ref : null;
  const outcome = ['matched','mismatch','refused','failed','authorization','unsupported',
    'rate_limited','unavailable','http','media','timeout','invalid_stream','transport']
    .includes(reply?.outcome) ? reply.outcome : 'transport';
  const unknown = {outcome, reference_sha256, usage:null, usage_status:'unknown',
    retained_units:reservation, verified:false};
  if (!reply?.usage || !['matched','mismatch','refused','failed'].includes(outcome)) return unknown;
  const {input, output, cached, reasoning} = reply.usage;
  if (![input,output,cached,reasoning,input+output].every(n => Number.isSafeInteger(n) && n >= 0)
      || cached > input || reasoning > output || !input || (outcome === 'matched' && !output))
    return unknown;
  const over = input > initialLimits.max_input || output > initialLimits.max_output_including_reasoning;
  return {outcome, reference_sha256, usage:{input,output,cached,reasoning},
    usage_status:over ? 'overrun' : 'reported', retained_units:input+output,
    verified:!over && outcome === 'matched' && !!reference_sha256};
}

// Only the original, undiagnosed media rejection qualifies. The original
// review, intent and receipt form an authenticated chain. Never edit them.
function closedHistory(original, identity, limits, expected, error) {
  const review = original.read('review'), intent = original.read('intent');
  const receipt = original.read('receipt');
  require(review?.state === 'waiting_approval' && review.binding === identity &&
    review.proposal_sha256 === proposal_sha256 && review.body_sha256 === body_sha256 &&
    hash(review.limits) === hash(limits) &&
    Number.isSafeInteger(review.created_ms) && review.created_ms > 0 &&
    review.created_ms <= Date.now() && review.expires_ms === review.created_ms + ttl &&
    /^[0-9a-f]{32}$/.test(review.nonce) &&
    hash(intent) === hash({review:hash(review),state:'consumed',reserved:reservation,usage:'unknown'}) &&
    hash(receipt) === hash({intent:hash(intent),result:expected}), error);
  return hash([identity,receipt]);
}

function mediaHistory(original, identity) {
  return closedHistory(original, identity, initialLimits, result({outcome:'media'}),
    'original_media_receipt_required');
}

export function qualify(dir, pass, operation = null) {
  return attempt(dir, pass, operation, false);
}

export function diagnoseMedia(dir, pass, operation = null) {
  return attempt(dir, pass, operation, true);
}

function attempt(dir, pass, operation, diagnostic) {
  const limits = diagnostic ? diagnosticLimits : initialLimits;
  return withStore(dir, pass, async store => {
    const p = store.profile, prior = p.continuity;
    require(prior && !store.pendingRegistration, 'returning_account_required');
    const original = journal(dir, pass, p.host);
    const log = diagnostic ? journal(dir, pass, p.host, 'diagnostic-') : original;
    if (operation || diagnostic) {
      const expected = new Set(['host.json','profile.json','writer.lock',
        'qualification-review.json','qualification-intent.json','qualification-receipt.json']);
      if (diagnostic) {
        for (const key of ['review','intent','receipt'])
          expected.add('qualification-diagnostic-' + key + '.json');
      }
      if (!operation) for (const file of [...streamFiles,...completionFiles]) expected.add(file);
      const entries = fs.opendirSync(dir);
      try {
        for (let entry; (entry = entries.readSync()); )
          require(expected.delete(entry.name), 'unreviewed_store_state');
      } finally { entries.closeSync(); }
    }
    const identity = hash([p.host,p.client_id,p.subject,prior]);
    const binding = diagnostic ? mediaHistory(original, identity) : identity;
    const waiting = log.read('review'), intent = log.read('intent'), receipt = log.read('receipt');
    const summary = {prior_records:prior.records + (diagnostic ? 1 : 0),
      prior_provider_usage:prior.provider_usage,
      prior_retained_units:prior.retained_planning_units + (diagnostic ? reservation : 0),
      authorized_requests:0};
    if (diagnostic) summary.purpose = 'diagnose_media';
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
      log.expireReview();
    }
    if (!operation) return {...summary, state:'unused'};
    const recheck = diagnostic ? () => mediaHistory(original, identity) === binding : null;
    return runOnce({p, log, binding, summary, limits, operation, recheck});
  }, {existing:true});
}

async function runOnce({p, log, binding, summary, limits, operation, recheck, settle = result, selected}) {
  const {proposal,proposal_sha256,body_sha256}=selected ?? preview();
  const check = now => {
    catalogAllowed(p, Math.floor(now/1000));
    require(p.expires_at*1000 > now + proposal.deadline_ms + 5000, 'grant_too_short');
    const fits = (value, cap) => limits.max_tests ? value <= cap : value === cap;
    require(fits(summary.prior_records + 1,limits.aggregate_calls) &&
      fits(summary.prior_retained_units + reservation,limits.aggregate_planning_units) &&
      (selected ? limits.task==='browser_message' && proposal_sha256===hash(proposal) &&
        body_sha256===hash(proposal.body) :
        proposal_sha256 === '16a52cbbedfaeea323954b7ce8c59e522989d48e8645c9f49e636ea0277f7f9d'),
      'policy_conflict');
  };
  const created_ms = Date.now(), start = performance.now();
  check(created_ms);
  // Separate, random support reference. Never use it as provider evidence.
  const client_request_id = randomUUID();
  const review = {client_request_id, state:'waiting_approval', binding, proposal_sha256, body_sha256,
    limits, created_ms, expires_ms:created_ms+ttl, nonce:randomBytes(16).toString('hex')};
  log.write('review', review);
  const digest = hash(review);
  const accepted = await operation.confirm({...summary, proposal:structuredClone(proposal),
    request_headers:{'X-Client-Request-Id':client_request_id},
    body_sha256, limits, reserved_units:reservation, expires_ms:review.expires_ms, approval_sha256:digest});
  const current = () => {
    const now = Date.now();
    return now >= created_ms && now < review.expires_ms && performance.now()-start < ttl;
  };
  if (accepted !== digest || !current()) return {...summary, state:'not_approved'};
  if (recheck) {
    require(recheck() && hash(log.read('review')) === digest &&
      !log.read('intent') && !log.read('receipt'), 'journal_conflict');
    if (!current()) return {...summary, state:'not_approved'};
  }
  check(Date.now());
  const consumed = {review:digest, state:'consumed', reserved:reservation, usage:'unknown'};
  log.write('intent', consumed);
  // Nothing after this point can reopen the one use, even on process loss.
  let reply;
  try {
    check(Date.now());
    if (current()) {
      if (selected) operation.claim(digest);
      check(Date.now());
      if (current()) reply = await operation.send(p.access_token, client_request_id);
    }
  } catch { /* Keep the full reservation. Never log an exception from transport. */ }
  const settled = settle(reply);
  log.write('receipt', {intent:hash(consumed), result:settled});
  if (selected) operation.finish(digest,settled,reply?.answer);
  return {...summary, state:'closed', ...settled};
}

// The stream policy is restricted to the two previously closed media records.
// A private limit is pinned by the first consumed review. It grants no sends.
const keys = ['review','intent','receipt'];
const streamFiles = [1,2].flatMap(n => keys.map(k => 'qualification-stream-' + n + '-' + k + '.json'));
const missingHeaders = result({outcome:'media',media_diagnostic:{
  http_status:200,content_type:'absent',content_encoding:'absent',request_id:'absent'}});

function streamLimits(max) {
  require(max === 1 || max === 2, 'stream_limit_required');
  return Object.freeze({...initialLimits,policy:'personal-plan-stream-v1',task:'stream_check',
    max_tests:max, aggregate_calls:diagnosticLimits.aggregate_calls+max,
    aggregate_planning_units:diagnosticLimits.aggregate_planning_units+max*reservation});
}

// Check the exact sealed files again after interactive review. Avoid keeping
// credentials or raw account records in the history snapshot.
function snapshot(dir, skip, extra = [], omitProfile = false) {
  const allowed = new Set(['host.json','profile.json','writer.lock',...streamFiles,...extra]);
  for (const prefix of ['','diagnostic-'])
    for (const key of keys) allowed.add('qualification-' + prefix + key + '.json');
  const entries = fs.opendirSync(dir), files = [];
  try {
    for (let e; (e = entries.readSync()); ) {
      require(allowed.delete(e.name), 'unreviewed_store_state');
      if (e.name !== 'writer.lock' && e.name !== skip && !(omitProfile && e.name==='profile.json'))
        files.push([e.name,hash(openRead(path.join(dir,e.name)))]);
    }
  } finally { entries.closeSync(); }
  return hash(files.sort(([a],[b]) => a.localeCompare(b)));
}

export async function streamCheck(dir, pass, operation = null) {
  if (operation) streamLimits(operation.limit);
  return withStore(dir,pass,async store => {
    const p = store.profile, prior = p.continuity;
    require(prior && !store.pendingRegistration, 'returning_account_required');
    const journalFor = prefix => journal(dir,pass,p.host,prefix);
    const identity = hash([p.host,p.client_id,p.subject,prior]);
    const first = mediaHistory(journalFor(''),identity);
    let binding = closedHistory(journalFor('diagnostic-'),first,diagnosticLimits,
      missingHeaders,'missing_headers_receipt_required');
    const summary = {purpose:'stream_check',prior_records:prior.records+2,
      prior_provider_usage:prior.provider_usage,prior_retained_units:prior.retained_planning_units+2*reservation,
      authorized_requests:0,limit:0,previous:structuredClone(missingHeaders)};
    const records = [1,2].map(n => {
      const log = journalFor('stream-' + n + '-');
      return {log,review:log.read('review'),intent:log.read('intent'),receipt:log.read('receipt')};
    });
    const second = records[1];
    const hasSecond = !!(second.review || second.intent || second.receipt);
    const stop = state => {
      require(!operation,'stream_closed_check_status');
      return {...summary,state};
    };
    for (const [index,{log,review,intent,receipt}] of records.entries()) {
      if (review) {
        const expected = streamLimits(summary.limit || review.limits?.max_tests);
        require(review.state === 'waiting_approval' && review.binding === binding &&
          review.proposal_sha256 === proposal_sha256 && review.body_sha256 === body_sha256 &&
          hash(review.limits) === hash(expected) && Number.isSafeInteger(review.created_ms) &&
          review.created_ms > 0 && review.created_ms <= Date.now() &&
          review.expires_ms === review.created_ms+ttl, 'journal_conflict');
      }
      if (!intent) {
        require(!receipt && (index || !hasSecond), 'journal_conflict');
        const skip = 'qualification-stream-' + (index+1) + '-review.json';
        const saved = snapshot(dir,skip);
        if (!operation) return {...summary,state:review && Date.now()<review.expires_ms
          ? 'waiting_expiry' : summary.limit ? 'available' : 'disabled'};
        const limits = streamLimits(operation.limit);
        require(!summary.limit || summary.limit === operation.limit, 'stream_limit_locked');
        if (review) {
          require(Date.now() >= review.expires_ms,'review_in_progress');
          log.expireReview();
        }
        const recheck = () => snapshot(dir,skip) === saved;
        return runOnce({p,log,binding,summary:{...summary,limit:operation.limit},
          limits,operation,recheck});
      }
      require(review && hash(intent) === hash({review:hash(review),state:'consumed',
        reserved:reservation,usage:'unknown'}), 'journal_conflict');
      summary.limit = review.limits.max_tests;
      summary.prior_records++;
      if (receipt) require(receipt.intent === hash(intent) &&
        hash(receipt.result) === hash(result(receipt.result)), 'journal_conflict');
      const last = receipt ? receipt.result : result(null);
      summary.previous = last;
      summary.prior_retained_units += last.retained_units;
      if (!receipt || index+1 === summary.limit || last.verified || last.usage_status === 'overrun' ||
          ['authorization','rate_limited','unsupported'].includes(last.outcome)) {
        require(index || !hasSecond,'journal_conflict');
        return stop(receipt ? 'closed' : 'interrupted');
      }
      binding = hash([binding,receipt]);
    }
    throw Error('journal_conflict');
  },{existing:true});
}

// A separate owner decision, never an increase to the locked stream ceiling.
const planLimits = Object.freeze({...initialLimits,policy:'personal-plan-completion-once-v1',
  task:'plan_completion',aggregate_calls:8,aggregate_planning_units:5253072});
const invalidMedia = {...missingHeaders.media_diagnostic,inspection:'invalid_stream'};
const invalidReply = {outcome:'invalid_stream',media_diagnostic:invalidMedia};
const lastDiagnostic = {reason:'unsupported',body_hint:'sse_like',stage:'part',
  event_class:'other',item_class:'none',validated_events:5};

function planBinding(log, p) {
  const identity = hash([p.host,p.client_id,p.subject,p.continuity]);
  const first = mediaHistory(log(''),identity);
  const second = closedHistory(log('diagnostic-'),first,diagnosticLimits,
    missingHeaders,'missing_headers_receipt_required');
  const third = closedHistory(log('stream-1-'),second,streamLimits(2),
    result(invalidReply),'first_stream_receipt_required');
  return closedHistory(log('stream-2-'),third,
    streamLimits(2),result({...invalidReply,decoder_diagnostic:lastDiagnostic}),
    'second_stream_receipt_required');
}

function planResult(reply) {
  const response = reply?.response_id_sha256;
  const notes = reply?.supplemental_events;
  const hasResponse = ['matched','mismatch'].includes(reply?.outcome) &&
    typeof response === 'string' && /^[0-9a-f]{64}$/.test(response) &&
    Number.isSafeInteger(notes) && notes>=0 && notes<=4;
  const settled = result(reply);
  const observation=safeObservation(reply?.sdk_observation);
  if (observation) settled.sdk_observation=observation;
  const code = safeDiagnostic(reply?.sdk_diagnostic);
  if (code && settled.outcome==='invalid_stream' && !settled.provider_failure)
    settled.sdk_diagnostic=code;
  const confirmed = hasResponse && settled.outcome==='matched' && settled.usage_status==='reported';
  // Response identity is distinct from a transport request ID. Preserve both facts.
  return {...settled,verified:confirmed && settled.verified,
    response_id_sha256:hasResponse ? response : null,supplemental_events:hasResponse ? notes : null,
    completion_confirmed:confirmed};
}

// The observer cannot settle an invalid stream, even with a matching answer.
// Validate the projected record identically during dispatch and status reads.
function evidenceResult(reply) {
  const strict = planResult(reply);
  const observed = strict.outcome==='invalid_stream' && !strict.provider_failure ? reply?.observation : null;
  const detail = safeDecoderDiagnostic(observed?.decoder_diagnostic);
  const count = observed?.opaque_events;
  const digest = observed?.response_id_sha256;
  const usage = settlement({outcome:'matched',usage:observed?.usage});
  const match = usage.usage_status==='reported' && Number.isSafeInteger(count) &&
    count>=0 && count<=32 && typeof digest==='string' && /^[a-f0-9]{64}$/.test(digest) && !detail;
  const observation = match ? {usage:usage.usage,opaque_events:count,response_id_sha256:digest} :
    detail ? {decoder_diagnostic:detail} : null;
  return {...strict,observation,terminal_confirmed:strict.completion_confirmed || match};
}

const evidenceLimits = Object.freeze({...initialLimits,policy:'personal-plan-evidence-once-v1',
  task:'terminal_evidence',aggregate_calls:9,aggregate_planning_units:6303072});
const rejectedPlan = planResult({...invalidReply,decoder_diagnostic:{
  ...lastDiagnostic,stage:'in_progress',validated_events:2}});

// A new decision can follow only the exact sealed pre-SDK rejection.
// Nothing here raises the limit or changes the receipt of a previous policy.
const sdkLimits = Object.freeze({...initialLimits,policy:'personal-plan-sdk-once-v1',
  task:'sdk_qualification',aggregate_calls:10,aggregate_planning_units:7353072});
const rejectedEvidence = evidenceResult({...invalidReply,
  decoder_diagnostic:rejectedPlan.decoder_diagnostic,
  observation:{decoder_diagnostic:{reason:'protocol',body_hint:'sse_like',stage:'terminal',
    event_class:'unparsed',item_class:'none',validated_events:4}}});

// A limit can arrive inside a successful HTTP envelope. Keep the sealed
// transport outcome intact. Derive the pause on read, including older receipts.
const exhausted = 'subscription_sharing_usage_limit_exceeded';
function usageState(receipt) {
  const code=receipt?.provider_failure?.code;
  if (code===exhausted) return {usage_state:'paused',pause_reason:'usage_limit'};
  if (code==='subscription_sharing_usage_unavailable')
    return {usage_state:'paused',pause_reason:'usage_unknown'};
  return {};
}

const recoveryLimits = Object.freeze({...initialLimits,policy:'personal-plan-recovery-once-v1',
  task:'usage_recovery',aggregate_calls:11,aggregate_planning_units:8403072});
const limitedSdk = planResult({...invalidReply,decoder_diagnostic:rejectedPlan.decoder_diagnostic,
  provider_failure:{kind:'error',status:200,code:exhausted,param:null}});

// Only the prior reader's exact closed recovery rejection can precede this
// separate decision. A new SDK rejection does not mint another review.
const nativeLimits = Object.freeze({...initialLimits,policy:'personal-plan-native-once-v1',
  task:'native_answer',aggregate_calls:12,aggregate_planning_units:9453072});
const rejectedRecovery = planResult({...invalidReply,decoder_diagnostic:lastDiagnostic});

// One new decision after the earlier native reader's exact undiagnosed
// rejection. A diagnosed stream, provider failure or missing receipt cannot qualify.
const finalLimits = Object.freeze({...initialLimits,policy:'personal-plan-final-once-v1',
  task:'final_response',aggregate_calls:13,aggregate_planning_units:10503072});
const rejectedNative = planResult(invalidReply);

// This decision accepts only the original generic metadata rejection.
// A refined diagnosis, provider failure or missing receipt cannot qualify.
const metadataLimits = Object.freeze({...initialLimits,policy:'personal-plan-metadata-once-v1',
  task:'metadata_check',aggregate_calls:14,aggregate_planning_units:11553072});
const rejectedFinal = planResult({...invalidReply,sdk_diagnostic:'metadata'});

// Match the sealed field rejection exactly. New diagnostics cannot unlock a retry.
const snapshotLimits = Object.freeze({...initialLimits,policy:'personal-plan-snapshot-once-v1',
  task:'snapshot_check',aggregate_calls:15,aggregate_planning_units:12603072});
const rejectedMetadata = planResult({...invalidReply,sdk_diagnostic:'metadata_fields'});

// Only the historical payload rejection without an SDK observation qualifies.
const probeLimits = Object.freeze({...initialLimits,policy:'personal-plan-sdk-probe-once-v1',
  task:'sdk_probe',aggregate_calls:16,aggregate_planning_units:13653072,sdk_diagnostics:true});
const rejectedSnapshot = planResult({...invalidReply,sdk_diagnostic:'metadata_payload'});

// Bind the new decision to the SDK match AND the local rejection. Neither
// the observation alone nor an earlier payload rejection permits a send.
const endToEndLimits = Object.freeze({...initialLimits,policy:'personal-plan-end-to-end-once-v1',
  task:'end_to_end',aggregate_calls:17,aggregate_planning_units:14703072,sdk_diagnostics:true});
const rejectedProbe = planResult({...invalidReply,
  sdk_observation:'completed_expected',sdk_diagnostic:'metadata_payload'});

// Preserve the exact policy objects used in the sealed review hashes.
const completionPolicies = [
  {prefix:'plan-',limits:planLimits,settle:planResult,
    previous:result({...invalidReply,decoder_diagnostic:lastDiagnostic})},
  {prefix:'evidence-',limits:evidenceLimits,settle:evidenceResult,
    previous:rejectedPlan,missing:'closed_plan_rejection_required'},
  {prefix:'sdk-',limits:sdkLimits,settle:planResult,
    previous:rejectedEvidence,missing:'closed_evidence_rejection_required'},
  {prefix:'recovery-',limits:recoveryLimits,settle:planResult,
    previous:limitedSdk,missing:'closed_sdk_limit_required'},
  {prefix:'native-',limits:nativeLimits,settle:planResult,
    previous:rejectedRecovery,missing:'closed_recovery_rejection_required'},
  {prefix:'final-',limits:finalLimits,settle:planResult,
    previous:rejectedNative,missing:'closed_native_rejection_required'},
  {prefix:'metadata-',limits:metadataLimits,settle:planResult,
    previous:rejectedFinal,missing:'closed_final_metadata_required'},
  {prefix:'snapshot-',limits:snapshotLimits,settle:planResult,
    previous:rejectedMetadata,missing:'closed_metadata_fields_required'},
  {prefix:'probe-',limits:probeLimits,settle:planResult,
    previous:rejectedSnapshot,missing:'closed_snapshot_payload_required'},
  {prefix:'endtoend-',limits:endToEndLimits,settle:planResult,
    previous:rejectedProbe,missing:'closed_probe_match_required'}
];
const filesFor = policy => keys.map(key=>'qualification-'+policy.prefix+key+'.json');
const browserPrefix='browser-';
const completionFiles = [...completionPolicies.flatMap(filesFor),...filesFor({prefix:browserPrefix}),'qualification-session.json'];

export const planCheck = (dir,pass,operation=null) => checkCompletion(dir,pass,operation,0);
export const evidenceCheck = (dir,pass,operation=null) => checkCompletion(dir,pass,operation,1);
export const sdkCheck = (dir,pass,operation=null) => checkCompletion(dir,pass,operation,2);
export const recoveryCheck = (dir,pass,operation=null) => checkCompletion(dir,pass,operation,3);
export const nativeCheck = (dir,pass,operation=null) => checkCompletion(dir,pass,operation,4);
export const finalCheck = (dir,pass,operation=null) => checkCompletion(dir,pass,operation,5);
export const metadataCheck = (dir,pass,operation=null) => checkCompletion(dir,pass,operation,6);
export const snapshotCheck = (dir,pass,operation=null) => checkCompletion(dir,pass,operation,7);
export const probeCheck = (dir,pass,operation=null) => checkCompletion(dir,pass,operation,8);
export const endToEndCheck = (dir,pass,operation=null) => checkCompletion(dir,pass,operation,9);

async function checkCompletion(dir,pass,operation,index) {
  const policy=completionPolicies[index];
  const {limits,settle,prefix,previous}=policy;
  return withStore(dir,pass,async store=>{
    const p=store.profile, prior=p.continuity;
    require(prior && prior.records===3 && prior.retained_planning_units===3072 &&
      prior.provider_usage==='unknown' && !store.pendingRegistration,'returning_account_required');
    const open = prefix => journal(dir,pass,p.host,prefix);
    const log=open(prefix);
    // Older status commands remain readable. Never admit later journals for dispatch.
    const allowed=operation ? completionPolicies.slice(0,index+1).flatMap(filesFor) : completionFiles;
    const skip=filesFor(policy)[0];
    const snapshotNow=(omitProfile=false)=>snapshot(dir,skip,allowed,omitProfile);
    const original=snapshotNow(),history=snapshotNow(true);
    let binding=planBinding(open,p);
    for (let i=0;i<index;i++) {
      const priorPolicy=completionPolicies[i], next=completionPolicies[i+1];
      binding=closedHistory(open(priorPolicy.prefix),binding,priorPolicy.limits,next.previous,next.missing);
    }
    const extra=4+index;
    const summary={purpose:limits.task,prior_records:prior.records+extra,
      prior_provider_usage:prior.provider_usage,prior_retained_units:prior.retained_planning_units+extra*reservation,
      authorized_requests:0,previous:structuredClone(previous)};
    const review=log.read('review'),intent=log.read('intent'),receipt=log.read('receipt');
    if (review) require(review.state==='waiting_approval' && review.binding===binding &&
      review.proposal_sha256===proposal_sha256 && review.body_sha256===body_sha256 &&
      hash(review.limits)===hash(limits) && Number.isSafeInteger(review.created_ms) &&
      review.created_ms>0 && review.created_ms<=Date.now() &&
      review.expires_ms===review.created_ms+ttl,'journal_conflict');
    if (intent || receipt) {
      require(review && intent && hash(intent)===hash({review:hash(review),state:'consumed',
        reserved:reservation,usage:'unknown'}),'journal_conflict');
      if (receipt) require(receipt.intent===hash(intent) &&
        hash(receipt.result)===hash(settle(receipt.result)),'journal_conflict');
      require(!operation,prefix.slice(0,-1)+'_closed_check_status');
      return {...summary,state:receipt?'closed':'interrupted',...(receipt?.result??settle(null)),
        ...usageState(receipt?.result)};
    }
    const pending=review && Date.now()<review.expires_ms;
    const previewable=[nativeLimits,finalLimits,metadataLimits,snapshotLimits,probeLimits,endToEndLimits].includes(limits);
    if (!operation) {
      const status={...summary,state:pending?'waiting_expiry':'unused',...usageState(previous)};
      // No grant, challenge, reference or provider traffic for an offline preview.
      if (previewable && !pending)
        status.preview={proposal:structuredClone(proposal),limits,reserved_units:reservation};
      return status;
    }
    // No model discovery or token renewal until the owner has independently
    // checked all applicable allowances and disabled paid use.
    if (limits===recoveryLimits || previewable)
      require(operation.includedOnly===true,'included_usage_check_required');
    if (limits.sdk_diagnostics) require(operation.diagnostics===true,'sdk_diagnostics_required');
    require(!pending,'review_in_progress');
    if (review) log.expireReview();
    // Catalog lookup uses the same active account as the reviewed POST.
    // Rebind after a possible token rotation, without accepting changed history.
    require(snapshotNow()===original,'journal_conflict');
    const active=await operation.prepare(store,proposal.body.model);
    require(active===store.profile && active.host===p.host && active.subject===p.subject &&
      active.client_id===p.client_id && hash(active.continuity)===hash(prior) &&
      !store.pendingRegistration,'account_conflict');
    require(snapshotNow(true)===history,'journal_conflict');
    const saved=snapshotNow();
    require(active!==p || saved===original,'journal_conflict');
    const completed=await runOnce({p:active,log,binding,summary:{...summary,model_listed:true},
      limits,operation,recheck:()=>snapshotNow()===saved,settle});
    return {...completed,...usageState(completed.state==='closed' ? completed : previous)};
  },{existing:true});
}

// A successful prior SDK answer can lack the optional HTTP request ID.
// Require the sealed response identity, terminal confirmation and reported usage.
function browserHistory(open,p) {
  let binding=planBinding(open,p);
  for (let i=0;i<completionPolicies.length-1;i++) {
    const policy=completionPolicies[i],next=completionPolicies[i+1];
    binding=closedHistory(open(policy.prefix),binding,policy.limits,next.previous,next.missing);
  }
  const end=open('endtoend-');
  const last=planResult(end.read('receipt')?.result);
  require(last.completion_confirmed && last.sdk_observation==='completed_expected' &&
    last.usage_status==='reported' && !last.provider_failure,'confirmed_sdk_answer_required');
  binding=closedHistory(end,binding,endToEndLimits,last,'confirmed_sdk_answer_required');
  return {binding,priorUnits:probeLimits.aggregate_planning_units+last.retained_units};
}

export function browserResult(reply) {
  if (reply?.outcome==='answered') {
    const proof=planResult({...reply,outcome:'mismatch'});
    if (proof.response_id_sha256 && proof.usage_status==='reported' && proof.usage.output>0)
      return {...proof,outcome:'answered',verified:false,completion_confirmed:true};
  }
  return planResult(['matched','mismatch','answered'].includes(reply?.outcome)?null:reply);
}

export async function browserCheck(dir,pass,project,operation=null) {
  return withStore(dir,pass,store=>browserState(dir,pass,store,project,operation),{existing:true});
}

async function browserState(dir,pass,store,project,operation) {
    const p=store.profile,prior=p.continuity;
    require(prior?.records===3 && prior.retained_planning_units===3072 &&
      prior.provider_usage==='unknown' && !store.pendingRegistration,'returning_account_required');
    const open=prefix=>journal(dir,pass,p.host,prefix);
    const files=operation ? completionFiles.filter(n=>n!=='qualification-session.json') : completionFiles;
    const snap=(ignoreProfile=false)=>snapshot(dir,'qualification-browser-review.json',files,ignoreProfile);
    const original=snap(),history=snap(true);
    const {binding,priorUnits}=browserHistory(open,p);
    const limits=Object.freeze({...initialLimits,policy:'personal-plan-browser-once-v1',
      task:'browser_message',aggregate_calls:18,aggregate_planning_units:priorUnits+reservation});
    const summary={purpose:limits.task,prior_records:17,prior_provider_usage:'unknown',
      prior_retained_units:priorUnits,authorized_requests:0};
    const log=open(browserPrefix);
    const review=log.read('review'),intent=log.read('intent'),receipt=log.read('receipt');
    if (review) require(review.state==='waiting_approval' && hash(review.limits)===hash(limits) &&
      review.binding.startsWith(binding+'/') && Number.isSafeInteger(review.created_ms) &&
      review.created_ms>0 && review.created_ms<=Date.now() && review.expires_ms===review.created_ms+ttl,
      'journal_conflict');
    if (intent || receipt) {
      require(review && intent && hash(intent)===hash({review:hash(review),state:'consumed',
        reserved:reservation,usage:'unknown'}),'journal_conflict');
      if (receipt) require(receipt.intent===hash(intent) &&
        hash(receipt.result)===hash(browserResult(receipt.result)),'journal_conflict');
      require(!operation,'browser_closed_check_status');
      return {...summary,state:receipt?'closed':'interrupted',...(receipt?.result??browserResult(null)),
        ...usageState(receipt?.result)};
    }
    if (review && Date.now()<review.expires_ms) {
      require(!operation,'review_in_progress');
      return {...summary,state:'waiting_expiry'};
    }
    const draft=project({kind:'inspect'});
    if (!operation && draft.state==='empty') return {...summary,state:'empty',limits};
    require(draft.state==='prepared' && /^[a-f0-9]{64}$/.test(draft.binding),'prepared_message_required');
    const selected=browserProposal(draft.text);
    const same=()=>hash(project({kind:'inspect'}))===hash(draft);
    if (!operation) return {...summary,state:'prepared',preview:{proposal:selected.proposal,
      limits,reserved_units:reservation}};
    require(operation.includedOnly===true && snap()===original,'included_usage_check_required');
    if (review) log.expireReview();
    const active=await operation.prepare(store,selected.proposal.body.model);
    require(active===store.profile && active.host===p.host && active.client_id===p.client_id &&
      active.subject===p.subject && hash(active.continuity)===hash(prior) &&
      !store.pendingRegistration && snap(true)===history,'account_conflict');
    const saved=snap();
    require((active!==p || saved===original) && same(),'journal_conflict');
    const result=await runOnce({p:active,log,binding:binding+'/'+draft.binding,
      summary,limits,selected,settle:browserResult,recheck:()=>snap()===saved && same(),
      operation:{confirm:operation.confirm,
        claim:approval=>require(project({kind:'claim',binding:draft.binding,approval}).state==='claimed','claim_failed'),
        send:(token,id)=>operation.send(token,id,draft.text),
        finish:(approval,result,answer)=>{
          const done=project({kind:'finish',binding:draft.binding,approval,
            answer:result.completion_confirmed ? answer : null});
          require(done.state===(result.completion_confirmed?'answered':'interrupted'),'check_saved_status');
        }}});
    return {...result,...usageState(result)};
}

// Pin the same closed account chain and exact project approval before allowing
// a separate session. No previous one-use authorization is reused.
export function sessionSnapshot(dir) {
  return snapshot(dir,'qualification-session.json',completionFiles,true);
}

export async function sessionBaseline(dir,pass) {
  const chain=sessionSnapshot(dir);
  const previous=await browserCheck(dir,pass,()=>({state:'empty'}));
  return withStore(dir,pass,store=>baseline(dir,pass,chain,previous,store),{existing:true});
}

function baseline(dir,pass,chain,previous,store) {
  require(previous.state==='closed' && previous.outcome==='answered' &&
    previous.completion_confirmed && previous.usage_status==='reported','confirmed_browser_answer_required');
  const p=store.profile;
  const log=journal(dir,pass,p.host,browserPrefix);
  const intent=log.read('intent');
  require(chain===sessionSnapshot(dir) && intent?.review===hash(log.read('review')) &&
    !store.pendingRegistration,'journal_conflict');
  return {chain,approval:intent.review,identity:sessionIdentity(p),
    calls:previous.prior_records+1,units:previous.prior_retained_units+previous.retained_units,
    reservation,input:initialLimits.max_input,output:initialLimits.max_output_including_reasoning};
}

export function accountSnapshot(dir) {
  require(!fs.lstatSync(path.join(dir,'writer.lock'),{throwIfNoEntry:false}),'account_busy');
  return snapshot(dir,'',completionFiles);
}

export async function readBaseline(dir,pass,store) {
  const chain=sessionSnapshot(dir);
  const previous=await browserState(dir,pass,store,()=>({state:'empty'}),null);
  return baseline(dir,pass,chain,previous,store);
}

export function sessionIdentity(p) {
  return hash([p.host,p.client_id,p.subject,p.continuity]);
}
