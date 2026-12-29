// Dedicated owner process. Only a protected, supervisor-owned Unix listener.
// One disposable worker holds the unlocked account. The listener never calls a provider.
import fs from 'node:fs';
import {createHash} from 'node:crypto';
import {spawnSync} from 'node:child_process';
import net from 'node:net';
import {Worker,isMainThread,parentPort,workerData} from 'node:worker_threads';
import {pathToFileURL} from 'node:url';
import {preflight} from './qualification-http.mjs';
import {require} from './protocol.mjs';

const hex = /^[a-f0-9]{32}$/;
const reject = 'unavailable';
const valid = (value,size)=>value.length===size && /^[a-f0-9]+$/.test(value);


function validPass(pass) {
  return pass.length>=20 && pass.length<=1024 &&
    !pass.includes(0) && !pass.includes(10) && !pass.includes(13);
}

// Linux encodes named ACL access in the group mode bits. Only accept the
// canonical read-only owner + one service user ACL, with no group access.
export function exactServiceACL(raw,uid) {
  if(!Buffer.isBuffer(raw) || raw.length!==44 || raw.readUInt32LE(0)!==2 ||
     !Number.isInteger(uid) || uid<=0 || uid>=0xffffffff) return false;
  const none=0xffffffff;
  return [[1,4,none],[2,4,uid],[4,0,none],[16,4,none],[32,0,none]]
    .every(([tag,perm,id],i)=>raw.readUInt16LE(4+i*8)===tag &&
      raw.readUInt16LE(6+i*8)===perm && raw.readUInt32LE(8+i*8)===id);
}

function privateCredential(fd,meta) {
  const mode=meta.mode&0o7777, uid=process.getuid();
  if(mode===0o400) return meta.uid===uid || meta.uid===0;
  if(meta.uid!==0 || mode!==0o440) return false;
  // Node has no fgetxattr. Pass the already-open descriptor, never a path
  // or a passphrase. The helper returns only the access control metadata.
  const result=spawnSync('/usr/bin/python3',['-I','-B','-S','-c',
    'import os; assert os.fstatvfs(3).f_flag & os.ST_RDONLY; os.write(1,os.getxattr(3,"system.posix_acl_access"))'],
    {stdio:['ignore','pipe','ignore',fd],env:{},cwd:'/',timeout:2000,maxBuffer:64});
  return !result.error && result.status===0 && exactServiceACL(result.stdout,uid);
}

// Only the disposable account worker reads the supervisor-provided plaintext.
// Never accept a credential name, file location or key from the web service.
export function serverPass() {
  const dir=process.env.CREDENTIALS_DIRECTORY;
  require(/^\/run\/credentials\/[a-zA-Z0-9_-]+\.service$/.test(dir??''),'no_credential');
  const fd=fs.openSync(dir+'/atomos-vault',fs.constants.O_RDONLY|fs.constants.O_NOFOLLOW|fs.constants.O_NONBLOCK);
  const bytes=Buffer.alloc(1025);
  try {
    const meta=fs.fstatSync(fd);
    require(meta.isFile() && meta.nlink===1 && meta.size>=20 && meta.size<=1024 &&
      privateCredential(fd,meta),'bad_credential');
    const count=fs.readSync(fd,bytes);
    const pass=bytes.subarray(0,count);
    require(count===meta.size && validPass(pass),'bad_credential');
    return Buffer.from(pass);
  } finally {
    bytes.fill(0);
    fs.closeSync(fd);
  }
}

function privateEntry(path) {
  // A shared worker UID must never be able to impersonate an owner login.
  if(path!=='/run/atomos-entry/workspace.sock') return false;
  const parent=fs.lstatSync('/run/atomos-entry'), socket=fs.lstatSync(path);
  return parent.isDirectory() && parent.uid===0 && !(parent.mode&0o022) &&
    socket.isSocket() && socket.uid!==0 && socket.uid!==process.getuid() &&
    (socket.mode&0o777)===0o600;
}

