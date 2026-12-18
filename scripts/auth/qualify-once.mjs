#!/usr/bin/env node
import {unlock} from './prompt.mjs';
import {require, AuthError} from './protocol.mjs';
import {checkPlanModel} from './atomos-auth.mjs';
import {qualify, diagnoseMedia, streamCheck, planCheck, evidenceCheck} from './qualification.mjs';
import {preflight} from './qualification-http.mjs';

async function confirm(review) {
  const diagnostic = review.purpose === 'diagnose_media';
  const stream = review.purpose === 'stream_check';
  const plan = review.purpose === 'plan_completion';
  const evidence = review.purpose === 'terminal_evidence';
  if (evidence) process.stderr.write(
    'Catalog confirmed. No prompt sent. All eight prior attempts remain closed.\n' +
    'This separate test checks the same response locally for terminal evidence.\n' +
    'Partial evidence cannot enable chat or release unknown usage. No retry.\n');
  if (plan) process.stderr.write(
    'The account catalog lists the requested model. No prompt has been sent yet.\n' +
    'This is a NEW one-use decision. Both previous stream checks stay closed.\n' +
    'It cannot enable project chat. No follow-up request will run.\n');
  const challenge = (evidence ? 'EVIDENCE ' : plan ? 'PLAN ' : stream ? 'CHECK ' : diagnostic ? 'DIAGNOSE ' : 'APPROVE ') + review.approval_sha256.slice(0,16);
  if (stream) process.stderr.write(
    'Review the previous result and all retained usage below. Only one test can run now.\n' +
    'Approval accepts the unresolved holds and locks the displayed limit. No automatic follow-up.\n');
  if (diagnostic) process.stderr.write(
    'Additional diagnostic POST after a closed media rejection. All four prior holds remain.\n' +
    'This fifth attempt repeats the synthetic prompt and can consume new plan usage.\n');
  process.stderr.write(JSON.stringify(review, null, 2) + '\n' +
    'One external request using the current grant. No per-request output cap.\n' +
    'It may consume remaining included usage. No credit spending or paid fallback.\n' +
    'Confirm the SAME personal account, model listed, weekly app limit below 100%,\n' +
    'app credit use off and included app and plan allowance remaining.\n' +
    'Confirm only this installation may send, all prior holds are counted and unchanged,\n' +
    'and accept the displayed aggregate limits and full reservation despite unknown prior usage.\n' +
    'If anything is uncertain, decline. Approval expires at ' +
    new Date(review.expires_ms).toISOString() + '.\n' +
    'To attest and send once, type ' + challenge + ' and press Enter. Otherwise press Enter.\n');
  return new Promise(resolve => {
    const timer = setTimeout(() => done(false), Math.max(0, review.expires_ms - Date.now()));
    function done(ok) {
      clearTimeout(timer);
      process.stdin.off('data', input);
      process.stdin.off('end', stop);
      process.stdin.pause();
      resolve(ok ? review.approval_sha256 : null);
    }
    function stop() { done(false); }
    function input(bytes) { done(bytes.equals(Buffer.from(challenge + '\n'))); }
    process.stdin.once('end', stop);
    process.stdin.once('data', input);
  });
}

async function main() {
  const [cmd, dir, ...extra] = process.argv.slice(2);
  const evidence = cmd === 'evidence-review' || cmd === 'evidence-status';
  const plan = cmd === 'plan-status' || cmd === 'plan-review';
  const diagnostic = cmd === 'diagnostic-status' || cmd === 'diagnostic-review';
  const stream = cmd === 'stream-status' || cmd === 'stream-review';
  const review = cmd === 'evidence-review' || cmd === 'plan-review' || cmd === 'review' || cmd === 'diagnostic-review' || cmd === 'stream-review';
  require((evidence || plan || stream || diagnostic || cmd === 'status' || cmd === 'review') && dir &&
    (cmd === 'plan-review' || cmd === 'evidence-review' ? extra.length === 1 && extra[0] === '--check-model-and-renew-if-needed' :
      cmd === 'stream-review' ? extra.length === 1 && ['1','2'].includes(extra[0]) : !extra.length),
    'expected_status_or_review');
  require(process.stdin.isTTY && process.stdout.isTTY && process.stderr.isTTY,'interactive_tty_required');
  preflight(review);
  // Status and account recovery work without the optional SDK installation.
  const send = review ? (await import('./openai-provider.mjs')).provider(evidence ? 'evidence' : plan ? 'plan' : 'basic') : null;
  const pass = unlock('AtomOS vault passphrase (at least 20 characters):');
  try {
    const run = evidence ? evidenceCheck : plan ? planCheck : stream ? streamCheck : diagnostic ? diagnoseMedia : qualify;
    const operation = plan || evidence ? {confirm,send,prepare:checkPlanModel} : {confirm,send,limit:Number(extra[0])};
    const result = await run(dir, pass, review ? operation : null);
    console.log(JSON.stringify(result,null,2));
    if (review && !(plan || evidence ? result.completion_confirmed : result.verified)) process.exitCode = 1;
  } finally { pass.fill(0); }
}
main().catch(e => {
  console.error(e instanceof AuthError ? e.message : 'Qualification unavailable. Check status privately. Do not retry.');
  process.exitCode = 1;
});
