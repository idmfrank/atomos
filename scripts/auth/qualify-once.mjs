#!/usr/bin/env node
import {spawnSync} from 'node:child_process';
import {fileURLToPath} from 'node:url';
import {unlock} from './prompt.mjs';
import {require, AuthError} from './protocol.mjs';
import {checkPlanModel} from './atomos-auth.mjs';
import {qualify, diagnoseMedia, streamCheck, planCheck, evidenceCheck, sdkCheck, recoveryCheck, nativeCheck, finalCheck, metadataCheck, snapshotCheck, probeCheck, endToEndCheck, browserCheck} from './qualification.mjs';
import {preflight} from './qualification-http.mjs';

async function confirm(review) {
  const diagnostic = review.purpose === 'diagnose_media';
  const stream = review.purpose === 'stream_check';
  const plan = review.purpose === 'plan_completion';
  const evidence = review.purpose === 'terminal_evidence';
  const checks = {
    native_answer:['NATIVE','eleven','answer'],
    final_response:['FINAL','twelve','final response'],
    metadata_check:['METADATA','thirteen','metadata compatibility'],
    snapshot_check:['SNAPSHOT','fourteen','text snapshot'],
    sdk_probe:['PROBE','fifteen','diagnostic'],
    end_to_end:['VERIFY','sixteen','end-to-end']
  };
  const check=checks[review.purpose];
  if (check) process.stderr.write(
    'Model listed. No prompt sent. All '+check[1]+' prior attempts remain closed with unknown usage.\n' +
    'One SDK '+check[2]+' check. No project data, automatic retry or fallback.\n' +
    'Confirm included capacity in every applicable plan window and the app.\n');
  const recovery = review.purpose === 'usage_recovery';
  if (recovery) process.stderr.write(
    'All ten prior attempts stay closed. The previous usage limit has no known reset time.\n' +
    'Model listing cannot confirm capacity. Confirm fresh included capacity for every applicable\n' +
    'plan window and the app. This new decision sends once. No automatic resume or retry.\n');
  const sdk = review.purpose === 'sdk_qualification';
  if (sdk) process.stderr.write(
    'Model listed. No prompt sent. All nine prior attempts are closed. Prior usage is unresolved.\n' +
    'This separate SDK review covers one fixed request. No retry or project access.\n' +
    'The receipt may include a recognized provider error code and parameter.\n');
  if (evidence) process.stderr.write(
    'Catalog confirmed. No prompt sent. All eight prior attempts remain closed.\n' +
    'This separate test checks the same response locally for terminal evidence.\n' +
    'Partial evidence cannot enable chat or release unknown usage. No retry.\n');
  if (plan) process.stderr.write(
    'The account catalog lists the requested model. No prompt has been sent yet.\n' +
    'This is a NEW one-use decision. Both previous stream checks stay closed.\n' +
    'It cannot enable project chat. No follow-up request will run.\n');
  const browser=review.purpose==='browser_message';
  if (browser) process.stderr.write(
    'Model listed. Review the exact browser text below. Use sample data only.\n' +
    'This sends one message to OpenAI. No history, tools, retry or fallback.\n' +
    'One unverified reply can be saved in this project. Confirm included capacity in every window.\n');
  const verb = browser ? 'CHAT' : check ? check[0] : recovery ? 'RECOVER' : sdk ? 'SDK' :
    evidence ? 'EVIDENCE' : plan ? 'PLAN' : stream ? 'CHECK' : diagnostic ? 'DIAGNOSE' : 'APPROVE';
  const challenge = verb + ' ' + review.approval_sha256.slice(0,16);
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
  if (cmd==='browser-status' || cmd==='browser-review') {
    const review=cmd==='browser-review';
    const [catalog,id,...flags]=extra;
    require(dir && catalog?.startsWith('/') && id && !id.startsWith('-') &&
      (review ? flags.length===2 && flags[0]==='--check-model-and-renew-if-needed' &&
        flags[1]==='--confirm-included-only' : !flags.length),'expected_browser_arguments');
    require(process.stdin.isTTY && process.stdout.isTTY && process.stderr.isTTY,'interactive_tty_required');
    preflight(review);
    const project=action=>{
      const bin=fileURLToPath(new URL('./atomos-projects',import.meta.url));
      const run=spawnSync(bin,['--browser-turn',id],{cwd:catalog,env:{},timeout:5000,
        maxBuffer:65536,input:JSON.stringify(action)+'\n',encoding:'utf8',stdio:['pipe','pipe','ignore']});
      require(run.status===0,'check_project_status');
      return JSON.parse(run.stdout);
    };
    const adapter=review ? await import('./openai-provider.mjs') : null;
    const pass=unlock('AtomOS vault passphrase (at least 20 characters):');
    try {
      const result=await browserCheck(dir,pass,project,review ? {confirm,prepare:checkPlanModel,
        includedOnly:true,send:(token,id,text)=>adapter.browserProvider(text)(token,id)} : null);
      console.log(JSON.stringify(result,null,2));
      if (review && !result.completion_confirmed) process.exitCode=1;
    } finally { pass.fill(0); }
    return;
  }
  const routes = new Map([
    ['',qualify],['diagnostic-',diagnoseMedia],['stream-',streamCheck],
    ['plan-',planCheck],['evidence-',evidenceCheck],['sdk-',sdkCheck],['recovery-',recoveryCheck],
    ['native-',nativeCheck],['final-',finalCheck],['metadata-',metadataCheck],['snapshot-',snapshotCheck],['probe-',probeCheck],
    ['endtoend-',endToEndCheck]
  ]);
  const match = /^([a-z]+-)?(review|status)$/.exec(cmd);
  require(match && dir && routes.has(match[1] ?? ''),'expected_status_or_review');
  const [,prefix='',action]=match;
  const run=routes.get(prefix);
  const review=action==='review';
  const includedOnly=['recovery-','native-','final-','metadata-','snapshot-','probe-','endtoend-'].includes(prefix);
  const catalog=includedOnly || ['plan-','evidence-','sdk-'].includes(prefix);
  const diagnostics=review && includedOnly && extra.at(-1)==='--diagnose-sdk';
  if (review && ['probe-','endtoend-'].includes(prefix)) require(diagnostics,'sdk_diagnostics_required');
  if (diagnostics) extra.pop();
  if (review && includedOnly)
    require(extra.pop()==='--confirm-included-only','included_usage_check_required');
  require(review && catalog ? extra.length===1 && extra[0]==='--check-model-and-renew-if-needed' :
    review && prefix==='stream-' ? extra.length===1 && ['1','2'].includes(extra[0]) : !extra.length,
    'expected_status_or_review');
  require(process.stdin.isTTY && process.stdout.isTTY && process.stderr.isTTY,'interactive_tty_required');
  preflight(review);
  // Status and account recovery work without the optional SDK installation.
  const profile=prefix==='evidence-' ? 'evidence' : catalog ? 'plan' : 'basic';
  const send=review ? (await import('./openai-provider.mjs')).provider(profile,undefined,{diagnostics}) : null;
  if (diagnostics) process.stderr.write('SDK diagnostics enabled. One fixed observation may be saved with the receipt. No extra request.\n');
  const pass = unlock('AtomOS vault passphrase (at least 20 characters):');
  try {
    const operation = catalog ? {confirm,send,prepare:checkPlanModel,includedOnly,diagnostics} : {confirm,send,limit:Number(extra[0])};
    const result = await run(dir, pass, review ? operation : null);
    console.log(JSON.stringify(result,null,2));
    if (review && !(catalog ? result.completion_confirmed : result.verified)) process.exitCode = 1;
  } finally { pass.fill(0); }
}
main().catch(e => {
  console.error(e instanceof AuthError ? e.message : 'Qualification unavailable. Check status privately. Do not retry.');
  process.exitCode = 1;
});
