// Private owner worker only. The web frame names a digest, never a prompt,
// command, provider result, destination or execution capability.
import {createHash} from 'node:crypto';
import {spawnSync} from 'node:child_process';
import fs from 'node:fs';
import net from 'node:net';
import {fileURLToPath} from 'node:url';
import {require} from './protocol.mjs';
import {ownerProjectTurn} from '../executor/qualification.mjs';

function client() {
  // The supervisor owns both the parent and the per-connection listener.
  const path='/run/atomos-planner/client.sock';
  const parent=fs.lstatSync('/run/atomos-planner'), socket=fs.lstatSync(path);
  require(parent.isDirectory() && parent.uid===0 && !(parent.mode&0o022) &&
    socket.isSocket() && socket.uid===0 && !(socket.mode&0o007),'planner_unavailable');
  return net.createConnection(path);
}

async function* lines(socket) {
  let pending=Buffer.alloc(0), total=0;
  for await (const chunk of socket) {
    total+=chunk.length;
    require(total<=262400,'oversize');
    pending=Buffer.concat([pending,chunk]);
    for(let n;(n=pending.indexOf(10))!==-1;) {
      yield pending.subarray(0,n).toString('utf8');
      pending=pending.subarray(n+1);
    }
  }
  require(!pending.length,'truncated');
}

// Test doubles are supplied in process only, never from the listener.
export async function planOnce({dir,catalog,anchor,project,task,pass,confirm,stopped,writing=false,utility=false,delegated=null},
  {connect=client,turn=ownerProjectTurn,githubControl,bin=fileURLToPath(new URL('./atomos-projects',import.meta.url))}={}) {
  require(!utility || !writing,'invalid_scope');
  const control=githubControl ?? ((kind,more={})=>{
    // The service manager supplies this fixed, read-only helper separately
    // from the replaceable catalog binary. Never take a path from the caller.
    const bridge=delegated ? '/run/credentials/atomos-delegate.service/catalog-bridge' : null;
    const flags=[utility?'--utility-control':writing?'--writing-control':'--planner-control',anchor];
    const result=spawnSync(bridge?'/usr/bin/python3':bin,bridge?['-I','-B',bridge,...flags]:flags,{cwd:catalog,env:{},
      input:JSON.stringify({kind,project,task,...more}),timeout:5000,maxBuffer:16384,encoding:'utf8',
      stdio:['pipe','pipe','ignore']});
    require(result.status===0,'selection_changed');
    return JSON.parse(result.stdout);
  });
  const permit=delegated ? control('take_delegation',{policy:delegated}) : null;
  if(delegated) {
    require(utility && permit?.project===project && permit.task===task && Number.isSafeInteger(permit.deadline),'not_reserved');
    const original=stopped;
    stopped=()=>original() || Date.now()>=permit.deadline*1000;
    confirm=async r=>{
      const expected={model:'gpt-6.3-astra',input:[{role:'user',content:permit.prompt}],
        reasoning:{effort:'low'},store:false,stream:true};
      require(r.method==='POST' && r.destination==='https://api.openai.com/v1/responses' &&
        JSON.stringify(r.body)===JSON.stringify(expected) && r.route==='chatgpt_plan' &&
        r.new_calls===1 && r.max_requests===1 && r.tools===0 && r.retries===0 && r.redirects===0 &&
        r.app_credits===false && r.app_limit_below_100_percent===true && r.incremental_spend===0 &&
        r.provider_output_token_cap===null && r.reserved_units===1050000 &&
        Number.isSafeInteger(r.prior_retained_units) && r.aggregate_planning_units===r.prior_retained_units+1050000 &&
        r.aggregate_calls===r.prior_calls+1 && r.serial===permit.serial && !stopped(),'terms_changed');
      return r.grant;
    };
  }
  const scope=control('disclosure');
  if(permit) require(scope.prompt===permit.prompt && scope.serial===permit.serial,'stale');
  require(scope.project===project && scope.task===task && !stopped(),'stale');
  const {prompt,serial}=scope;
  if(utility && !githubControl) require(prompt.startsWith('Build one small offline command-line application.'),'selection_changed');
  if(writing) require(prompt.startsWith('Write the requested documents.'),'selection_changed');
  const bound={serial,simulated:false};
  const same=r=>r.project===project && r.task===task && r.serial===serial && r.prompt===prompt;
  let claimed=false;
  const socket=connect();
  const timeout=setTimeout(()=>socket.destroy(),270000);
  const reader=lines(socket);
  const line=async()=>{const result=await reader.next();require(!result.done,'closed');return result.value;};
  const current=()=>!stopped() && !socket.destroyed && (claimed ?
    same(control('recheck',bound)) : same(control('disclosure')));
  try {
    const hello=/^isolated ([1-9]\d*) \d+$/.exec(await line());
    require(hello && Number(hello[1])!==process.getuid() && current(),'client_unavailable');
    socket.write(JSON.stringify(prompt)+'\n');
    const request=JSON.parse(await line());
    const owner={allowAuth:true,includedOnly:true,readerUpdated:true,idle:current,
      confirm:async review=>{
        require(review.task===task && review.project===project && review.serial===serial &&
          review.max_requests===1 && review.body.input.length===1 &&
          review.body.input[0].content===prompt && current(),'changed');
        const decision=await confirm({...review,grant:review.decision,new_calls:1,approve_before:review.expires});
        require(decision===review.decision && Date.now()<review.expires*1000 && current(),'cancelled');
        const selection=control('authorize',bound);
        claimed=true;
        require(same(selection),'changed');
        return decision;
      }};
    const {receipt,text}=await turn(request,{dir,pass,anchor},owner,scope);
    require(claimed && receipt.state==='closed' && receipt.authorized_requests===0,'unsettled');
    const {outcome,usage}=receipt;
    const result={outcome,simulated:false};
    if(outcome==='answered') {
      require(typeof text==='string' && text.length && Buffer.byteLength(text)<=4096 &&
        Number.isSafeInteger(usage.input) && Number.isSafeInteger(usage.output) &&
        usage.input+usage.output===receipt.retained_units,'invalid');
      socket.write(JSON.stringify({state:'ready',ledger:'settled',text,usage})+'\n');
      require(await line()===createHash('sha256').update(text).digest('hex') &&
        (await reader.next()).done,'unacknowledged');
      Object.assign(result,{text,input:usage.input,output:usage.output});
    } else {
      require(['paused','unknown'].includes(outcome) && usage===null && text===null,'unsettled');
    }
    require(same(control('recheck',bound)),'changed');
    claimed=false;
    return control('settle',result).state;
  } finally {
    clearTimeout(timeout);
    socket.destroy();
    if(claimed) control('settle',{simulated:false,outcome:'unknown'});
  }
}
