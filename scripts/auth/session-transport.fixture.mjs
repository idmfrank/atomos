// Import only into the disposable worker copy in the HTTPS test.
import https from 'node:https';
import {syncBuiltinESMExports} from 'node:module';
import {EventEmitter} from 'node:events';
import fs from 'node:fs';
let reads=0,writes=0;
// Restarting the disposable SDK worker must still include the selected
// project's preceding exchange when the next turn is Color 2.
import {workerData} from 'node:worker_threads';
globalThis.fetch=async (url,o)=>{
 if(o.method!=='GET'||++reads!==1||o.headers.authorization!=='Bearer disposable-access')throw Error('mock catalog');
 return Response.json({models:[{slug:'gpt-6.3-astra',display_name:'Synthetic',visibility:'list'}]});
};
https.request=(url,opt,cb)=>{
 const req=new EventEmitter();
 req.end=body=>{
  const messages=JSON.parse(body).input;
  let expected;
  if (workerData?.anchor) {
    const separate=workerData.project!==workerData.anchor;
    expected=separate ? [{role:'user',content:'Separate?'}] : [
      {role:'user',content:'Color 1?'},{role:'assistant',content:'Azure'},{role:'user',content:'Color 2?'}
    ].slice(0,messages.at(-1).content==='Color 2?'?3:1);
  } else {
    expected=Array.from({length:writes*2+1},(_,i)=>i%2 ? {role:'assistant',content:'Azure'} : {role:'user',content:'Color '+(i/2+1)+'?'});
  }
  if(++writes>3 || opt.method!=='POST'||opt.headers.authorization!=='Bearer disposable-access' ||
    JSON.stringify(messages)!==JSON.stringify(expected)) throw Error('unexpected synthetic request');
  cb({headersDistinct:{},statusCode:200,rawTrailers:[],complete:true,destroy(){},async *[Symbol.asyncIterator](){
   yield Buffer.from(fs.readFileSync('qualification.sse','utf8').replaceAll('"5"','"Azure"'));
  }});
 };
 return req;
};
syncBuiltinESMExports();
