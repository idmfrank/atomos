// Control-plane state machine only. No files, account or provider.
import test from 'node:test';
import assert from 'node:assert/strict';
import {EventEmitter} from 'node:events';
import {controller,exactServiceACL,notificationError} from './browser-session.mjs';

const project='a'.repeat(32), login='b'.repeat(64), tab='c'.repeat(32);
const digest='d'.repeat(64);

test('planning is opt-in, bound to one browser review and mutually exclusive with chat',()=>{
  const frame=action=>Buffer.from(project+login+tab+action);
  const start='plan '+digest+'\n'+'x'.repeat(1024);
  assert.equal(controller({project,workspace:true}).request(frame(start)),'unavailable');
  const worker=new EventEmitter(), decisions=[];
  worker.postMessage=d=>decisions.push(d);
  const broker=controller({project,workspace:true,planning:true},({workerData:data})=>{
    assert.equal(data.task,digest);
    assert.equal(data.limit,1);
    return worker;
  });
  const send=a=>broker.request(frame(a));
  assert.equal(send('plan arbitrary prompt\n'+'x'.repeat(22)),'unavailable');
  assert.equal(send(start),'checking');
  assert.equal(send(unlock),'unavailable');
  worker.emit('message','review '+digest+' 1 2 3 4 4000000000');
  assert.equal(broker.request(Buffer.from(project+login+project+'approve'+digest)),'unavailable');
  assert.equal(send('approve'+digest),'opening');
  assert.equal(send('approve'+digest),'unavailable');
  assert.deepEqual(decisions,[digest]);
  worker.emit('message','imported');
  worker.emit('exit');
  assert.equal(send('status'),'imported');
  assert.equal(send('approve'+digest),'unavailable');
});
test('program review is scoped to one task and accepts no source or additional sends',()=>{
  const frame=action=>Buffer.from(project+login+tab+action);
  const start="saved code "+digest+"\n";
  assert.equal(controller({project,workspace:true,serverVault:true}).request(frame(start)),"unavailable");
  const worker=new EventEmitter(), decisions=[];
  worker.postMessage=d=>decisions.push(d);
  const broker=controller({project,workspace:true,planning:true,serverVault:true},({workerData})=>{
    assert.equal(workerData.utility,true);
    assert.equal(workerData.writing,false);
    assert.equal(workerData.saved,true);
    assert.equal(workerData.task,digest);
    assert.equal(workerData.limit,1);
    return worker;
  });
  const send=a=>broker.request(frame(a));
  assert.equal(send(start+"source"),"unavailable");
  assert.equal(send(start),"checking");
  assert.equal(send(start),"unavailable");
  worker.emit("message","review "+digest+" 1 2 3 4 4000000000");
  assert.equal(send("approve"+digest),"opening");
  assert.equal(send("approve"+digest),"unavailable");
  worker.emit("message","imported");
  assert.equal(send("status"),"opening");
  worker.emit("message","candidate");
  worker.emit("exit");
  assert.equal(send("status"),"candidate");
  assert.deepEqual(decisions,[digest]);
});

const unlock='unlock2\nsynthetic passphrase for control';
function fixture(){
  const events=[],workers=[];
  const broker=controller({project},({workerData})=>{
    const w=new EventEmitter();
    w.postMessage=value=>events.push(value);
    assert.equal(workerData.limit,2);
    workers.push(w);
    return w;
  });
  const send=(command,scope=project+login+tab)=>{
    const frame=Buffer.from(scope+command);
    const value=broker.request(frame);
    assert(frame.every(byte=>byte===0));
    return value;
  };
  const review=(expires=Math.floor(Date.now()/1000)+30)=>{
    const message=['review',digest,2,20,30,100,expires].join(' ');
    workers.at(-1).emit('message',message);
    return message;
  };
  return {events,workers,send,review};
}

test('only the same project, login and review can approve once',()=>{
  const {events,workers,send,review}=fixture();
  assert.equal(send(unlock),'checking');
  const decision='approve'+digest;
  assert.equal(send(decision),'unavailable');
  const message=review();
  for(const key of ['1'.repeat(32)+login+tab,project+'2'.repeat(64)+tab,project+login+'3'.repeat(32)]){
    assert.equal(send('status',key),'unavailable');
    assert.equal(send(decision,key),'unavailable');
  }
  assert.equal(send('status'),message);
  assert.equal(send(unlock),'unavailable');
  assert.equal(send('approve'+'f'.repeat(64)),'unavailable');
  assert.deepEqual(events,[]);
  assert.equal(send(decision),'opening');
  assert.equal(send(decision),'unavailable');
  workers[0].emit('message','active');
  assert.equal(send('status'),'active');
  assert.deepEqual(events,[digest]);
  workers[0].emit('exit');
  assert.equal(send(decision),'unavailable');
});

