#!/usr/bin/env node
import {unlock} from './prompt.mjs';
import {require, AuthError} from './protocol.mjs';
import {qualify, diagnoseMedia} from './qualification.mjs';
import {preflight, send} from './qualification-http.mjs';

async function confirm(review) {
  const diagnostic = review.purpose === 'diagnose_media';
  const challenge = (diagnostic ? 'DIAGNOSE ' : 'APPROVE ') + review.approval_sha256.slice(0,16);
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
  const diagnostic = cmd === 'diagnostic-status' || cmd === 'diagnostic-review';
  const review = cmd === 'review' || cmd === 'diagnostic-review';
  require((diagnostic || cmd === 'status' || cmd === 'review') && dir && !extra.length, 'expected_status_or_review');
  require(process.stdin.isTTY && process.stdout.isTTY && process.stderr.isTTY,'interactive_tty_required');
  preflight(review);
  const pass = unlock('AtomOS vault passphrase (at least 20 characters):');
  try {
    const run = diagnostic ? diagnoseMedia : qualify;
    const result = await run(dir, pass, review ? {confirm, send} : null);
    console.log(JSON.stringify(result,null,2));
    if (review && !result.verified) process.exitCode = 1;
  } finally { pass.fill(0); }
}
main().catch(e => {
  console.error(e instanceof AuthError ? e.message : 'Qualification unavailable. Check status privately. Do not retry.');
  process.exitCode = 1;
});
