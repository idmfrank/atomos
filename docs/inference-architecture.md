# Reasoning and inference

ChatGPT or Codex supplies interactive reasoning in an owner-initiated session. The host runs deterministic work. It does not need a model or API credentials. [Roadmap](agent-roadmap.md).

The [project command](project-memory.md) and [sample workspace](ssh-workspace.md) operate without this provider stack. Only the [owner procedure](owner-auth.md#plan-completion-check) can request a separately reviewed plan check after the earlier stream ceiling is exhausted. The transport and accounting sections describe isolated fixtures and owner-controlled safeguards. None authorizes a request.

The [project replay](project-provider.md) uses the optional catalog feature to simulate a turn in a verified project. Its state and usage holds are independent of all qualification accounts and task attempt records.

The [proposed provider adapter](../openspec/changes/design-project-conversation/specs/provider-access/spec.md) must preserve local conversation identity across provider changes and block new calls when an applicable allowance is exhausted. The [offline evaluation](provider-feasibility.md) compares a direct Responses replay, a limited Codex event projection and a deterministic substitute. No reviewed signal establishes fresh application capacity for unattended recovery. A provider handle is private, replaceable state. No existing qualification grant or consumed attempt can be reused.

## Specification context

The [draft preview](specifications.md#offline-draft-experiment) consumes only explicit structured fields. The experiment performs no conversation extraction, credential lookup or model request. In [conversation review](conversation-review.md), ChatGPT or Codex selects one intent in the authorized interactive session. The host only checks the proposed fields and can split a single explicit acceptance sentence. No local model or background transcript reader is needed. Present a small proposal and explicit unknowns. Retrieve only selected scoped revisions and source freshness. Never replay a transcript to establish identity.

A [presentation hint](instance-interaction.md#optional-persona) is optional data for one session. Keep visual assets local. Tag model proposals independently of any retrieved host evidence. A saved requirement never alters admission, usage reservations, approval limits or the paused qualification state.

## Local first

Resolve a request using fresh verified evidence, scoped retrieval and approved procedures. When judgment is needed, preview a bounded question from the saved result or exception in the next authorized session. Send only approved context. Distinguish chat usage from model calls initiated by the worker. Reconsider a specialist only after measuring a specific gap on independent tasks.

## Owner review

The [preview command](ssh-workspace.md#review-before-sharing) turns one verified fixture outcome or recorded stop reason into a short question for the owner. It uses fixed text and requires no model. An optional label comes from the matching owner correction. Explanations and possible actions belong in the subsequent conversation. The worker never interprets a reply as permission.

The owner decides whether to copy any text into chat. No automatic transfer, provider selection, token reservation or approval consumption occurs. A draft can become stale. Request it again after changes to the task or its assessment.

## Scripted report proposals

The local worker accepts explicit `MockReport` commands. The in-process script receives only a scenario selector. It returns one JSON object of at most 512 bytes. The decoder admits exactly three string fields. The tool is `read`, the resource is `sample_report` or the negative fixture `other_report`, and the explanation template is `compare_counts`. Reject duplicate or extra fields, unknown values, arrays, trailing objects and oversized frames. This decoder is separate from text replay and has no network or credential adapter.

The [report policy](durable-local-tasks.md#report-identity-and-policy) still checks the owner's command. Only the registered sample can enter the existing isolated read and verification path. A proposed substitution yields a durable refusal. The comparison sentence is a fixed simulation for this frozen sample. It appears only in a completed result, separately from the locally verified status and evidence. Zero model calls apply to both scenarios.

Retries and restart use the saved normalized proposal. No script output can set identity, limits, permission or an arbitrary file path. No tool result goes back to the script.

## External augmentation

Unattended escalation is disabled. Live inference is disabled by default. Current policy permits zero incremental spend. Any paid use requires an explicit policy change, approved credentials, a disclosure scope and a spending ceiling. Never switch to a paid fallback, purchase credits automatically or assume that successful login or model discovery grants API access.

The owner qualification command targets [GPT-6.3 Astra](https://developers.openai.com/api/docs/models/gpt-6.3-astra) through the OpenAI Responses API. Make the model identifier, supported reasoning effort, request deadline, output limit and enablement explicit. Verify supported options and account access at qualification time. Keep this utility separate from the worker.

Future provider work should share normalized outcomes for refusal, unavailable model, authentication, denied access, rate limits, incomplete responses, cancellation and timeout. Track usage certainty separately. A mock result must be labeled in the result and audit record.

[Owner auth](owner-auth.md) is an explicit cold-path utility with encrypted credentials. Runtime credentials and unattended unlocking are unavailable. [Returning authentication](owner-auth.md#returning-account-on-a-new-host) carries the issued client, expected subject and a digest of unresolved accounting into a separate signed-out store. Preserve the original ledger. The summary is a snapshot, so verify current aggregate usage across hosts before admission. A host change never creates new spending authority.

## Request/accounting contract

Compile one canonical owned request containing all transmitted instructions, input, working history and approved memory/tool context. Bind exact bytes, account/model/policy, task/turn and fresh time to admission. Private disclosure needs policy approval. Never append context to an already authorized different request.

Offline foundations reserve durably before response reading and settle known usage before delivery. Unknown usage retains reservations and blocks according to policy; auth/rate/overrun conditions suspend durably. Storage failure suppresses delivery. Output failure is not a refund. Synthetic planning units are not measured provider entitlement/charges.

Production transport needs bounded lifetime, cancellation, size limits, validated endpoint/TLS/media/encoding, no implicit retries, token-expiry handling and sanitized errors. Do not claim a provider generation cap where unsupported. Live activation needs a reviewed concrete owner-authorized procedure. Model output never authorizes tools.

## Offline task attempts

The [simulation](../crates/atomos-tasks/src/attempts.rs) runs an accounting exercise in a dedicated task store. Its only input is synthetic task and attempt metadata, bounds and usage from a trusted fixture. It uses the task runtime's exclusive writer, clock checks and durable transactions. It has no transport, credentials or response text. Existing strict and extended replay keep their own journals. Local and scripted reports never spend this budget.

The owner and versioned limits are fixed at store creation. A positive attempt ID is unique in that store and binds a task ID and input, output and tool ceilings. A repeated reservation returns the original phase. Changed bounds or a different task conflict. The runtime admits at most one outstanding attempt, checking per-task and aggregate call counts and credits in the same transaction.

For deterministic tests, uncached input costs two credits per unit, cached input one, output four and tool units eight. Reserve all input at the uncached rate. Count cached input inside input and reasoning inside output. A fixture with ceilings of 10 input, 5 output and 1 tool reserves 48 credits. A terminal record of 8 input including 4 cached, 3 output including 2 reasoning and 1 tool costs 32. These synthetic weights convey no provider price or entitlement.

| Durable phase | Recovery and accounting |
| --- | --- |
| Reserved | Hold one call and its worst-case cost. Cancellation, timeout or recovery before send voids the hold and consumes the ID. |
| Unknown | The simulated send marker is committed. Retain the call and full hold across stops. Block new attempts. Missing or inconsistent usage cannot release it. |
| Settled | Matching terminal usage replaces the hold with actual cost before delivery. Late evidence for stopped work records the charge and suppresses delivery. |
| Delivered or suppressed | Preserve cost. Never repeat delivery. A failed acknowledgement cannot reopen a delivered attempt. |
| Overrun | A component exceeded its bound. Record actual cost, withhold delivery and block further reservations even when the total fits. |

The fixture acknowledges one simulated delivery after recording it. It cannot guarantee that a remote recipient received a response. Live work still needs approved account, model, price, exact payload, expiry and independently trustworthy settlement evidence.

## Offline provider exchange

[atomos-provider](../crates/atomos-provider/src/lib.rs) runs one synthetic exchange over a Tokio in-memory duplex stream. Rustls checks the certificate and server name against a fixture root. Hyper sends one HTTP/1.1 POST to the fixed Responses path with an inert authorization value. Tests compare the request bytes with the SHA-256 digest from the [offline preview](owner-auth.md#offline-qualification-review). No DNS lookup, socket, owner credential, redirect, retry or fallback is available.

The simulated grant must outlast the 30-second exchange deadline. For the fixed streaming request, the HTTP reader requires status 200 and accepts a single event-stream media type with optional UTF-8 charset or an absent media type. It rejects empty, repeated or conflicting media headers, unsupported content encodings and trailers. The [incremental decoder](../crates/atomos-core/src/responses/stream.rs) applies the extended replay rules across arbitrary fragments. It requires the selected model on response objects and rejects storage requests and nonzero cache-write counts. Limits are 256 KiB of body data, 32 KiB per SSE frame, 128 events and 4 KiB of text. A terminal event must be followed by valid body completion.

The [Node SDK stream reader](https://github.com/openai/openai-node/blob/master/src/core/streaming.ts) recognizes a `[DONE]` data marker. The [plan example](https://developers.openai.com/siwc/token-sharing-open-source/models-and-inference) checks for `response.completed`. The model-bound reader permits one unnamed marker only after validating that completion and its usage. It counts the marker against the frame budget, continues reading to EOF and rejects duplicate markers, named markers, additional events and unfinished framing. The marker provides no answer or usage evidence. Strict replay profiles keep their existing terminal rules.

The fixture uses one attempt ID per disposable simulation store. After the TLS handshake it commits a 512-credit reservation (128 input, 64 output, no tools) and a send marker before writing the HTTP request. These are synthetic accounting limits. The request contains no output cap. Terminal counts settle before delivery, including known usage on refusals and failures. A verified result requires the exact digit, a single valid request reference and a committed delivery. Only a reference digest leaves the adapter. Cancellation, a timeout or a broken stream after send cannot refund unresolved usage. A duplicate cannot start another exchange. The original strict and extended replay entry points retain their existing contracts.

A successful rehearsal proves the fixture only. Do not connect this test ledger to an owner account.

## OpenAI SDK adapter

The [owner adapter](../scripts/auth/openai-provider.mjs) uses the [official Node client](https://github.com/openai/openai-node) for Responses requests and stream events. It follows the [ChatGPT plan example](https://developers.openai.com/siwc/token-sharing-open-source/models-and-inference). The SDK credential is the current OAuth grant. There is no API key lookup, paid fallback, SDK retry or SDK logging. This adapter is outside the project worker and browser.

1. The account journal remains responsible for review, consent, budget, deadline, durable send intent and settlement. Authentication and status commands load no SDK.
2. The SDK builds the fixed streaming request. Its transport checks the method, URL, exact body, grant and client reference before opening one TLS connection. Only the reviewed headers leave the host. Node HTTPS preserves header multiplicity, body completeness and trailers. The SDK receives only bounded bytes.
3. Keep the first explicit failure even if another terminal arrives. Project only a [fixed code and parameter](../scripts/auth/provider-failure.mjs), event category and HTTP status. Treat unknown details as private. A provider failure cannot supply a successful answer.
4. Follow the [TypeScript plan example](https://developers.openai.com/siwc/token-sharing-open-source/models-and-inference). Call `client.responses.create` with streaming enabled and iterate the SDK events. Hand the SDK the complete bounded body without rewriting or removing notices. Require an explicit `response.completed`. The [integrity check](../scripts/auth/sdk-answer.mjs) compares each original frame to the SDK event, rejects duplicate keys and trailing data, and checks sequence, item boundaries, identity, text deltas, terminal output and tool restrictions. It cannot synthesize a successful result. The optional [SDK observation](owner-auth.md#sdk-observation) uses the same events in memory and does not affect settlement.
5. Only a reduced record reaches the [Rust verifier](../crates/atomos-core/src/responses/answer.rs) via `--sdk-answer`. Check response and message identifiers, model, role, completed text, exact answer and usage arithmetic. Only a match flag, counts and a response digest can return. Keep HTTP request correlation separate. No raw stream, reasoning, authentication or event history is passed to this verifier.
6. Basic replay and the separately authorized observation keep their own readers. Neither is a fallback for the plan adapter. Status reads and encrypted journal bindings are unchanged. Project a [fixed stage code](owner-auth.md#plan-response-diagnostics) only for an invalid plan stream without an explicit provider failure. Keep the full hold on rejection and never infer a code for a past result.

See [offline checks](resource-budget.md#provider-access-experiment). Installation and successful synthetic fixtures grant zero requests.

## One-use policy

The [owner utility](owner-auth.md#one-use-qualification) uses the [SDK adapter](#openai-sdk-adapter) with standard trusted roots, the fixed preview bytes and only the current plan grant. A fresh connection has a 30-second request deadline and a 256 KiB response bound. No redirects, retries, paid fallback, tools or model selection. The basic reader retains the rehearsal rules. Plan completions use the SDK event path above. Answer confirmation needs the exact digit and reported usage. Full verification additionally needs HTTP request correlation. Preserve the encrypted receipt for either outcome. The provider can reject the request or return an unsupported stream. An answer alone cannot qualify the route. Explicit conflicting media and encoding headers stop processing before body inspection. An absent content type on this fixed streaming request allows bounded inspection using the same decoder as a declared event stream. Never fall back to arbitrary text or JSON. Check every event and require valid body completion. An empty, oversized, truncated or malformed stream leaves the full reservation unresolved. On decoder rejection project only the error category, coarse body hint, last validated stage, event count and fixed event and item classes. The SDK cannot override a rejection or fall back to arbitrary content. Retain only [fixed diagnostic categories](owner-auth.md#response-diagnostics), a valid reference digest when present and validated counts.

New owner reviews bind a fresh random UUID for the [X-Client-Request-Id header](https://developers.openai.com/api/reference/overview#supplying-your-own-request-id-with-x-client-request-id) in the encrypted approval record. It can help provider support correlate a request. The server reference digest comes exclusively from a single valid X-Request-Id header. A missing server reference suppresses verification even when the decoder confirms the answer and reports usage. The client ID never substitutes for a server response.

The proposed personal-plan policy allows zero incremental spend. Accept it only after checking current [app controls](https://help.openai.com/en/articles/20001542-using-your-chatgpt-plan-in-other-apps-and-sites) and aggregate headroom. For the pinned [model](https://developers.openai.com/api/docs/models/gpt-6.3-astra), reserve its full published 922,000 input and 128,000 output limits, including cache and reasoning respectively. Recheck these limits before approval. The envelope is one new call and 1,050,000 local planning units. The aggregate ceiling of four calls and 1,053,072 units includes the supported chain of three unresolved holds. It cannot accommodate any other outstanding attempt. These units cannot establish available plan usage, a currency price or historical provider consumption. If the owner cannot accept potential exhaustion of the remaining included allowance, decline.

Under the exclusive vault writer lock, persist a waiting review bound to host, registration, subject, prior chain, proposal, policy, nonce and expiry. Only the same interactive session can accept the challenge. Before any send, exclusively create and synchronize a consumed intent holding the full reservation. Preserve it across credential changes, failure and restart. A separate synchronized receipt records the terminal outcome, reference digest when available, and counts or unresolved status. Count cached input and reasoning once. Overrun or missing reference suppresses success. Unknown usage retains the full hold. No result authorizes another request.

## Diagnostic policy

The [separate diagnostic](owner-auth.md#separate-media-diagnostic) has one purpose, to distinguish rejected media headers on the fixed synthetic request. It requires a closed original attempt with a full unresolved reservation, a media rejection, no reference digest and no saved diagnostic fields. The original review must match the same returning identity, continuity chain, request, policy and limits. Its digest binds the consumed intent, whose digest binds the receipt. The new decision includes the authenticated history through the receipt digest. The utility checks the original chain again after confirmation and before writing the extra intent.

The initial policy remains capped at four calls. The diagnostic policy permits one new call with a separate encrypted review, intent and receipt under the same writer lock. The four existing holds total 1,053,072 local units. Reserving another 1,050,000 units gives an aggregate limit of five calls and 2,103,072 units. A known terminal usage result can settle only the new reservation. Unknown usage retains it in full. All initial disclosure, zero incremental spend, deadline, model and decoder rules still apply. There is no automatic dispatch or follow-up authority.

## Stream check policy

[Owner-limited stream checks](owner-auth.md#owner-limited-stream-checks) require the exact original rejection described above and a closed diagnostic with HTTP 200, absent media type, absent content encoding and absent request ID. Both receipts must retain the full unknown reservation. Keep all five prior holds. The first consumed decision fixes a local ceiling for this returning store.

| Additional tests selected | Maximum aggregate calls | Maximum aggregate planning units |
| --- | ---: | ---: |
| None | 5 | 2,103,072 |
| One | 6 | 3,153,072 |
| Two | 7 | 4,203,072 |

Each new review binds the existing identity and receipt chain, fixed proposal, random client request ID, selected limits and expiry. Recheck the sealed history after confirmation under the writer lock. Persist a separate consumed intent reserving 1,050,000 units before each send. Settle only that reservation with validated terminal usage. Unknown usage keeps the full hold. These are local planning bounds. The provider has no per-request output cap on this route.

Each review can authorize only one request with the one-use transport and spending rules. A verified result, usage overrun, authorization failure, rate limit, unsupported response or exhausted ceiling closes the sequence. A consumed intent without a receipt blocks further attempts. Any remaining review requires a fresh owner decision that includes the last result and cumulative holds. Report validated usage even when the server reference is missing. Verification still requires independent server evidence.

## Plan completion policy

The [owner procedure](owner-auth.md#plan-completion-check) uses the same fixed body and direct plan transport. It adds one independent decision after an authenticated chain with two closed stream rejections. The second rejection must have the recognized unsupported event diagnostic at the text part after five validated events. The diagnostic never identified the original event type. A compatible synthetic example cannot prove live compatibility.

- Seven previous records retain 4,203,072 local planning units. The new ceiling is eight cumulative attempts and 5,253,072 units. The additional reservation covers the model's full input and output bounds. These figures do not measure provider consumption or plan capacity. No incremental spend is authorized.
- Before review, validate the original history, refresh only an expiring grant and check the exact catalog slug using the selected account. Detect changes to sealed files after the owner's decision. The exclusive writer, two-minute challenge, durable intent before transport and separate encrypted receipt remain mandatory. The old policies do not gain another attempt.
- The SDK decodes the whole event. AtomOS counts up to four supplemental events within the 128-event limit. Sequenced `keepalive` events can occur between creation and completion. Other inert `response.*` notices must fall inside the open text part. Verify supplied response and item IDs and output and content indexes. Reject restricted event types and direct claims about output, tools, usage or completion.
- Ignore the remaining attributes, including nested metadata and annotations. They never supply text, usage, identity or authority. Only the count reaches the reduced record. The original byte, JSON, sequence and SDK agreement checks still cover the entire event. The replay probe keeps its separate grammar.
- A matching completed stream can establish the synthetic answer with a digest of its response ID. Never substitute that ID for the required HTTP request reference. Keep the stricter verification flag false if the header is unavailable. A cancelled, malformed or uncertain send cannot be replayed. Neither signal authorizes general inference.

## Terminal observation

The [optional evidence procedure](owner-auth.md#terminal-observation) requires the exact sealed chain above plus a closed, untyped plan stream rejected at in-progress after two events with the unsupported, other and no-item labels. These labels do not identify an event name. All eight attempts retain 5,253,072 local planning units. Only a fresh owner decision can reserve another 1,050,000 for one fixed POST, bringing the ceiling to nine attempts and 6,303,072 units. No old decision or limit changes.

The plan reader runs first. On unsupported or protocol rejection only, the Rust observer examines the same complete bounded bytes locally. It requires matching model and response identity, consecutive frames, matching message, part and text events, the expected digit, a successful terminal, reported usage within limits and clean EOF. Up to 32 unfamiliar frames can be counted as opaque. They cannot supply any of those facts. Reject recognized tool or failure signals, conflicting envelope fields and inconsistent indices. A compact terminal may omit output only after the complete item has been checked. Any explicit output must match.

This narrow observation cannot certify the meaning of unknown events. It returns counts and a response digest, never text or authority. Even a positive observation leaves the original rejection, unknown usage, full hold and failed verification unchanged. No raw stream is saved. The replay and project decoders are unchanged.

## SDK qualification policy

The [owner SDK review](owner-auth.md#one-use-sdk-qualification) uses a distinct encrypted journal after the terminal observation. It authenticates every prior review, consumed intent and receipt against the original returning account. The ninth receipt must be the untyped invalid stream described above with a protocol rejection at terminal, an unparsed event, no item and four validated events in the observer. No answer, usage, server reference or SDK failure code was recovered. This signature identifies a local rejection only. A different ninth result, missing receipt or interrupted attempt stops the review before account traffic.

The policy retains nine attempts and 6,303,072 local planning units. One separately approved request reserves another 1,050,000, for ceilings of ten attempts and 7,353,072 units. These are local accounting bounds. They cannot establish actual provider consumption or available capacity. The original budgets and receipts remain unchanged.

Use the existing exclusive writer, fixed proposal digest, grant and catalog checks, two-minute decision and durable intent before transport. Recheck the sealed history after approval. The [SDK adapter](#openai-sdk-adapter) uses the SDK event path and final-record verification without observation fallback. Only consistent SDK completion, the verified response identity, exact answer and valid reported usage confirm completion. HTTP request verification separately requires the server reference. Preserve unknown usage on an invalid stream and never dispatch again after consumption, including on lost acknowledgement. No result enables browser or background inference.

## Usage recovery policy

Read the [usage recovery procedure](owner-auth.md#usage-recovery-qualification) before any account traffic. Derive a pause from the structured subscription sharing limit code, including an error inside an HTTP 200 stream. Distinguish an unavailable usage check from exhaustion. Keep the original transport result and sealed accounting unchanged.

Only the exact tenth SDK rejection qualifies for this separate journal. Require the invalid stream with absent media headers and request ID, two validated events, the unsupported in-progress event and the structured usage-limit error with no parameter. No answer, usage or reference was confirmed. Missing, interrupted and different histories stop before discovery. The same reviewed SDK proposal, lock, history recheck and one-use intent apply. Reserve 1,050,000 additional local units for ceilings of eleven attempts and 8,403,072 units. A new approval never settles any prior hold. This is a standalone owner test with no background dispatch.

## Native answer policy

The [native answer check](owner-auth.md#native-answer-qualification) authenticates the original account and all prior decisions through the exact eleventh receipt. Require the prior reader's untyped invalid stream, absent encoding and request ID, unsupported event at the content part after five validated events, other event class and no item class. No answer, usage, request reference or provider failure was established for this attempt. This signature does not identify an event name. A different, missing or interrupted result blocks discovery and dispatch.

The offline preview grants no authority. The new journal binds a fresh owner decision to the same fixed proposal, SDK plan path and cumulative ceiling. Preserve eleven attempts and 8,403,072 local units. One new reservation of 1,050,000 units allows at most twelve attempts and 9,453,072 units in total. These bounds cannot establish actual consumption. Under the existing exclusive lock recheck the history after approval, synchronize a new intent before sending and retain uncertainty after loss. No retry, fallback or automatic follow-up.

## Final response policy

The [final response check](owner-auth.md#final-response-qualification) requires the entire sealed chain through the original native decision. Only a closed untyped HTTP 200 invalid stream with absent encoding and request ID, no recorded decoder or SDK diagnosis, no provider failure, no answer and unknown usage qualifies. A diagnosed failure, successful answer, missing receipt or altered record blocks this path before discovery. The absence of a diagnosis says nothing about the original cause.

The `final-` journal has its own two-minute challenge and consumed intent. It binds the unchanged proposal and twelve closed attempts retaining 9,453,072 planning units. One further reservation of 1,050,000 brings the ceiling to thirteen attempts and 10,503,072 local units. Neither figure measures provider consumption. Apply the same included-only checks, exclusive lock, history recheck and durable intent rules. The SDK final response path never sends a second request for a lost or rejected result.

## Metadata compatibility policy

The [metadata check](owner-auth.md#metadata-compatibility-qualification) authenticates the sealed chain through the exact closed final response receipt. Require the original generic `metadata` code on an untyped HTTP 200 invalid stream with absent encoding and request ID, unknown usage and no provider failure, answer, decoder diagnosis or reference. A more specific code, missing receipt or different result blocks discovery and dispatch. The generic code cannot identify the event.

The `metadata-` journal retains thirteen previous attempts and 10,503,072 local planning units. The same fixed proposal allows one new reservation of 1,050,000 for a cumulative ceiling of fourteen attempts and 11,553,072 units. Reservations do not establish provider consumption. Recheck the account and history under the writer lock, consume a distinct intent before sending and never reopen it after loss. A new usage limit pauses work. No retries, tool access, paid fallback or background inference.

## End-to-end policy

The [owner check](owner-auth.md#end-to-end-qualification) authenticates the complete chain through the closed diagnostic. Require an invalid HTTP 200 stream with absent media headers and request ID, `completed_expected` from the SDK, `metadata_payload` from local validation, unknown usage and a full reservation. No answer confirmation, saved reference, decoder diagnosis or provider failure may accompany it. A different observation, missing receipt or matching answer alone cannot open the review.

The separate `endtoend-` journal binds the unchanged arithmetic proposal, required diagnostics and all sixteen prior decisions to one approval. The prior 13,653,072 local planning units plus one 1,050,000-unit reservation give a ceiling of 14,703,072 units and seventeen calls. Consume the intent before dispatch. Use the same response to check SDK evidence, answer, usage and HTTP correlation. Preserve previous receipts and reservations even on success. Missing acknowledgement leaves the new reservation unresolved and the intent consumed.

## SDK diagnostic policy

The [diagnostic qualification](owner-auth.md#sdk-diagnostic-qualification) authenticates all fifteen previous decisions. The snapshot must have closed with an invalid HTTP 200 stream, absent media headers and request ID, `metadata_payload`, unknown usage and no SDK observation, answer, reference, decoder diagnosis or provider failure. An observation from a newer reader cannot substitute for that receipt.

The separate `probe-` journal binds the unchanged proposal, mandatory diagnostics and 12,603,072 prior planning units to a new approval. One consumed intent reserves 1,050,000 more, for at most sixteen calls and 13,653,072 units. Recheck the same account and sealed records before sending. The observation comes from the same SDK events. It cannot settle usage, establish HTTP correlation, or enable another request. A missing receipt keeps the full reservation.

## Snapshot qualification policy

The [snapshot check](owner-auth.md#snapshot-qualification) authenticates the chain through the closed metadata check. Require an invalid HTTP 200 stream with absent media headers and request ID, the original `metadata_fields` code, unknown usage and no answer, reference, decoder diagnosis or provider failure. Neither a newer diagnosis nor the earlier generic code qualifies. This evidence does not identify the actual field.

The `snapshot-` journal binds fourteen previous attempts retaining 11,553,072 planning units to one unchanged proposal. Only a fresh approval can reserve 1,050,000 more, for a maximum of fifteen attempts and 12,603,072 local units. Recheck the account and unchanged sealed history before dispatch. Consume intent before transport. Preserve unresolved usage after interruption. No automatic follow-up or paid fallback.

## Proposed qualification sequence

The [offline preview](owner-auth.md#offline-qualification-review) fixes one arithmetic prompt, expected digit, model and low reasoning effort. The proposal requests streaming without storage, a 30-second deadline and a 256 KiB response ceiling. It allows no redirects, retries, tools, private context or incremental spend. The [plan inference contract](https://developers.openai.com/siwc/token-sharing-open-source/models-and-inference) requires a model available to the signed-in account. The [plan route limitations](https://developers.openai.com/siwc/token-sharing-open-source/preview-limitations) exclude `max_output_tokens`. The preview omits that field and reports a null provider output cap. Local response and time limits cannot bound generation or charges. Block live use until conservative input and worst-case output bounds fit reviewed policy and headroom. Never substitute a paid endpoint.

The two hashes cover compact UTF-8 JSON in the emitted property order without a trailing newline, first the body and then the entire proposal including the body. These hashes identify the review content only. The one-use decision also binds the generated request header, identity, task, budget, expiry and use count. Require a terminal completion with the expected answer, verified usage and a request reference for success. Treat a partial stream or missing usage as unresolved. Never replay a request just to recover a reference.

1. Prove credential-free operation, one deterministic read and one mock proposal. Reject unregistered tools and unapproved arguments before execution.
2. Reserve conservative input, cache, output including reasoning, and applicable tool costs against task and aggregate limits atomically. Stop when price bounds, authorization or budget are unavailable. Distinguish reported usage from estimates and unresolved reservations. Local checks cannot guarantee a provider billing ceiling.
3. Any future live work needs a separate reviewed decision. Preserve consumed approvals and uncertain usage. Never infer permission from a successful simulation or send follow-up evidence automatically.

## Validation

Use synthetic strict/extended fixtures covering completion/refusal/failure, malformed framing, usage, cancellation, identity and persistence faults. Preserve independent text/charge expectations. Test full context and transport failures before credentials. Keep local operation useful offline. [Resources](resource-budget.md), [security](threat-model.md).

## Single browser delivery

The [owner operation](owner-auth.md#one-browser-message) requires the complete closed history through a confirmed SDK answer. It retains every earlier unknown reservation and counts the reported usage of that answer. It reserves the full request maximum again, without treating planning units as provider billing. It binds the new decision to the account chain, selected project, original revision, submission key, message text, exact body and limits.

The official SDK sends a single text input with no previous response, tools or storage. The same bounded stream and Rust checks apply. The fixed arithmetic match flag has no meaning for a free-text reply. Require confirmed message identity, matching text and deltas, terminal completion and valid usage. Save a plain-text suggestion only after the private receipt. Never infer truth, authorize work or enable a second turn from this result.

## Project session delivery

The free-text SDK reader and independent wire check share a 1,024-event ceiling for browser and project replies. Comments and the final `[DONE]` marker consume no event slots. Count the first event beyond the limit and reject the stream without retaining it as an answer. A count of 1,025 means at least that many events were seen. The 256 KiB wire limit, 32 KiB frame limit, 4 KiB text limit, four supplemental events, 30-second deadline and full completion and usage checks still apply. The fixed probe and replay limits are separate.

The [owner process](owner-auth.md#project-chat-session) verifies the previous confirmed browser receipt and binds a new decision to the project, account, encrypted history, model, allowance and expiry. It keeps two complete live pairs in memory. Every explicit send builds a new request through the same pinned SDK and response checks. Simulation, the original one-use reply, other sessions, files and tools supply no context.

The catalog claims one selected revision and advances a serial. The encrypted account ledger records an unknown intent before the single provider call. Only a confirmed answer with reported usage replaces that reservation with counts. Settle the ledger before committing the project reply. A crash across stores can leave evidence requiring reconciliation. Refuse to resume a sending or interrupted turn, inconsistent serials or unresolved delivery. No timer initiates a new request.

### Project usage acknowledgment

[Local recovery](offline-executor.md#unknown-project-usage) stores a separate acknowledgment inside the encrypted session journal under the existing writer lock. It binds the project, original record position and contents, account history, nonce and expiry. The original row remains unchanged. Acknowledgments add no calls, units or browser serials. Reopening the reader checks the binding before using the decision. Only the last row can affect eligibility. A new durable intent supersedes that eligibility even if the response is lost.

The send path still rejects every previously consumed project and task pair. Its fresh review binds the updated journal and includes the unresolved hold. The recovery decision cannot approve the send. Browser sessions and fixed qualifications keep their existing rules.

## Browser approval

The optional [owner service](owner-auth.md#browser-session-service) runs the same session loop as the terminal. The authenticated HTTPS handler forwards bounded binary requests over a private Unix socket. The broker checks a project, independent login binding and per-review identifier before returning a summary or accepting its exact decision digest. Checking history, refreshing the page and granting a session cannot dispatch a provider message. Only the existing project send path can select a post. A stopped, expired or interrupted grant cannot restart on a timer.

## Resuming project context

In [workspace mode](project-workspace.md), the catalog selects at most two complete live pairs for the chosen project, oldest first. The review binds their digest. Recheck the selection under the catalog lock before opening, claiming and settling. The shared ledger keeps prior reservations across switches. No model call is needed to summarize or reopen history.
