# Reasoning and inference

Inference is optional; identity, memory, tasks and permissions belong to the agent. [Roadmap](agent-roadmap.md).

## Local first

Use deterministic commands, scoped retrieval and validated procedures. Benchmark local models on the actual hardware for task quality, latency and memory before selecting one. Fitting in RAM does not qualify reasoning. Learning means retained knowledge/evaluated procedures, not automatic training or constant inference.

## External augmentation

Live inference is disabled by default. Current policy permits zero incremental spend. Any paid use requires an explicit policy change, approved credentials, a disclosure scope and a spending ceiling. Never switch to a paid fallback, purchase credits automatically or assume that successful login or model discovery grants API access.

The proposed first external adapter targets [GPT-6.3 Astra](https://developers.openai.com/api/docs/models/gpt-6.3-astra) through the OpenAI Responses API. Make the model identifier, supported reasoning effort, request deadline, output limit and enablement explicit. Verify supported options and account access at qualification time. Keep provider-side persistent reasoning outside this milestone.

Start with a scripted provider and a bounded structured proposal decoder alongside the existing text-only replay profiles. Share normalized outcomes for refusal, unavailable model, authentication, denied access, rate limits, incomplete responses, cancellation and timeout. Track usage certainty separately. A mock result must be labeled in the browser and audit record.

[Owner auth](owner-auth.md) is an explicit cold-path utility with encrypted credentials. No runtime credential bridge or production inference transport exists; no unattended unlocking. Preserve account identity and existing usage; no re-registration or reset to bypass state.

## Request/accounting contract

Compile one canonical owned request containing all transmitted instructions, input, working history and approved memory/tool context. Bind exact bytes, account/model/policy, task/turn and fresh time to admission. Private disclosure needs policy approval. Never append context to an already authorized different request.

Offline foundations reserve durably before response reading and settle known usage before delivery. Unknown usage retains reservations and blocks according to policy; auth/rate/overrun conditions suspend durably. Storage failure suppresses delivery. Output failure is not a refund. Synthetic planning units are not measured provider entitlement/charges.

Production transport needs bounded lifetime, cancellation, size limits, validated endpoint/TLS/media/encoding, no implicit retries, token-expiry handling and sanitized errors. Do not claim a provider generation cap where unsupported. Live activation needs a reviewed concrete owner-authorized procedure. Model output never authorizes tools.

## Proposed qualification sequence

1. Prove credential-free operation, one deterministic read and one mock proposal. Reject unregistered tools and unapproved arguments before execution.
2. Reserve conservative input, cache, output including reasoning, and applicable tool costs against task and aggregate limits atomically. Stop when price bounds, authorization or budget are unavailable. Distinguish reported usage from estimates and unresolved reservations. Local checks cannot guarantee a provider billing ceiling.
3. After owner review, qualify one minimal synthetic request. Record its outcome and request reference. Require separate authorization for a complete two-request exchange with one local tool call. Recheck the exact follow-up evidence before sending it. Stop on cancellation or ambiguous usage.

## Validation

Use synthetic strict/extended fixtures covering completion/refusal/failure, malformed framing, usage, cancellation, identity and persistence faults. Preserve independent text/charge expectations. Test full context and transport failures before credentials. Keep local operation useful offline. [Resources](resource-budget.md), [security](threat-model.md).
