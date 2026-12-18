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

export function safeFailure(failure) {
  if (!['http','error','response.failed','response.incomplete'].includes(failure?.kind) ||
      !Number.isInteger(failure.status) || failure.status<100 || failure.status>599) return null;
  return {kind:failure.kind,status:failure.status,
    code:codes.has(failure.code) ? failure.code : 'unknown',
    param:params.has(failure.param) ? failure.param : null};
}
