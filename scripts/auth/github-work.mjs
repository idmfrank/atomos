// Local one-shot adapter. Only the enrolled work service can connect.
import fs from 'node:fs';
import net from 'node:net';
import {createHash} from 'node:crypto';
import {pathToFileURL} from 'node:url';
import {require} from './protocol.mjs';
import {serverPass} from './browser-session.mjs';
import {planOnce} from './browser-planner.mjs';
import {githubSerial, validGitHubPrompt} from './chat-grant.mjs';

const hash = value => createHash('sha256').update(value).digest('hex');

export async function exchange(frame, raw, account, stopped, adapters={}) {
  const {github_work:work,grant}=JSON.parse(raw);
  const {job,deadline,stamp,prompt}=frame;
  require(hash(raw)===stamp && /^[a-f0-9]{32}$/.test(job) && work.calls===1 &&
    Number.isSafeInteger(work.repository_id) && work.repository_id>0 &&
    validGitHubPrompt(prompt) && Number.isSafeInteger(deadline) &&
    deadline<=Date.now()/1000+600 && deadline>Date.now()/1000 &&
    grant.anchor===account.anchor && grant.expires_at>Date.now()/1000,'invalid_work');
  // The encrypted ledger independently consumes this repository's one slot.
  const task=hash('github-work-v1:'+work.repository_id);
  const project=task.slice(0,32);
  const serial=await (adapters.serial??githubSerial)(account);
  const scope={project,task,prompt,serial};
  const expired=()=>stopped() || Date.now()/1000>=Math.min(deadline,grant.expires_at);
  let claimed=false, response;
  const control=(op,extra)=>{
    require(!expired(),'expired');
    if(op==='take_delegation') return {...scope,deadline};
    if(op==='authorize') {
      require(!claimed,'duplicate');
      claimed=true;
    } else if(op==='settle') {
      require(claimed && extra.outcome==='answered','missing_answer');
      response={text:extra.text,units:extra.input+extra.output};
    } else require(['disclosure','recheck'].includes(op),'invalid_operation');
    return scope;
  };
  await planOnce({...account,project,task,delegated:stamp,utility:true,stopped:expired},
                 {...adapters,githubControl:control});
  require(response && !expired(),'unsettled');
  return response;
}

function listen() {
  const dir='/run/atomos-work-model/account', path=process.argv[2];
  const inode=String(fs.fstatSync(3).ino);
  require(process.getuid()!==0 && fs.readFileSync('/proc/net/unix','utf8').split('\n').some(line=>{
    const f=line.trim().split(/\s+/);
    return f[4]==='0001' && f[6]===inode && f[7]==='/run/atomos-work-model.sock';
  }),'private_listener_required');
  const server=net.createServer({allowHalfOpen:true},socket=>{
    server.close();
    let size=0;
    const chunks=[];
    socket.on('error',()=>socket.destroy());
    socket.setTimeout(4000,()=>socket.destroy());
    socket.on('data',chunk=>{
      size+=chunk.length;
      if(size>16384) socket.destroy();
      else chunks.push(chunk);
    });
    socket.once('end',async()=>{
      socket.setTimeout(0);
      let pass;
      try {
        const frame=JSON.parse(Buffer.concat(chunks));
        const raw=fs.readFileSync(path);
        const {anchor}=JSON.parse(raw).grant;
        pass=serverPass();
        const response=await exchange(frame,raw,{dir,pass,anchor},
          ()=>socket.destroyed || !fs.readFileSync(path).equals(raw));
        socket.end(JSON.stringify(response));
      } catch { socket.destroy(); process.exitCode=1; }
      finally {pass?.fill(0);}
    });
  });
  server.maxConnections=1;
  server.listen({fd:3});
}

if(process.argv[1] && import.meta.url===pathToFileURL(process.argv[1]).href) {
  try {listen();} catch {process.exitCode=1;}
}