test('invalid, expired and cancelled decisions fail closed and attempts are limited',()=>{
  const {events,workers,send,review}=fixture();
  for(const cmd of ['unlock*\nsynthetic passphrase for control','unlock33\n'+unlock,'unlock1\nsmall',unlock+'\0',unlock+'\n',unlock+'x'.repeat(1025)])
    assert.equal(send(cmd),'unavailable');
  for(let i=0;i<5;i++){
    assert.equal(send(unlock),'checking');
    review(1);
    assert.equal(send('approve'+digest),'unavailable');
    assert.equal(send('cancel'),'cancelled');
    review();
    assert.equal(send('approve'+digest),'unavailable');
    workers.at(-1).emit('exit');
  }
  assert.equal(send(unlock),'unavailable');
  assert.deepEqual(events,Array(5).fill('cancel'));
});

test('saved unlock requires explicit configuration and still needs a new review',()=>{
  const frame=action=>Buffer.from(project+login+tab+action);
  for (const options of [{workspace:true,planning:true},{serverVault:true}]) {
    const disabled=controller({project,...options});
    for(const action of ['vault','saved unlock2\n','saved plan '+digest+'\n'])
      assert.equal(disabled.request(frame(action)),'unavailable');
  }
  const workers=[],actions=[];
  const broker=controller({project,workspace:true,planning:true,serverVault:true},({workerData})=>{
    assert.equal(workerData.limit,workers.length===0?'session':1);
    assert.equal(workerData.saved,true);
    assert.equal(workerData.bytes.byteLength,0);
    const w=new EventEmitter();
    w.postMessage=v=>actions.push(v);
    workers.push(w);
    return w;
  });
  const send=action=>broker.request(frame(action));
  assert.equal(send('vault'),'saved');
  for(const cmd of ['saved ','saved status','saved approve'+digest,'saved unlock33\n',
      'saved unlock2\nextra','saved plan '+digest,'saved plan '+digest+'\nextra','saved plan bad\n'])
    assert.equal(send(cmd),'unavailable');
  assert.equal(workers.length,0);
  assert.equal(send('saved unlock*\n'),'checking');
  assert.equal(send('saved plan '+digest+'\n'),'unavailable');
  assert.equal(send('cancel'),'cancelled');
  workers[0].emit('exit');
  assert.equal(send('saved plan '+digest+'\n'),'checking');
  workers[1].emit('message','review '+digest+' 1 3 4 5 4000000000');
  assert.equal(broker.request(Buffer.from(project+'3'.repeat(64)+tab+'approve'+digest)),'unavailable');
  assert.deepEqual(actions,['cancel']);
  assert.equal(send('approve'+digest),'opening');
  assert.equal(send('approve'+digest),'unavailable');
  assert.deepEqual(actions,['cancel',digest]);
});

test('only the exact service reader ACL grants access',()=>{
  // Linux POSIX ACL xattr, root read, uid 1234 read, group none, mask read, other none.
  const acl=Buffer.from('02000000'+'01000400ffffffff'+'02000400d2040000'+
    '04000000ffffffff'+'10000400ffffffff'+'20000000ffffffff','hex');
  assert.ok(exactServiceACL(acl,1234));
  for(const uid of [0,1235,undefined]) assert.equal(exactServiceACL(acl,uid),false);
  for(const v of [null,acl.subarray(0,36),Buffer.concat([acl,acl.subarray(12,20)])])
    assert.equal(exactServiceACL(v,1234),false);
  for(let i=0;i<acl.length;i++) {
    const mutated=Buffer.from(acl);
    mutated[i]^=4;
    assert.equal(exactServiceACL(mutated,1234),false);
  }
});

test('only a complete delegation frame for the enrolled project can start a worker',()=>{
  const frame=project+digest;
  assert.equal(notificationError('',project),45);
  assert.equal(notificationError(frame.slice(1),project),46);
  assert.equal(notificationError(frame+'0',project),46);
  assert.equal(notificationError(frame.slice(0,-1)+'X',project),47);
  assert.equal(notificationError(frame,tab),48);
  assert.equal(notificationError(frame,project),0);
});
