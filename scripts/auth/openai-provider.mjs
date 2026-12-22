// Owner-only adapter. The journal supplies one grant and one client request ID.
// No automatic auth, key lookup, retries, tools, alternate endpoint or logging.
import OpenAI from 'openai';
import {request} from 'node:https';
import {createHash} from 'node:crypto';
import {preview,browserProposal,sessionProposal} from './proposal.mjs';
import {require} from './protocol.mjs';
import {checkWire,sdkAnswer,observeSDK} from './sdk-answer.mjs';
import {boundedBody,readResponse,verifyAnswer,verifyBody} from './qualification-http.mjs';
import {AnswerError,safeFailure,SESSION_EVENT_LIMIT,FIXED_EVENT_LIMIT} from './provider-failure.mjs';

const idPattern = /^[a-f0-9]{8}-[a-f0-9]{4}-4[a-f0-9]{3}-[89ab][a-f0-9]{3}-[a-f0-9]{12}$/;

// Retain raw header multiplicity, EOF, trailer checks and a fresh TLS socket.
// Only these headers may leave the host, including when SDK defaults change.
function post(url, options, wire) {
  return new Promise((resolve,reject)=>{
    const req = request(url,{...options,agent:false,rejectUnauthorized:true,
      minVersion:'TLSv1.2',maxHeaderSize:16384},resolve);
    req.once('error',reject);
    req.once('upgrade',(_res,socket)=>{socket.destroy(); reject(Error('upgrade'));});
    req.end(wire);
  });
}

function failure(kind,status,error) {
  return safeFailure({kind,status,code:error?.code ?? error?.reason,param:error?.param});
}

function eventFailure(event,status) {
  return failure(event.type,status,event.error ?? event.response?.error ??
    event.response?.incomplete_details ?? event);
}

export function provider(profile, transport=post, {diagnostics=false}={}) {
  require(['basic','plan','evidence'].includes(profile),'unknown_profile');
  return adapter(profile,transport,diagnostics,preview().proposal,false);
}

export function browserProvider(text,transport=post) {
  return adapter('plan',transport,false,browserProposal(text).proposal,true);
}

export function sessionProvider(text,pairs,transport=post) {
  return adapter('plan',transport,false,sessionProposal(text,pairs).proposal,true);
}

function adapter(profile,transport,diagnostics,proposal,browser) {
  const wire=JSON.stringify(proposal.body);
  return async (token,id)=>{
    require(typeof token==='string' && token.length>0 && typeof id==='string' &&
      idPattern.test(id),'invalid_client_request_id');
    const deadline=performance.now()+proposal.deadline_ms;
    const signal=AbortSignal.timeout(proposal.deadline_ms);
    let sent=false, status, data, firstFailure, completed, result={outcome:'transport'};
    const plan=profile==='plan';
    const events=[];
    const limit=browser ? SESSION_EVENT_LIMIT : FIXED_EVENT_LIMIT;
    let seen=0;
    let sdkError=false;
    const client=new OpenAI({
      apiKey:token,baseURL:'https://api.openai.com/v1',maxRetries:0,
      timeout:proposal.deadline_ms,logLevel:'off',organization:null,project:null,
      fetch:async (url,init)=>{
        const headers=new Headers(init.headers);
        require(!sent && !signal.aborted && String(url)===proposal.destination &&
          init.method==='POST' && init.body===wire && headers.get('authorization')==='Bearer '+token &&
          headers.get('x-client-request-id')===id,'provider_request_conflict');
        sent=true;
        const res=await transport(proposal.destination,{method:'POST',signal,
          headers:{authorization:headers.get('authorization'),'x-client-request-id':id,
            accept:'text/event-stream','accept-encoding':'identity','content-type':'application/json',
            'content-length':Buffer.byteLength(wire),connection:'close'}},wire);
        status=res.statusCode;
        try {
          // Buffer once within the wire limit. Only a complete, admitted stream
          // reaches the SDK. A rejected body can never become a completion.
          result=await readResponse(res,bytes=>{data=bytes;return {outcome:'invalid_stream'};});
          if (status===200 && data)
            return new Response(data,{headers:{'content-type':'text/event-stream'}});
          if (status>=400 && status<=599) {
            const error=await boundedBody(res);
            return new Response(error.data ?? null,{status,headers:{'content-type':'application/json'}});
          }
          throw Error('response_rejected');
        } finally {res.destroy();}
      }
    });
    try {
      const body=structuredClone(proposal.body);
      const options={signal,headers:{'X-Client-Request-Id':id}};
      // One call for every profile. Let the SDK decode the unmodified SSE.
      for await (const event of await client.responses.create(body,options)) {
        if (++seen>limit || signal.aborted) throw Error('stream_limit');
        events.push(event);
        if (['error','response.failed','response.incomplete'].includes(event?.type)) {
          firstFailure=eventFailure(event,status);
          break;
        }
        if (event?.type==='response.completed') completed=event.response;
      }
    } catch (e) {
      sdkError=true;
      if (e instanceof OpenAI.APIError && status>=400)
        firstFailure=failure('http',status,e.error ?? e);
      else if (e instanceof OpenAI.APIError && status===200 && e.error)
        firstFailure??=failure('error',status,e.error);
      completed=undefined;
    }
    if (plan && result.outcome==='invalid_stream') {
      if (diagnostics && data) result.sdk_observation=firstFailure ? 'provider_failure' :
        sdkError ? 'sdk_error' : observeSDK(events,proposal.expected_text);
      try {
        if (!data) throw new AnswerError('body');
        const failed=checkWire(data,events,browser);
        if (failed) firstFailure=eventFailure(failed,status);
        if (!firstFailure) {
          if (sdkError) throw new AnswerError('sdk_stream');
          const answer=sdkAnswer(events,proposal.body.model);
          result={...result,...verifyAnswer(answer)};
          // The verifier's arithmetic comparison is irrelevant for free text.
          // Both comparison outcomes require the same full stream and usage checks.
          if (browser && ['matched','mismatch'].includes(result.outcome)) {
            result.outcome='answered';
            result.answer=answer;
          }
        }
      } catch (e) {
        if (!firstFailure) result.sdk_diagnostic=sdkError && e.code==='sdk_disagreement'
          ? 'sdk_stream' : e instanceof AnswerError ? e.code : 'adapter';
      }
    }
    if (data && !plan) {
      // Legacy basic and observation policies retain their exact replay rules.
      const proof=verifyBody(data,profile);
      const responseId=proof.response_id_sha256 ?? proof.observation?.response_id_sha256;
      const consistent=!firstFailure && completed?.status==='completed' &&
        completed.model===proposal.body.model && typeof completed.id==='string' &&
        (profile==='basic' || createHash('sha256').update(completed.id).digest('hex')===responseId);
      if (!consistent && proof.observation?.usage) delete proof.observation;
      if (!['matched','mismatch'].includes(proof.outcome) || consistent)
        result={...result,...proof};
    }
    if (data && result.media_diagnostic && result.outcome!=='invalid_stream')
      result.media_diagnostic.inspection='decoded';
    if (signal.aborted || performance.now()>=deadline)
      return {outcome:'timeout',reference_sha256:result.reference_sha256,...(browser?{events_seen:seen}:{})};
    // Count the first rejected event. This is a lower bound on a stopped stream.
    if (browser && result.outcome!=='answered') result.events_seen=seen;
    if (firstFailure) result.provider_failure=firstFailure;
    return result;
  };
}
