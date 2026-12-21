import {createHash} from 'node:crypto';

const sha = value => createHash('sha256').update(JSON.stringify(value)).digest('hex');

export function preview() {
  const body = {
    model: 'gpt-6.3-astra',
    input: [{role: 'user', content: 'Reply with only the digit for 2 + 3.'}],
    reasoning: {effort: 'low'},
    store: false,
    stream: true
  };
  const proposal = {
    policy: 'synthetic-review-v1',
    purpose: 'Check one streamed arithmetic answer and reported usage',
    method: 'POST', destination: 'https://api.openai.com/v1/responses',
    body, expected_text: '5', deadline_ms: 30000, response_byte_limit: 262144,
    provider_output_token_cap: null, route: 'chatgpt_plan',
    max_requests: 1, retries: 0, redirects: 0, tools: 0, incremental_spend: 0
  };
  return {
    proposal, body_sha256: sha(body), proposal_sha256: sha(proposal),
    blockers: ['provider_output_limit_unsupported'],
    required_reviews: ['account_continuity', 'outstanding_usage', 'plan_and_model_access',
      'request_limits_and_pricing', 'durable_one_use_approval', 'transport_and_decoder']
  };
}

export function browserProposal(text) {
  // Keep the owner review a single printable line. No history, system prompt or tools.
  if (typeof text!=='string' || !/^[ -~]{1,512}$/.test(text) || text.trim()!==text)
    throw Error('invalid_message');
  const {proposal}=preview();
  proposal.policy='browser-text-once-v1';
  proposal.purpose='Send only the selected browser message and save one plain text reply';
  delete proposal.expected_text;
  proposal.body.input[0].content=text;
  return {proposal,proposal_sha256:sha(proposal),body_sha256:sha(proposal.body)};
}
