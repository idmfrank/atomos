// Owner process only. The isolated client supplies evidence of one fixed turn,
// never a provider URL, credential, disclosure body or approval.
import { codexOnce, codexPrompt, taskOnce } from '../auth/chat-grant.mjs';
import { browserProposal, sessionProposal } from '../auth/proposal.mjs';
import { require } from '../auth/protocol.mjs';

export function projectTurn(request) {
  return validate(request, browserProposal(codexPrompt).proposal);
}

function validate(request, proposal) {
  const body = request?.body;
  require(request?.id === 'request_0' && body?.model === proposal.body.model &&
    body.stream === true && body.store === false && Array.isArray(body.input) &&
    body.input.length > 0 && body.input.length <= 32 &&
    Buffer.byteLength(JSON.stringify(body)) <= 262144, 'unexpected_turn');
  const last = body.input.at(-1);
  require(last?.type === 'message' && last.role === 'user' && Array.isArray(last.content) &&
    last.content.length === 1 && last.content[0]?.type === 'input_text' &&
    last.content[0].text === proposal.body.input[0].content, 'unexpected_prompt');
  // Never forward the incoming body. Codex includes working directory context,
  // developer instructions, tool definitions, cache keys and local identifiers.
  return proposal;
}

export async function qualifiedTurn(request, account, operation) {
  projectTurn(request);
  const receipt = await codexOnce({ ...account, operation });
  // Return only the fixed answer after durable settlement. No model-generated
  // command, alternate answer, account details or raw error crosses this pipe.
  const result = receipt.outcome === 'matched'
    ? { state: 'ready', text: '5', usage: receipt.usage }
    : { state: 'denied' };
  return { receipt, result };
}

// No CLI or automatic start. Only a separately reviewed owner service may
// provide the account binding, idle check and interactive decisions.
export async function ownerTurn(request, account, owner) {
  return run(request, account, owner, null);
}

// scope comes from the trusted catalog channel, never from the app server.
export async function ownerProjectTurn(request, account, owner, scope) {
  return run(request, account, owner, Object.freeze({ ...scope }));
}

async function run(request, account, owner, scope) {
  const proposal = scope ? validate(request, sessionProposal(scope.prompt, []).proposal) : projectTurn(request);
  require(owner?.allowAuth === true && owner.includedOnly === true &&
    owner.idle() && owner.readerUpdated === true, 'owner_preflight_required');
  const { preflight } = await import('../auth/qualification-http.mjs');
  preflight(true);
  const { checkPlanModel } = await import('../auth/atomos-auth.mjs');
  const { browserProvider, sessionProvider } = await import('../auth/openai-provider.mjs');
  const send = scope ? sessionProvider(scope.prompt, []) : browserProvider(codexPrompt);
  const operation = {
    allowAuth: true, includedOnly: true, idle: () => owner.idle(), prepare: checkPlanModel,
    confirm: review => {
      require(review.destination === proposal.destination && review.method === 'POST' &&
        JSON.stringify(review.body) === JSON.stringify(proposal.body), 'disclosure_changed');
      return owner.confirm(review);
    },
    send: (token, id) => send(token, id),
  };
  return scope ? taskOnce({ ...account, operation }, scope) : qualifiedTurn(request, account, operation);
}
