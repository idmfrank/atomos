// Import only into the disposable worker copy in the HTTPS test.
import https from 'node:https';
import {syncBuiltinESMExports} from 'node:module';
import {EventEmitter} from 'node:events';
import fs from 'node:fs';
let reads=0,writes=0;
globalThis.fetch=async (url,o)=>{
 if(o.method!=='GET'||++reads!==1||o.headers.authorization!=='Bearer disposable-access')throw Error('mock catalog');
 return Response.json({models:[{slug:'gpt-6.3-astra',display_name:'Synthetic',visibility:'list'}]});
};
https.request=(url,opt,cb)=>{
 const req=new EventEmitter();
 req.end=body=>{
  if(++writes>3 || opt.method!=='POST'||opt.headers.authorization!=='Bearer disposable-access' ||
    JSON.stringify(JSON.parse(body).input)!==JSON.stringify(Array.from({length:writes*2-1},(_,i)=>i%2 ? {role:'assistant',content:'Azure'} : {role:'user',content:'Color '+(i/2+1)+'?'}))) throw Error('unexpected synthetic request');
  cb({headersDistinct:{},statusCode:200,rawTrailers:[],complete:true,destroy(){},async *[Symbol.asyncIterator](){
   yield Buffer.from(fs.readFileSync('qualification.sse','utf8').replaceAll('"5"','"Azure"'));
  }});
 };
 return req;
};
syncBuiltinESMExports();