async function sessionWorker() {
  const {dir,catalog,project,limit,bytes,anchor}=workerData;
  const pass=workerData.saved ? serverPass() : Buffer.from(bytes);
  let cancel,decide,stopped=false;
  parentPort.on('message',action=>{
    if (action==='cancel') {
      stopped=true;
      cancel?.();
      decide?.(null);
    } else decide?.(action);
  });
  try {
    const {runSession}=await import('./chat-session.mjs');
    const confirm=r=>new Promise(resolve=>{
      const timer=setTimeout(()=>decide(null),120000);
      decide=value=>{clearTimeout(timer);decide=null;resolve(value);};
      if (stopped) return decide(null);
      parentPort.postMessage(['review',r.grant,r.new_calls,r.prior_calls,r.prior_retained_units,
        r.aggregate_planning_units,r.approve_before].join(' '));
    });
    if(workerData.task) {
      const {planOnce}=await import('./browser-planner.mjs');
      const state=await planOnce({dir,catalog,project,anchor,task:workerData.task,delegated:workerData.delegated,writing:workerData.writing,utility:workerData.utility,pass,confirm,
        stopped:()=>stopped});
      // Distinguish the catalog's pending tests from the account review in progress.
      parentPort.postMessage(workerData.utility && state==='checking' ? 'candidate' :
        workerData.writing && state==='interrupted' ? 'unknown' : state);
      return;
    }
    await runSession({dir,catalog,project,anchor,limit,pass,confirm,
      onStop:fn=>{cancel=fn;if(stopped) fn();},
      report:message=>{if(message.startsWith('Session active.')) parentPort.postMessage('active');}});
  } finally {
    pass.fill(0);
    parentPort.close();
  }
}

