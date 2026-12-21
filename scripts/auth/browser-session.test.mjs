// Control-plane state machine only. No files, account or provider.
import test from 'node:test';
import assert from 'node:assert/strict';
import {EventEmitter} from 'node:events';
import {controller} from './browser-session.mjs';

const project='a'.repeat(32), login='b'.repeat(64), tab='c'.repeat(32);
const digest='d'.repeat(64);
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
  for(const cmd of ['unlock33\n'+unlock,'unlock1\nsmall',unlock+'\0',unlock+'\n',unlock+'x'.repeat(1025)])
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
