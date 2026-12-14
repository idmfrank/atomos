#!/usr/bin/env node
// Separate offline review. Never load the registration, vault or network client.
import {createHash} from 'node:crypto';
import {retained} from './retained.mjs';

const sha = value => createHash('sha256').update(JSON.stringify(value)).digest('hex');

function preview() {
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

const [command, dir, ...extra] = process.argv.slice(2);
const blocked = {live_inference_enabled: false, authorized_requests: 0};
try {
  let result;
  if (command === 'preview' && dir === undefined) result = preview();
  else if (command === 'retained' && dir && !extra.length) result = retained(dir);
  else throw Error('usage');
  console.log(JSON.stringify({...blocked, ...result}, null, 2));
} catch {
  console.error(JSON.stringify({...blocked, error: 'review_unavailable'}));
  process.exitCode = 1;
}