export function controller({dir,catalog,project,workspace=false,planning=false,serverVault=false},launch=options=>new Worker(new URL(import.meta.url),options)) {
  let current;
  const attempts=[];
  let finished;
  function handle(frame) {
    // Project and login binding are prepended by the trusted HTTPS service.
    if(frame.length<129 || frame.length>1224 || !valid(frame.subarray(0,32),32)) return reject;
    const selected=frame.toString('latin1',0,32);
    if(!workspace && selected!==project) return reject;
    const key=frame.toString('latin1',0,128);
    if(!valid(key,128)) return reject;
    let input=frame.subarray(128);
    if(input.equals(Buffer.from('vault'))) return workspace && serverVault ? 'saved' : reject;
    const saved=input.subarray(0,6).equals(Buffer.from('saved '));
    if(saved) {
      if(!serverVault || !workspace) return reject;
      input=input.subarray(6);
    }
    const writing=workspace && planning && input.subarray(0,5).equals(Buffer.from('text '));
    const utility=workspace && planning && input.subarray(0,5).equals(Buffer.from('code '));
    const plan=writing || utility || (workspace && planning && input.subarray(0,5).equals(Buffer.from('plan ')));
    if(saved || plan || input.subarray(0,6).equals(Buffer.from('unlock'))) {
      if(!plan && !input.subarray(0,6).equals(Buffer.from('unlock'))) return reject;
      const i=input.indexOf(10);
      if(current || (plan ? i!==69 : i<7 || i>8)) return reject;
      const task=plan ? input.toString('latin1',5,i) : undefined;
      if(plan && !valid(task,64)) return reject;
      const limit=plan ? '1' : input.toString('latin1',6,i);
      const pass=input.subarray(i+1);
      const continuous=workspace && !plan && limit==='*';
      if((!continuous && !/^(?:[1-9]|[12][0-9]|3[0-2])$/.test(limit)) || (saved ? pass.length!==0 : !validPass(pass))) return reject;
      const now=performance.now();
      while(attempts.length && attempts[0]<=now-60000) attempts.shift();
      if(attempts.length>=5) return reject;
      attempts.push(now);
      const bytes=new Uint8Array(pass).buffer;
      let worker;
      try {
        worker=launch({workerData:{dir,catalog,task,saved,writing,utility,project:selected,...(workspace?{anchor:project}:{}),limit:continuous?'session':Number(limit),bytes},transferList:[bytes]});
      } finally {if(bytes.byteLength) new Uint8Array(bytes).fill(0);}
      const job={key,worker,state:'checking'};
      current=job;
      finished=undefined;
      worker.on('message',value=>{
        if(job.state==='checking' && /^review [a-f0-9]{64}( [0-9]+){5}$/.test(value)) job.state=value;
        else if(job.state==='opening' && (plan ?
          (utility ? ['candidate','invalid','paused','unknown'] : writing ? ['candidate','paused','unknown'] : ['imported','paused','unknown','invalid']).includes(value) : value==='active')) job.state=value;
      });
      worker.once('error',()=>{job.state=reject;});
      worker.once('exit',()=>{
        if(current!==job) return;
        if(plan && ['candidate','imported','paused','unknown','invalid'].includes(job.state))
          finished={key,state:job.state,until:performance.now()+60000};
        current=undefined;
      });
      return job.state;
    }
    if(finished?.key===key && performance.now()<finished.until && input.equals(Buffer.from('status')))
      return finished.state;
    if(!current || current.key!==key || input.length>71) return reject;
    const command=input.toString('latin1');
    if(command==='status') return current.state;
    if(command==='cancel' && (current.state==='checking' || current.state.startsWith('review '))) {
      current.state='cancelled';
      current.worker.postMessage('cancel');
      return current.state;
    }
    if(command.startsWith('approve') && current.state.startsWith('review ')) {
      const [,digest,,,,,expiry]=current.state.split(' ');
      if(command.slice(7)!==digest || Date.now()>=Number(expiry)*1000) return reject;
      current.state='opening';
      current.worker.postMessage(digest);
      return current.state;
    }
    return reject;
  }
  return {
    request(frame){try{return handle(frame);}catch{return reject;}finally{frame.fill(0);}},
    busy:()=>!!current,
    stop:()=>current?.worker.postMessage('cancel')
  };
}

// Return only a fixed service status. Never log frame data or identifiers.
export function notificationError(key,project) {
  if(!key.length) return 45;
  if(key.length!==96) return 46;
  if(!valid(key,96)) return 47;
  if(key.slice(0,32)!==project) return 48;
  return 0;
}

// Separate socket activation. The only frame is a wake-up key. No prompt,
// credential, consent value or provider response can travel on this channel.
function delegatedListener(dir,catalog,anchor) {
  const policyPath='/run/credentials/atomos-delegate.service/delegation-policy';
  const raw=fs.readFileSync(policyPath);
  const {delegation,grant}=JSON.parse(raw);
  require(hex.test(delegation.project) && delegation.max_calls===1 && delegation.max_units===1050000 &&
    grant.anchor===anchor && grant.expires_at*1000>Date.now(),'missing_policy');
  const delegated=createHash('sha256').update(raw).digest('hex');
  const inode=String(fs.fstatSync(3).ino);
  require(fs.readFileSync('/proc/net/unix','utf8').split('\n').some(line=>{
    const fields=line.trim().split(/\s+/);
    return fields[4]==='0001' && fields[6]===inode && fields[7]==='/run/atomos-delegate.sock';
  }),'private_listener_required');
  preflight(true);
  const server=net.createServer({allowHalfOpen:true}, socket=>{
    server.close();
    let key='', finished=false;
    const rejectFrame=code=>{
      if(finished) return;
      finished=true;
      process.exitCode=code;
      socket.destroy();
    };
    socket.setTimeout(2000,()=>rejectFrame(41));
    socket.on('error',()=>rejectFrame(41));
    socket.on('data',chunk=>{
      key+=chunk.toString('latin1');
      if(key.length>96) rejectFrame(46);
    });
    socket.on('end',()=>{
      if(finished) return;
      const error=socket.destroyed ? 41 : notificationError(key,delegation.project);
      if(error) return rejectFrame(error);
      finished=true;
      socket.setTimeout(0);
      const worker=new Worker(new URL(import.meta.url),{workerData:{dir,catalog,anchor,project:delegation.project,
        task:key.slice(32),utility:true,saved:true,delegated}});
      // No credential, request key or exception text enters service logs.
      // A worker thread's exit code does not propagate to Node automatically.
      worker.on('error',()=>{process.exitCode=42;});
      worker.once('exit',code=>{
        if(code && !process.exitCode) process.exitCode=code===44 ? 44 : 43;
      });
      process.once('SIGTERM',()=>worker.postMessage('cancel'));
      // The durable receipt is returned independently. The notifying peer
      // may already have closed its socket before this process started.
      socket.end();
    });
  });
  server.maxConnections=1;
  server.listen({fd:3});
}

