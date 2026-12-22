// Only fixed diagnostic labels may enter a receipt. Never copy an SDK error,
// arbitrary provider strings, messages, parameter paths or event payloads.
const codes = new Set([
  'subscription_sharing_user_not_eligible','subscription_sharing_usage_limit_exceeded',
  'subscription_sharing_usage_unavailable','subscription_sharing_unsupported_capability',
  'subscription_sharing_route_not_supported','subscription_sharing_invalid_user',
  'subscription_sharing_user_unavailable','chatpass_v2_scope_not_authorized',
  'chatpass_v2_invalid_authorization_context','rate_limit_exceeded','insufficient_quota',
  'authentication_error','invalid_request_error','permission_denied','model_not_found',
  'unsupported_model','unsupported_parameter','invalid_value','server_error',
  'invalid_api_key','content_filter','max_output_tokens','context_length_exceeded'
]);
const params = new Set(['model','input','reasoning','reasoning.effort','stream','store',
  'service_tier','tools','max_output_tokens']);

// Never project an exception's message, name, stack or provider-supplied code.
export const SESSION_EVENT_LIMIT=1024;
export const FIXED_EVENT_LIMIT=128;
const diagnostics=new Set(['event_limit','framing','event_json','trailing_data','stream_limit','sequence',
  // Preserve 'metadata' verbatim on previously sealed receipts.
  'metadata','metadata_position','metadata_count','metadata_type','metadata_restricted','metadata_fields',
  // Read-only compatibility with receipts from the earlier attribute checks.
  'metadata_extension','metadata_payload','metadata_value',
  'identity','completion','policy','output','text_conflict','usage','sdk_stream','sdk_disagreement',
  'verifier_rejected','verifier_unavailable','verifier_output','adapter','body']);
const observations=new Set(['completed_expected','completed_other','no_text','multiple_completions',
  'no_completion','provider_failure','sdk_error']);
export const safeObservation = value => observations.has(value) ? value : null;
export const safeDiagnostic = code => diagnostics.has(code) ? code : null;
export class AnswerError extends Error {
  constructor(code) { super('invalid_sdk_answer'); this.code=safeDiagnostic(code) ?? 'adapter'; }
}
export function answerCheck(ok,code) {
  if (!ok) throw new AnswerError(code);
}

export function safeFailure(failure) {
  if (!['http','error','response.failed','response.incomplete'].includes(failure?.kind) ||
      !Number.isInteger(failure.status) || failure.status<100 || failure.status>599) return null;
  return {kind:failure.kind,status:failure.status,
    code:codes.has(failure.code) ? failure.code : 'unknown',
    param:params.has(failure.param) ? failure.param : null};
}
