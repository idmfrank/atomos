// Exercise the real renewal, catalog and SDK code with both network boundaries
// replaced. The parent also denies socket creation in the kernel.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import https from 'node:https';
import { EventEmitter } from 'node:events';
import { syncBuiltinESMExports } from 'node:module';
import { DISCOVERY, ENDPOINTS, MODEL_CATALOG } from '../auth/protocol.mjs';
import { withStore } from '../auth/store.mjs';
import { ownerTurn } from './qualification.mjs';

export async function renewOffline({ account, target, request, stream, expected }) {
  fs.cpSync(account.dir, target, { recursive: true });
  const test = { ...account, dir: target };
  await mocked(test, expected, stream, async steps => {
    const owner = { readerUpdated: true, includedOnly: true, allowAuth: true, idle: () => true,
      confirm: review => {
        steps.push('review');
        assert.deepEqual(review.body, expected);
        return review.decision;
      } };
    const { receipt } = await ownerTurn(request, test, owner);
    assert.equal(receipt.outcome, 'matched');
    assert.deepEqual(steps, [DISCOVERY, ENDPOINTS.token_endpoint, MODEL_CATALOG,
      'review', 'https://api.openai.com/v1/responses']);
    await assert.rejects(ownerTurn(request, test, owner), /closed/);
    assert.equal(steps.length, 5);
  });
}

// Used only in the socket-denied service with a disposable copy of the fixture.
export async function simulate(account, attempt) {
  const expected = { model: 'gpt-6.3-astra',
    input: [{ role: 'user', content: 'Reply with only the digit for 8 minus 3.' }],
    reasoning: { effort: 'low' }, store: false, stream: true };
  const stream = fs.readFileSync(new URL('../../crates/atomos-provider/fixtures/qualification.sse',
    import.meta.url), 'utf8').trimEnd() + '\n\n';
  return mocked(account, expected, stream, async steps => {
    const result = await attempt();
    assert.equal(result.outcome, 'matched');
    await assert.rejects(attempt(), /closed/);
    assert.deepEqual(steps, [DISCOVERY, ENDPOINTS.token_endpoint, MODEL_CATALOG,
      'https://api.openai.com/v1/responses']);
    return result;
  });
}

export async function simulateTask(account, scope, execute) {
  const expected = { model: 'gpt-6.3-astra', input: [{ role: 'user', content: scope.prompt }],
    reasoning: { effort: 'low' }, store: false, stream: true };
  if (scope.prompt.startsWith('Plan only.')) {
    const { taskOnce } = await import('../auth/chat-grant.mjs');
    const header = scope.prompt.slice(0, scope.prompt.lastIndexOf('\n') + 1);
    for (const prompt of [scope.prompt + ' extra', header + '{"request":"a","extra":true}',
      header + '{"request":"a","request":"b"}', header + '{"request":""}',
      header + JSON.stringify({ request: 'a'.repeat(2048) }), scope.prompt.replace('Plan only.', 'Run.')]) {
      await assert.rejects(taskOnce({}, { ...scope, prompt }), /invalid_task_scope/);
    }
  }
  const design = scope.prompt.startsWith('Design one offline records app.');
  if (design) {
    const { taskOnce } = await import('../auth/chat-grant.mjs');
    for (const prompt of [scope.prompt + ' extra',scope.prompt.replace('"decisions":','"files":'),
      scope.prompt.replace('Design one','Deploy one')]) {
      await assert.rejects(taskOnce({}, { ...scope, prompt }), /invalid_task_scope/);
    }
  }
  const writing = scope.prompt.startsWith('Write the requested documents.');
  if (writing) {
    const { taskOnce } = await import('../auth/chat-grant.mjs');
    const header = scope.prompt.slice(0,scope.prompt.lastIndexOf('\n')+1);
    for (const prompt of [scope.prompt + ' extra', scope.prompt.replace('"tasks":','"files":'),
      scope.prompt.replace('Write the','Execute the'),
      header + JSON.stringify({ decisions:[], tasks:[['A','B',[1]]] })]) {
      await assert.rejects(taskOnce({}, { ...scope, prompt }), /invalid_task_scope/);
    }
  }
  const program = scope.prompt.startsWith('Build one small offline command-line application.');
  if (program) {
    const {taskOnce} = await import('../auth/chat-grant.mjs');
    for (const prompt of [scope.prompt + ' extra', scope.prompt.replace('"request":', '"files":'),
        scope.prompt.replace("Build one", "Deploy one")]) {
      await assert.rejects(taskOnce({}, {...scope, prompt}), /invalid_task_scope/);
    }
  }
  const answer = program ? JSON.stringify({summary:"Order the unique numbers",
    main:"def solve(value): return sorted(set(value))", helper:"",
    examples:[[[2,1,2],[1,2]], [[],[]], [[-1],[-1]]]}) : writing ? JSON.stringify({ sections:[
    { task:1, title:'Report order', body:'The most recent reports appear first. Sort again to see the oldest report at the top.', inputs:[] },
    { task:2, title:'Sort shortcut', body:'Use the shortcut with the report list focused. Press it twice to restore the previous order.',
      inputs:[['Sort','S','Reverse chronological order']] }
  ] }) : design ? JSON.stringify({
    title:'Warehouse',item:'box',fields:[],columns:[['Label','text'],['Weight','number']],
    outputs:[['Mass','number',['sum1'],'']],print:[0,1],totals:[0],
    tests:[[[],[['A',3]],[3]],[[],[['A',3],['B',4]],[7]]]
  }) : scope.prompt.startsWith('Plan only.')
    ? JSON.stringify({ objective: 'Offline proposal', assumptions: [], questions: [],
      tasks: [{ source: JSON.parse(scope.prompt.split('\n').at(-1)).request,
        action: 'Review the request', check: 'Verify coverage', after: [] }] })
    : JSON.stringify({ analysis: 'Multiply by itself', expression: 'value * value' });
  const stream = fs.readFileSync(new URL('../../crates/atomos-provider/fixtures/qualification.sse',
    import.meta.url), 'utf8').trimEnd().replaceAll('"5"', () => JSON.stringify(answer)) + '\n\n';
  return mocked(account, expected, stream, async steps => {
    const result = await execute();
    assert.equal(result.receipt.outcome, 'answered');
    assert.equal(result.text, answer);
    assert.deepEqual(steps, [DISCOVERY, ENDPOINTS.token_endpoint, MODEL_CATALOG,
      'https://api.openai.com/v1/responses']);
    return result;
  });
}