function listen() {
  const [dir,catalog,project,...rest]=process.argv.slice(2);
  const one=rest.length===1 && rest[0]==='--delegated';
  if(one) rest.pop();
  const serverVault=rest.at(-1)==='--server-vault';
  if(serverVault) rest.pop();
  const planning=rest.length===2 && rest[1]==='--planning';
  const workspace=(rest.length===1 || planning) && rest[0]==='--workspace';
  require((!serverVault || workspace) && (!rest.length || workspace) && dir?.startsWith('/') && catalog?.startsWith('/') && hex.test(project??'') &&
    process.getuid()!==0 && process.env.LISTEN_PID===String(process.pid) &&
    process.env.LISTEN_FDS==='1' && fs.fstatSync(3).isSocket(),'private_listener_required');
  if(one) return delegatedListener(dir,catalog,project);
  // Refuse an inherited TCP descriptor, even if misconfigured by a supervisor.
  const inode=String(fs.fstatSync(3).ino);
  require(fs.readFileSync('/proc/net/unix','utf8').split('\n').some(line=>{
    const fields=line.trim().split(/\s+/);
    return fields[4]==='0001' && fields[6]===inode && fields[7]?.endsWith(workspace?'/workspace.sock':'/session.sock') &&
      (!serverVault || privateEntry(fields[7]));
  }),'private_listener_required');
  preflight(true);
  const broker=controller({dir,catalog,project,workspace,planning,serverVault});
  let last=performance.now();
  const server=net.createServer({allowHalfOpen:true},socket=>{
    const frame=Buffer.alloc(1224);
    let size=0;
    socket.on('error',()=>socket.destroy());
    socket.on('close',()=>frame.fill(0));
    socket.setTimeout(2500,()=>socket.destroy());
    socket.on('data',chunk=>{
      if(size+chunk.length>frame.length) {chunk.fill(0);socket.destroy();return;}
      size+=chunk.copy(frame,size);
      chunk.fill(0);
    });
    socket.on('end',()=>{
      if(socket.destroyed) return;
      last=performance.now();
      socket.end(broker.request(frame.subarray(0,size)));
    });
  });
  server.maxConnections=8;
  function close(){server.close();broker.stop();}
  server.on('error',()=>{broker.stop();process.exitCode=1;});
  server.listen({fd:3});
  for(const signal of ['SIGTERM','SIGINT']) process.once(signal,close);
  setInterval(()=>{if(!broker.busy() && performance.now()-last>120000) server.close();},30000).unref();
}

if(!isMainThread) sessionWorker().catch(()=>{process.exitCode=workerData.delegated ? 44 : 1;});
else if(process.argv[1] && import.meta.url===pathToFileURL(process.argv[1]).href) {
  try {listen();} catch {process.exitCode=1;}
}
