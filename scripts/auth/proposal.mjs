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

// Only the current owner post and the most recent approved complete pairs for this project.
export function sessionProposal(text,pairs) {
  const valid=(s,max)=>typeof s==='string' && s.trim().length && s.isWellFormed() &&
    Buffer.byteLength(s)<=max && !/[\x00-\x08\x0b\x0c\x0e-\x1f\x7f-\x9f]/.test(s);
  if (!valid(text,2048) || !Array.isArray(pairs) || pairs.length>2 ||
      pairs.some(pair=>!Array.isArray(pair) || pair.length!==2 ||
        !valid(pair[0],2048) || !valid(pair[1],4096))) throw Error('invalid_session_input');
  const {proposal}=preview();
  proposal.policy='browser-session-v1';
  proposal.purpose='Answer a message from this project session';
  delete proposal.expected_text;
  proposal.body.input=pairs.flatMap(([user,assistant])=>[
    {role:'user',content:user},{role:'assistant',content:assistant}
  ]);
  proposal.body.input.push({role:'user',content:text});
  return {proposal,body_sha256:sha(proposal.body)};
}