async function mocked(test, expected, stream, work) {
  await withStore(test.dir, test.pass, s => s.save({ ...s.profile, expires_at: 1 }));
  const prior = { fetch: globalThis.fetch, request: https.request, log: console.log };
  const steps = [];
  try {
    console.log = () => {};
    globalThis.fetch = async (url, options) => {
      assert.equal(options.redirect, 'error');
      steps.push(url);
      if (url === DISCOVERY) {
        assert.equal(options.method, 'GET');
        return Response.json({ ...ENDPOINTS, code_challenge_methods_supported: ['S256'],
          id_token_signing_alg_values_supported: ['RS256'], token_endpoint_auth_methods_supported: ['none'] });
      }
      if (url === ENDPOINTS.token_endpoint) {
        assert.equal(options.method, 'POST');
        assert.equal(options.body.get('grant_type'), 'refresh_token');
        return Response.json({ token_type: 'Bearer', access_token: 'fixture-renewed',
          refresh_token: 'fixture-refresh', expires_in: 3600 });
      }
      assert.equal(url, MODEL_CATALOG);
      assert.equal(options.method, 'GET');
      assert.equal(options.headers.authorization, 'Bearer fixture-renewed');
      return Response.json({ models: [{ slug: expected.model, display_name: 'Fixture', visibility: 'list' }] });
    };
    https.request = (url, options, respond) => {
      const req = new EventEmitter();
      req.end = wire => {
        steps.push(url);
        assert.equal(options.method, 'POST');
        assert.equal(wire, JSON.stringify(expected));
        assert.equal(options.headers.authorization, 'Bearer fixture-renewed');
        assert.equal(options.agent, false);
        assert.equal(options.rejectUnauthorized, true);
        assert.equal(options.minVersion, 'TLSv1.2');
        respond({ statusCode: 200, headersDistinct: {}, rawTrailers: [], complete: true,
          destroy() {}, async *[Symbol.asyncIterator]() { yield Buffer.from(stream); } });
      };
      return req;
    };
    syncBuiltinESMExports();
    return await work(steps);
  } finally {
    globalThis.fetch = prior.fetch;
    https.request = prior.request;
    console.log = prior.log;
    syncBuiltinESMExports();
  }
}
