#!/usr/bin/env node
// Foreground, owner-only provider bridge. The web and queue units never run this.
import {spawnSync} from 'node:child_process';
import fs from 'node:fs';
import {fileURLToPath,pathToFileURL} from 'node:url';
import {unlock} from './prompt.mjs';
import {preflight} from './qualification-http.mjs';
import {AuthError,require} from './protocol.mjs';
import {checkPlanModel} from './atomos-auth.mjs';
import {chatGrant} from './chat-grant.mjs';

async function confirm(review) {
  const challenge='CHAT SESSION '+review.grant.slice(0,16);
  process.stderr.write(JSON.stringify(review,null,2)+'\n'+
    'Authorize this project for up to four hours. Only Send to ChatGPT shares messages.\n'+
    'Includes up to two earlier live exchanges from this session. No other history, files or tools.\n'+
    'The named model may consume remaining plan usage. There is no per-request output cap.\n'+
    'Confirm the same personal account, included capacity in every window and for the app,\n'+
    'app limit below 100%, app credit use off and no other sender. Accept all retained holds.\n'+
    'Stop in the browser or press Ctrl+C here. A request already sent may finish.\n'+
    'Only if all conditions hold, type '+challenge+' within two minutes. Otherwise press Enter.\n');
  return new Promise(resolve=>{
    const timer=setTimeout(()=>done(false),120000);
    function input(bytes){done(bytes.equals(Buffer.from(challenge+'\n')));}
    function cancel(){done(false);}
    function done(ok){
      clearTimeout(timer);
      process.stdin.off('data',input);
      process.stdin.off('end',cancel);
      process.stdin.pause();
      resolve(ok?review.grant:null);
    }
    process.stdin.once('end',cancel);
    process.stdin.once('data',input);
  });
}

async function main(){
  const [mode,dir,catalog,project,flag,max,...extra]=process.argv.slice(2);
  const start=mode==='start';
  require(dir && catalog?.startsWith('/') && /^[a-f0-9]{32}$/.test(project) && !extra.length &&
    (start ? flag==='--confirm-included-only' && (max===undefined || /^(?:[1-9]|[12][0-9]|3[0-2])$/.test(max))
      : mode==='status' && flag===undefined),'expected_status_or_start');
  require(process.stdin.isTTY && process.stdout.isTTY && process.stderr.isTTY,'interactive_tty_required');
  preflight(start);
  const pass=unlock('AtomOS vault passphrase (at least 20 characters):');
  await runSession({dir,catalog,project,limit:Number(max??32),pass,confirm:start?confirm:null,
    onStop:stop=>{for(const sig of ['SIGINT','SIGTERM','SIGHUP']) process.on(sig,stop);},
    report:console.log});
}

// Both entry points use the same project binding, confirmation and dispatch loop.
export async function runSession({dir,catalog,project,anchor,limit,pass,confirm,onStop,report}){
  const start=!!confirm;
  const bin=fileURLToPath(new URL('./atomos-projects',import.meta.url));
  const args=anchor ? ['--workspace-session',anchor,project] : ['--chat-session',project];
  let context_digest;
  const rpc=action=>{
    const r=spawnSync(bin,args,{input:JSON.stringify(anchor?{action,context_digest}:action)+'\n',
      cwd:catalog,env:{},encoding:'utf8',timeout:5000,maxBuffer:65536,stdio:['pipe','pipe','ignore']});
    require(r.status===0,'check_project_status');
    const result=JSON.parse(r.stdout);
    if(anchor && action.kind==='inspect'){
      require(result.project===project && /^[a-f0-9]{64}$/.test(result.context_digest),'check_context');
      context_digest=result.context_digest;
    }
    return result;
  };
  let stopping=false,wake,watcher,session;
  const stop=()=>{ stopping=true; wake?.(); };
  try {
    onStop(stop);
    const provider=start ? await import('./openai-provider.mjs') : null;
    const operation=start ? {confirm,prepare:checkPlanModel,includedOnly:true,stopped:()=>stopping,
      send:(token,id,text,pairs)=>provider.sessionProvider(text,pairs)(token,id)} : null;
    const grant=await chatGrant({dir,pass,project,anchor,rpc,operation,limit});
    if (!start) {report(JSON.stringify(grant,null,2));return;}
    session=grant;
    // Watch commits instead of polling the vault. The timer covers a missed event.
    let changed=true;
    watcher=fs.watch(catalog,(_,name)=>{
      if (!name || name.startsWith('projects.db')) {changed=true;wake?.();}
    });
    watcher.on('error',stop);
    report('Session active. Keep this terminal open. Select Latest in the browser. Ctrl+C ends access.');
    while (!stopping) {
      changed=false;
      const phase=await session.step();
      if (phase!=='ready') {
        report(phase==='paused'?'Usage paused. Verify capacity before a new session.':
          phase==='interrupted'?'Delivery uncertain. Check status. Do not retry.':'Session closed.');
        break;
      }
      if (!changed && !stopping) await new Promise(resolve=>{
        const timer=setTimeout(()=>wake(),Math.max(1,Math.min(30000,session.expires*1000-Date.now())));
        wake=()=>{clearTimeout(timer);wake=undefined;resolve();};
      });
    }
  } finally {
    watcher?.close();
    session?.stop();
    pass.fill(0);
  }
}
if (process.argv[1] && import.meta.url===pathToFileURL(process.argv[1]).href) main().catch(e=>{
  console.error(e instanceof AuthError ? e.message : 'Session unavailable. Check private status before continuing.');
  process.exitCode=1;
});
