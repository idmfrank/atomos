// Disposable account history shared by the two offline session tests.
import * as q from './qualification.mjs';
import {installReturning,withStore} from './store.mjs';
import {SCOPES} from './protocol.mjs';

export const pass=Buffer.from('disposable sdk policy passphrase');
export const token='disposable-access';
export const answer={outcome:'answered',answer:{text:'Sample'},response_id_sha256:'b'.repeat(64),
  supplemental_events:0,usage:{input:12,output:2,cached:0,reasoning:0}};

export async function fixture(dir) {
  installReturning(dir,pass,'oaiapp_fixture','fixture',{records:3,retained_planning_units:3072,
    provider_usage:'unknown',chain_sha256:'a'.repeat(64)});
  const created=Math.floor(Date.now()/1000);
  await withStore(dir,pass,s=>s.save({...s.profile,status:'active',access_token:token,
    refresh_token:'private_detail',id_token:'fixture-id',nonce:'fixture',scopes:SCOPES,
    saved_at:created,expires_at:created+3600}));
  const prepare=s=>s.profile;
  const approve=r=>r.approval_sha256;
  const prior=send=>({prepare,confirm:approve,send,limit:2});
  const media={http_status:200,content_type:'absent',content_encoding:'absent',request_id:'absent'};
  const invalid={outcome:'invalid_stream',media_diagnostic:{...media,inspection:'invalid_stream'}};
  const detail={reason:'unsupported',body_hint:'sse_like',stage:'part',event_class:'other',
    item_class:'none',validated_events:5};
  await q.qualify(dir,pass,prior(()=>({outcome:'media'})));
  await q.diagnoseMedia(dir,pass,prior(()=>({outcome:'media',media_diagnostic:media})));
  await q.streamCheck(dir,pass,prior(()=>invalid));
  await q.streamCheck(dir,pass,prior(()=>({...invalid,decoder_diagnostic:detail})));
  const plan={...invalid,decoder_diagnostic:{...detail,stage:'in_progress',validated_events:2}};
  const rejection={...plan,observation:{decoder_diagnostic:{reason:'protocol',body_hint:'sse_like',
    stage:'terminal',event_class:'unparsed',item_class:'none',validated_events:4}}};
  const limited={...plan,provider_failure:{kind:'error',status:200,
    code:'subscription_sharing_usage_limit_exceeded',param:null}};
  const metadata=code=>({...invalid,sdk_diagnostic:code});
  const probe={...metadata('metadata_payload'),sdk_observation:'completed_expected'};
  const steps=[[q.planCheck,plan],[q.evidenceCheck,rejection],[q.sdkCheck,limited],
    [q.recoveryCheck,{...invalid,decoder_diagnostic:detail}],[q.nativeCheck,invalid],
    [q.finalCheck,metadata('metadata')],[q.metadataCheck,metadata('metadata_fields')],
    [q.snapshotCheck,metadata('metadata_payload')],[q.probeCheck,probe],
    [q.endToEndCheck,{...answer,outcome:'matched',sdk_observation:'completed_expected'}]];
  for(const [fn,result] of steps)
    await fn(dir,pass,{prepare,confirm:approve,send:()=>result,includedOnly:true,diagnostics:true});
  let approval;
  const rpc=action=>{
    if (action.kind==='inspect') return {state:'prepared',binding:'f'.repeat(64),text:'Sample'};
    if (action.kind==='claim') {approval=action.approval;return {state:'claimed'};}
    return {state:'answered'};
  };
  await q.browserCheck(dir,pass,rpc,{prepare,confirm:approve,send:()=>answer,includedOnly:true});
  return approval;
}
