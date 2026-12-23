// Dedicated owner process. Only a protected, supervisor-owned Unix listener.
// One disposable worker holds the unlocked account. The listener never calls a provider.
import fs from 'node:fs';
import net from 'node:net';
import {Worker,isMainThread,parentPort,workerData} from 'node:worker_threads';
import {pathToFileURL} from 'node:url';
import {preflight} from './qualification-http.mjs';
import {require} from './protocol.mjs';

const hex = /^[a-f0-9]{32}$/;
const reject = 'unavailable';
const valid = (value,size)=>value.length===size && /^[a-f0-9]+$/.test(value);

async function sessionWorker() {
  const {dir,catalog,project,limit,bytes,anchor}=workerData;
  const pass=Buffer.from(bytes);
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
      const state=await planOnce({dir,catalog,project,anchor,task:workerData.task,pass,confirm,
        stopped:()=>stopped});
      parentPort.postMessage(state);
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

export function controller({dir,catalog,project,workspace=false,planning=false},launch=options=>new Worker(new URL(import.meta.url),options)) {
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
    const input=frame.subarray(128);
    const plan=workspace && planning && input.subarray(0,5).equals(Buffer.from('plan '));
    if(plan || input.subarray(0,6).equals(Buffer.from('unlock'))) {
      const i=input.indexOf(10);
      if(current || (plan ? i!==69 : i<7 || i>8)) return reject;
      const task=plan ? input.toString('latin1',5,i) : undefined;
      if(plan && !valid(task,64)) return reject;
      const limit=plan ? '1' : input.toString('latin1',6,i);
      const pass=input.subarray(i+1);
      if(!/^(?:[1-9]|[12][0-9]|3[0-2])$/.test(limit) || pass.length<20 || pass.length>1024 ||
        pass.includes(0) || pass.includes(10) || pass.includes(13)) return reject;
      const now=performance.now();
      while(attempts.length && attempts[0]<=now-60000) attempts.shift();
      if(attempts.length>=5) return reject;
      attempts.push(now);
      const bytes=new Uint8Array(pass).buffer;
      let worker;
      try {
        worker=launch({workerData:{dir,catalog,task,project:selected,...(workspace?{anchor:project}:{}),limit:Number(limit),bytes},transferList:[bytes]});
      } finally {if(bytes.byteLength) new Uint8Array(bytes).fill(0);}
      const job={key,worker,state:'checking'};
      current=job;
      finished=undefined;
      worker.on('message',value=>{
        if(job.state==='checking' && /^review [a-f0-9]{64}( [0-9]+){5}$/.test(value)) job.state=value;
        else if(job.state==='opening' && (plan ?
          ['imported','paused','unknown','invalid'].includes(value) : value==='active')) job.state=value;
      });
      worker.once('error',()=>{job.state=reject;});
      worker.once('exit',()=>{
        if(current!==job) return;
        if(plan && ['imported','paused','unknown','invalid'].includes(job.state))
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

function listen() {
  const [dir,catalog,project,...rest]=process.argv.slice(2);
  const planning=rest.length===2 && rest[1]==='--planning';
  const workspace=(rest.length===1 || planning) && rest[0]==='--workspace';
  require((!rest.length || workspace) && dir?.startsWith('/') && catalog?.startsWith('/') && hex.test(project??'') &&
    process.getuid()!==0 && process.env.LISTEN_PID===String(process.pid) &&
    process.env.LISTEN_FDS==='1' && fs.fstatSync(3).isSocket(),'private_listener_required');
  // Refuse an inherited TCP descriptor, even if misconfigured by a supervisor.
  const inode=String(fs.fstatSync(3).ino);
  require(fs.readFileSync('/proc/net/unix','utf8').split('\n').some(line=>{
    const fields=line.trim().split(/\s+/);
    return fields[4]==='0001' && fields[6]===inode && fields[7]?.endsWith(workspace?'/workspace.sock':'/session.sock');
  }),'private_listener_required');
  preflight(true);
  const broker=controller({dir,catalog,project,workspace,planning});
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

if(!isMainThread) sessionWorker().catch(()=>{process.exitCode=1;});
else if(process.argv[1] && import.meta.url===pathToFileURL(process.argv[1]).href) {
  try {listen();} catch {process.exitCode=1;}
}
