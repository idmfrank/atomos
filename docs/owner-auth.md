# Owner authentication

**Project inference defaults to off.** The [browser review](#one-browser-message) permits one separately approved message in an opt-in build. A confirmed answer is required before a separate [project chat session](#project-chat-session). The optional [plan completion check](#plan-completion-check) requires a separate owner decision. The owner runs this utility separately from the browser and workers. Preserve the existing store and consumed decisions. No procedure on this page grants permission to send a request. Skip this utility when setting up [project continuity](project-memory.md) or the [sample worker](ssh-workspace.md).

The owner-run Node utility manages official authorization, account continuity and model discovery. The authentication command cannot send an inference request. The separate qualification utility has its own gates. Credentials are separate from AMG and task state. [Inference](inference-architecture.md) | [Security](threat-model.md).

## SDK setup for qualification

The standalone inference review uses the [OpenAI Node SDK](inference-architecture.md#openai-sdk-adapter). Use Node.js 22 or newer and provision the [locked dependency](../scripts/auth/package-lock.json) in the development checkout with `npm ci --prefix scripts/auth --ignore-scripts --no-audit --no-fund`. Package provisioning can contact npm. Run the [offline tests](resource-budget.md#provider-access-experiment) separately. Never install packages inside the account store. For a separately reviewed private release, include the manifest, lock and matching installed dependency beside the auth modules and decoder.

Run from a clean environment without `OPENAI_*` overrides. The SDK receives the current plan grant only through the owner approval path. Model discovery, local status and receipt recovery work without the SDK. Switching clients cannot reopen a consumed decision or recover an error absent from an earlier receipt. Installation alone never authorizes a request.

The [SDK plan reader](inference-architecture.md#openai-sdk-adapter) needs the matching `sdk-answer.mjs` and release verifier with `--sdk-answer` support. A closed recovery decision stays closed. Inspect its saved result using `recovery-status` only. Existing decoder diagnostics describe the original attempt and cannot identify an unrecorded event.

## SDK observation

For an eligible, unused included-only review, append `--diagnose-sdk` after `--confirm-included-only` to enable a fixed local observation on that one request. This option is available on recovery, native, final, metadata and snapshot reviews. The [diagnostic](#sdk-diagnostic-qualification) and [end-to-end](#end-to-end-qualification) checks require it. It changes neither the prompt nor the approval process. A review can renew credentials and check the catalog. Use status alone for offline inspection. Never run review again for a consumed attempt.

The encrypted receipt may contain `sdk_observation` alongside the normal verdict. An old receipt without this field remains unchanged.

| Observation | What the SDK event stream showed |
|---|---|
| `completed_expected`, `completed_other` | A single completion ended in an assistant message with the expected text or different text |
| `no_text`, `no_completion`, `multiple_completions` | No suitable text, no completed event or conflicting completions |
| `provider_failure`, `sdk_error` | A failure event or an SDK exception interrupted processing |

The SDK decodes supplemental metadata. Its contents never appear in the observation or receipt. A diagnostic match can coexist with an invalid stream. For example, the SDK can receive the expected text while the usage totals disagree. Check `completion_confirmed`, `usage_status` and `verified` separately. Observation cannot release an answer, settle usage, authorize a retry or recover the content of an earlier response. No raw provider data is stored.

## Plan response diagnostics

On a closed `invalid_stream` receipt, inspect the saved status only. A recognized `provider_failure` takes precedence. Otherwise the optional `sdk_diagnostic` identifies the check that stopped processing. Keep the receipt private. A code cannot restore an answer, prove provider usage or reopen a decision. A missing code on an older result stays missing.

| Code | What to investigate offline |
|---|---|
| `body`, `framing`, `trailing_data`, `event_json`, `stream_limit` | HTTP completeness, event boundaries, duplicate keys, stop marker or local limits |
| `sequence`, `completion`, `identity` | Ordering, missing or repeated evidence, mismatched response, item or model |
| `metadata_position` | An extension arrived outside the open text part. A validated keepalive can also occur elsewhere between creation and completion. |
| `metadata_count` | More than four supplemental events, including keepalives |
| `metadata_type` | Unrecognized notice name format |
| `metadata_restricted` | A name indicates a restricted event, such as a tool call, steering or a failure signal |
| `metadata_extension`, `metadata_payload`, `metadata_value` | Earlier attribute checks rejected a notice. These codes remain readable. They cannot identify the original field or reopen the request. |
| `metadata_fields` | Earlier field rejection. The event, key and value cannot be recovered from this code. |
| `metadata` | Earlier receipt with no finer distinction. Preserve it unchanged. |
| `policy`, `output`, `text_conflict` | Direct conflicts on notices, tool signals, output shape, missing SDK deltas or conflicting streamed and final text |
| `sdk_disagreement` | The decoded SDK events differ from the original frames |
| `sdk_stream`, `adapter` | SDK processing or an unexpected local audit error |
| `usage`, `verifier_rejected` | Usage fields or the reduced record rejected by Rust, including inconsistent totals |
| `verifier_unavailable`, `verifier_output` | Verifier execution or unreadable proof |

## End-to-end qualification

Use the reviewed private build on the original installation. Keep the passphrase, challenge and receipt private. This [one-use policy](inference-architecture.md#end-to-end-policy) tests a fixed arithmetic request. It cannot enable project chat.

1. Run `node qualify-once.mjs endtoend-status ABSOLUTE_PRIVATE_DIR` offline. Expect `unused`, 16 prior records, 13,653,072 retained planning units, unknown prior usage and zero authorized requests. The previous diagnostic must have both `sdk_observation: completed_expected` and `sdk_diagnostic: metadata_payload`. Check the original prompt, `sdk_diagnostics: true`, 1,050,000 reserved units and a 14,703,072-unit ceiling. Status cannot renew credentials, read the catalog or issue a challenge.
2. Stop on missing, conflicting, interrupted or consumed evidence. Let any pending review expire. Confirm the same personal account, one sending installation, included capacity in every applicable window and the app, app limit below 100% and connected-app credits off.
3. Only when ready for account traffic, run `node qualify-once.mjs endtoend-review ABSOLUTE_PRIVATE_DIR --check-model-and-renew-if-needed --confirm-included-only --diagnose-sdk`. Renewal and model discovery may occur before approval. Neither confirms capacity.
4. Compare the proposal and limits with the preview. Press Enter alone to decline. Entering the fresh `VERIFY` challenge within two minutes sends one request immediately. There is no provider output cap. The request can consume remaining included usage. No retries, redirects, tools or paid fallback.
5. After dispatch, use only `endtoend-status`. Check that the saved outcome matches the review. A missing receipt keeps the full reservation and blocks replay.

| Evidence | Interpretation |
|---|---|
| `sdk_observation: completed_expected` | The SDK saw the expected answer. This alone cannot establish usage. |
| `outcome: matched`, `completion_confirmed: true`, `usage_status: reported` | AtomOS accepted the answer and reported usage for this request. Earlier usage stays unknown. |
| `verified: true` | HTTP request correlation also passed. A confirmed answer with `verified: false` lacks full correlation. |

## SDK diagnostic qualification

Use the reviewed private build on the original installation. Keep the vault passphrase, challenge and full receipt private. The [policy](inference-architecture.md#sdk-diagnostic-policy) requires the original closed snapshot payload rejection without an SDK observation.

1. Run `node qualify-once.mjs probe-status ABSOLUTE_PRIVATE_DIR` offline. Expect `unused`, 15 prior records, 12,603,072 retained planning units, unknown prior usage, zero authorized requests and `previous.sdk_diagnostic` equal to `metadata_payload`. Verify the same arithmetic prompt, `sdk_diagnostics: true`, 1,050,000 reserved units and 13,653,072 aggregate units. Status cannot refresh, discover models, generate a challenge or send.
2. Stop on missing, conflicting, interrupted or consumed evidence. Let a pending review expire. Confirm the same personal account, one sending installation, remaining included capacity in every applicable window and the app, an app limit below 100% and connected-app credit use off.
3. Only when ready for account traffic, run `node qualify-once.mjs probe-review ABSOLUTE_PRIVATE_DIR --check-model-and-renew-if-needed --confirm-included-only --diagnose-sdk`. Renewal and model discovery can occur before approval. Neither verifies capacity.
4. Compare the proposal and limits with the preview. Press Enter alone to decline. The fresh `PROBE` challenge expires after two minutes. Entering it sends one request immediately. No provider output cap applies. It could consume remaining included usage. No retry, fallback or follow-up runs.
5. If interrupted, use only `probe-status`. Never repeat a consumed request. Compare the [SDK observation](#sdk-observation) with `sdk_diagnostic`, `completion_confirmed`, `usage_status` and `verified`. Even `completed_expected` alone cannot confirm usage or HTTP correlation. A missing observation leaves the SDK result unknown.

## Snapshot qualification

Use the reviewed private build on the original installation. The [snapshot policy](inference-architecture.md#snapshot-qualification-policy) requires the original field rejection from the closed metadata check. Keep credentials, challenges and full receipts private.

1. Run `node qualify-once.mjs snapshot-status ABSOLUTE_PRIVATE_DIR` offline. Check for `unused`, fourteen prior records, 11,553,072 prior retained units, zero authorized requests and `previous.sdk_diagnostic` equal to `metadata_fields`. Check the unchanged arithmetic proposal, 1,050,000-unit reservation and 12,603,072-unit ceiling. These are planning units. Previous usage remains unknown. Status cannot renew, discover models or issue a challenge.
2. Stop on missing, conflicting, interrupted or consumed evidence. Let a pending review expire. Independently verify the same personal account, one sending installation, included capacity in every applicable plan window and the app, an app limit below 100% and connected-app credit use off.
3. Only when ready for account traffic, run `node qualify-once.mjs snapshot-review ABSOLUTE_PRIVATE_DIR --check-model-and-renew-if-needed --confirm-included-only`. This may renew the grant and check the catalog. Neither confirms capacity.
4. Compare the proposal and cumulative limits with the offline preview. Press Enter alone to decline. Entering the fresh `SNAPSHOT` challenge within two minutes sends one request immediately. There is no provider output cap. It could consume remaining included usage.
5. If the reply is lost, use only `snapshot-status`. Never repeat a consumed request. Check `completion_confirmed` for the answer and reported usage, `verified` for additional HTTP correlation and [fixed diagnostic codes](#plan-response-diagnostics) for rejection evidence.

## Metadata compatibility qualification

Use the reviewed private build and the existing account on the original installation. Keep the passphrase, challenge and full receipt private. The [metadata compatibility policy](inference-architecture.md#metadata-compatibility-policy) requires the original generic metadata rejection. A more specific diagnostic does not qualify.

1. Run `node qualify-once.mjs metadata-status ABSOLUTE_PRIVATE_DIR` offline. Expect `unused`, thirteen prior records, 10,503,072 prior retained units, zero authorized requests and `previous.sdk_diagnostic` equal to `metadata`. Inspect the same arithmetic request, 1,050,000-unit reservation and 11,553,072-unit ceiling. This command cannot renew, discover models, issue a challenge or reserve a send. Stop on missing, conflicting, interrupted or closed evidence. A pending review must expire.
2. Independently verify the same personal account, a single sending installation, included usage available in every applicable plan window and the app, the app limit below 100% and connected-app credit spending off. Review all unresolved holds before accepting the cumulative ceiling.
3. Only after deciding to permit account traffic, run `node qualify-once.mjs metadata-review ABSOLUTE_PRIVATE_DIR --check-model-and-renew-if-needed --confirm-included-only`. This may renew authentication and list models. It cannot establish remaining capacity.
4. Compare the proposal with the offline preview. Press Enter alone to decline. Entering the fresh `METADATA` challenge within two minutes sends one request immediately. There is no provider output cap. The request could consume remaining included usage.
5. After a lost reply use only `metadata-status`. Check `completion_confirmed` for answer and usage, `verified` for additional HTTP correlation and the [fixed diagnostic codes](#plan-response-diagnostics) for rejection evidence. Any consumed intent stays closed. Do not repeat the request.

## Final response qualification

Use only the reviewed private installation and its existing account. Preserve all previous journals. The [final response policy](inference-architecture.md#final-response-policy) requires the exact closed native rejection without a recorded diagnosis. Keep the vault passphrase, challenge and full receipt private.

1. Run `node qualify-once.mjs final-status ABSOLUTE_PRIVATE_DIR` locally. Expect `unused`, twelve prior records, 9,453,072 prior retained units and zero authorized requests. Verify one unchanged arithmetic prompt, a 1,050,000-unit reservation and a ceiling of 10,503,072 units across thirteen attempts. This preview issues no challenge, reserves nothing and makes no account requests. Stop on missing, conflicting, closed or interrupted evidence. A pending review must expire.
2. Independently confirm the same personal account, only one sending installation, included plan and app capacity in every applicable window, the app limit below 100% and app credit use off. Accept the previous unresolved holds only if the cumulative bounds are appropriate.
3. Only after a separate decision to allow account traffic, run `node qualify-once.mjs final-review ABSOLUTE_PRIVATE_DIR --check-model-and-renew-if-needed --confirm-included-only`. This may renew the grant and list models. Discovery cannot establish remaining capacity.
4. Compare the displayed proposal with the preview. Press Enter alone to decline. Entering the displayed `FINAL` challenge within two minutes sends one request immediately. There is no provider output cap. The request could consume remaining included usage.
5. After a lost reply, use only `final-status`. Check `completion_confirmed` for answer and usage, `verified` for additional HTTP correlation and [diagnostic codes](#plan-response-diagnostics) for rejection evidence. A consumed intent cannot be replayed. A usage limit pauses work. No project or background inference is enabled.

## Native answer qualification

Use only the reviewed private build on the original installation. The [native answer policy](inference-architecture.md#native-answer-policy) checks the entire sealed history. The owner enters the vault passphrase and any challenge only in the local terminal. Keep the full output private.

1. **Offline preview.** Run `node qualify-once.mjs native-status ABSOLUTE_PRIVATE_DIR`. Expect `unused`, eleven prior records, 8,403,072 retained planning units and zero authorized requests. Inspect the exact prompt and limits under `preview`. This does not renew authentication, list models, issue a challenge or reserve another attempt. Stop on missing, conflicting, interrupted or closed history. A pending review must expire.
2. **Check capacity independently.** Confirm the same personal account, a single sending installation, included usage remaining for every applicable plan window and the app, an app limit below 100% and connected-app credit use off. Accept the unresolved holds only if the displayed cumulative limits are appropriate. If uncertain, stay offline.
3. **Separate owner review.** Only when ready for account traffic, run `node qualify-once.mjs native-review ABSOLUTE_PRIVATE_DIR --check-model-and-renew-if-needed --confirm-included-only`. This may renew the grant and list models. The flags attest to the checks above. They cannot establish capacity or approve inference.
4. Compare the displayed proposal with the preview. Press Enter alone to decline. Entering the fresh `NATIVE` challenge within two minutes sends one fixed request immediately. There is no per-request output cap. It could consume remaining included usage.
5. After a lost reply use only `native-status`. A consumed intent permanently closes the decision. Read `completion_confirmed` for the answer and usage, `verified` for additional HTTP correlation and `provider_failure` for a sanitized failure when available. A new limit pauses usage. No result permits another request, project disclosure or background inference.

## Usage recovery qualification

A closed SDK receipt can also report `usage_state: paused`. Keep the consumed intent and unresolved usage. A provider error may arrive after streaming starts. An HTTP success, changed subscription, reset time or model listing alone cannot release the pause.

1. Use the reviewed build and original installation only. Run `node qualify-once.mjs recovery-status ABSOLUTE_PRIVATE_DIR` locally. Expect an unused **new** decision, usage paused for `usage_limit`, ten prior records, 7,353,072 retained planning units and zero authorized requests. Any missing or different history stops this path.
2. Check the same personal account's usage settings independently. Require included capacity in every applicable plan window and the app, an app limit below 100%, connected-app credit use off and only this installation sending. No fixed reset interval is assumed. If uncertain, stay paused.
3. Only after those checks, the owner can run `node qualify-once.mjs recovery-review ABSOLUTE_PRIVATE_DIR --check-model-and-renew-if-needed --confirm-included-only`. This attests to included-only capacity before possible authentication renewal and catalog traffic. The utility cannot inspect billing settings.
4. Review the exact proposal, previous failure and cumulative bounds. Enter alone declines. Only a fresh `RECOVER` challenge within two minutes sends one fixed arithmetic request immediately. No provider output cap is available. It could consume remaining included usage.
5. After loss of a reply use only `recovery-status`. A repeated limit stays paused, a missing receipt stays interrupted and neither allows another send. Report completion and independent request verification separately. Keep credentials, identifiers, challenges and receipts private.

## One-use SDK qualification

This optional check requires the [exact sealed history](inference-architecture.md#sdk-qualification-policy) through the ninth attempt. Use only the original installation with a reviewed private build. Only the owner enters a passphrase or challenge in the local terminal. Never run the review in CI.

1. From the private release directory, run `node qualify-once.mjs sdk-status ABSOLUTE_PRIVATE_DIR` for a local inspection. Expect nine prior records, 6,303,072 retained planning units, zero authorized requests and an unused SDK decision. Stop on missing, conflicting, closed or interrupted state. A pending review must expire before any new review.
2. Independently confirm the same personal account and only one sending installation. Check remaining included plan and application usage, an application limit below 100% and connected-app credit spending off. Review all unknown usage. Stop if anything is uncertain.
3. Only when ready for authentication traffic, run `node qualify-once.mjs sdk-review ABSOLUTE_PRIVATE_DIR --check-model-and-renew-if-needed`. The command may renew the grant and list models. It cannot determine available allowance. Review the previous result, fixed arithmetic prompt, model, destination, expiry and proposed cumulative limits.
4. Press Enter alone to decline. Typing the fresh `SDK` challenge within two minutes sends **one request immediately**. No provider output cap is available. This could consume the remaining included allowance. No retries, tools, project data, paid fallback or automatic follow-up.
5. After a lost reply use `sdk-status` only. A consumed decision stays closed even if no receipt was written. Check `completion_confirmed` for the validated answer and usage, `verified` for additional request correlation, and `provider_failure` for a sanitized SDK error if available. Keep identifiers, digests, the challenge and the full receipt private. Never reset a hold or repeat a request to obtain missing evidence.

## Existing utility

```text
node scripts/auth/atomos-auth.mjs status ABSOLUTE_PRIVATE_DIR
node scripts/auth/atomos-auth.mjs sign-in ABSOLUTE_PRIVATE_DIR --confirm-eligible-auth-only
node scripts/auth/atomos-auth.mjs refresh ABSOLUTE_PRIVATE_DIR --confirm-eligible-auth-only
node scripts/auth/atomos-auth.mjs models ABSOLUTE_PRIVATE_DIR --confirm-eligible-auth-only
node scripts/auth/atomos-auth.mjs sign-out ABSOLUTE_PRIVATE_DIR --confirm-eligible-auth-only
```

These are owner-operated commands, not authorization for an agent to run them. Use only the reviewed existing store; a new host enrollment needs its own review. The absolute canonical Linux directory must already exist, be owned by the user and private (0700). Do not put tokens or passphrases in arguments, environment, screenshots or logs. The utility prompts through systemd-ask-password on an interactive terminal; passphrase length is at least 20 bytes. New vault creation requires confirmation. The browser authorization callback is loopback-only and limited to owner authentication.

Each encrypted profile binds an issued registration to a stable host identity. A missing host can be initialized only in an otherwise empty store; unknown files are preserved and block identity replacement. Read/write ownership, mode, symlink, size and writer-lock checks remain enforced. Do not delete locks or state to retry an ambiguous operation.

Refresh persists unusable pending state before requesting rotation; an uncertain outcome blocks use of old credentials. Sign-out reports whether remote revocation was confirmed; local success alone does not prove remote disconnection. Model catalog visibility is not proof of inference/spending eligibility. Never register another account/host to bypass outstanding usage. There is no credential handoff to the runtime or unattended unlock.

Offline tests cover signed identity, callback/PKCE, refresh/revocation forms, encrypted storage, model catalog, removed-command rejection before vault interaction and preservation of unrecognized state. Tests use synthetic credentials only.

## Offline qualification review

Run `node scripts/auth/qualification-review.mjs preview` to see the fixed [qualification proposal](inference-architecture.md#proposed-qualification-sequence) and SHA-256 digests. No directory, token, model discovery or user text is needed. The command accepts no overrides. Its output identifies the unsupported generation limit on the plan route.

An owner with prior unresolved usage can check the original, idle Linux store with `node scripts/auth/qualification-review.mjs retained ABSOLUTE_PRIVATE_DIR`. Use the original location. Do not copy a profile or create another registration. The checker reads only the three linked reservation markers in the supported format. It checks file safety, common binding and request hashes, ordering, hash links and cumulative charges. It never opens the profile or host record. It reports only counts, retained planning units and fixed status fields. Keep this output private.

A consistent chain does not authenticate the account or prove provider consumption. A missing, busy, unsafe, incomplete or unrecognized chain returns `review_unavailable`. Preserve all records and investigate privately. Never delete a lock or infer a zero balance. Both commands always report zero authorized requests. Exit success means the requested review ran. Neither command writes state, unlocks credentials or grants permission to send.

## Returning account on a new host

Use only after reviewing both installations. Follow the [registration rules](https://developers.openai.com/siwc/token-sharing-open-source/sign-in) for the same account and workspace. Keep one issued client ID and a distinct stable ID per host. This path supports the linked unresolved chain recognized by offline review.

1. On the original machine, use the existing store and an unused absolute file path outside it in a private mode-0700 directory.

   `node scripts/auth/registration.mjs prepare SOURCE_DIR NEW_FILE --confirm-offline-continuity`

   Unlock locally and choose a different, strong destination vault passphrase. The locked check compares all linked records to the original host, client and subject. It refuses pending or unrecognized state. Only the client ID, subject, reservation summary, chain digest and creation time enter the encrypted file. Tokens, email, host ID and original ledger stay on the source.

2. Transfer the file privately over an authenticated channel. Keep mode 0600 under a private directory. On the destination, specify an absent absolute store path under a mode-0700 parent. Use the destination passphrase within 15 minutes.

   `node scripts/auth/registration.mjs accept NEW_DIR PRIVATE_FILE --confirm-offline-continuity`

   Confirm signed-out state with the existing status command. Remove both transfer copies after verification. Never delete the source records. Stop on conflicts or partial installation and inspect privately. Offline transfer does not authenticate a session.

3. For a separately approved returning login, forward loopback port 1455 to the same loopback port on the destination over SSH when browsing remotely. Keep both ends private.

   `node scripts/auth/atomos-auth.mjs sign-in-existing NEW_DIR --confirm-eligible-auth-only`

   Open the emitted local link and select the original account. This command requires the imported profile and never falls back to new registration. Verify active status and plan scope separately. The usage hold survives sign-in, refresh and sign-out. Preserve the source for reconciliation. Do not infer a zero balance, send inference or enroll another account.

## Terminal observation

Use this only after the [plan completion check](#plan-completion-check) is closed with the specific unsupported event described in the [policy](inference-architecture.md#terminal-observation). A closed request cannot be reprocessed from its receipt. This optional procedure would spend **another** request. It leaves all earlier decisions closed.

1. Use the same reviewed private installation procedure and the original encrypted account. Inspect locally with `node qualify-once.mjs evidence-status ABSOLUTE_PRIVATE_DIR`. Stop on conflict, missing evidence or an interrupted or closed decision.
2. Independently confirm the original personal account, only one sending installation, remaining included app and plan usage, app cap below 100% and connected-app credit use off. Review all prior unresolved reservations. If uncertain, stop.
3. For model discovery and renewal if needed, run `node qualify-once.mjs evidence-review ABSOLUTE_PRIVATE_DIR --check-model-and-renew-if-needed`. Review the displayed model, destination, fixed prompt, prior result and new cumulative limits. There is no provider output cap. The request could consume the remaining included allowance.
4. Press Enter alone to decline. Only typing the new `EVIDENCE` challenge within two minutes sends the single request immediately. Keep the challenge, IDs and account details private. No retry, tools, project data, paid fallback or automatic follow-up.
5. Read `terminal_confirmed` for evidence of the fixed digit with consistent identity and usage. Read `completion_confirmed` for full plan decoder acceptance and `verified` for additional HTTP correlation. A terminal observation alone leaves the command exit status unsuccessful, the original diagnostic intact and the entire hold unresolved. Check `evidence-status` locally after a lost reply. Never repeat a send to recover evidence.

## Plan completion check

This is a separate, single-use test of one streamed arithmetic answer on the existing personal ChatGPT plan. It cannot accept custom text, call tools, initiate a project conversation or run unattended. Both earlier stream decisions stay closed. Missing records, other outcomes or conflicting identities block the check. Never erase evidence, register another client or increase a previous limit to run it.

Use the [reviewed private build](#one-use-qualification), including the matching decoder and auth modules. Do not run from an unreviewed checkout or in CI. Only the owner types the passphrase into the local terminal. Keep the encrypted store, prompts, support references and digests private.

1. For an offline inspection run `node qualify-once.mjs plan-status ABSOLUTE_PRIVATE_DIR`. It checks the sealed history locally. An unused check grants zero requests.
2. Review the [policy](inference-architecture.md#plan-completion-policy). Confirm the original personal account, the sole active installation, available included plan and application usage, an application limit below 100% and connected-app credit spending off. Stop if uncertain. Preserve every existing hold.
3. To authorize authentication traffic and model discovery run `node qualify-once.mjs plan-review ABSOLUTE_PRIVATE_DIR --check-model-and-renew-if-needed`. This may rotate an expiring grant once before reading the catalog. A missing model or unconfirmed refresh stops the procedure. No password goes to the web entry. A catalog result cannot establish remaining usage.
4. Review the exact prompt, destination, model, held amounts and limits. Press Enter alone to decline. Typing the fresh `PLAN` challenge authorizes one immediate POST. The response has no provider-side output cap and may use the remaining included allowance. No automatic retry, fallback or further approval is included.
5. Use `plan-status` after a lost reply. A closed or interrupted attempt cannot send again. Respect a pending review and preserve any stale lock for private recovery. Never use a different machine to bypass a blocked state.

| Field | Meaning |
| --- | --- |
| `completion_confirmed` | The selected model returned the expected answer with consistent identity and reported usage inside the planning bounds. |
| `response_id_sha256` | Digest of the response object ID validated across the stream. It does not identify the HTTP request. |
| `verified` | The completion also has the separately required server request reference. This can remain false even with a confirmed answer. |
| `reference_sha256` | Digest from a single valid server request header. A local support ID can never fill it. |
| `supplemental_events` | Combined count of validated keepalives and inert extensions on a decoded plan completion. |
| `usage_status` | Reported counts, an overrun or unknown usage. Missing evidence never refunds a hold. |

Keep any unverified transport or accounting result open for investigation. The browser and worker remain disconnected from this standalone command.

## One-use qualification

This optional procedure can send one real request. It is separate from login and the offline preview. Review the exact source, [request and limits](inference-architecture.md#one-use-policy), release checks and private recovery plan first. Use a trusted, clean Linux terminal with logging and debug injection disabled. From that reviewed source, build `cargo build --locked --offline --release -p atomos-provider --bin qualification-decode`. In a private installation place that executable beside the matching auth modules. Verify the installed files against the reviewed build. Never run this operation in CI.

1. Check `node scripts/auth/qualify-once.mjs status ABSOLUTE_PRIVATE_DIR` against the existing returning store. Status unlocks locally without contacting the provider. A consumed intent permanently closes that operation. A review that expired without intent grants nothing and must be replaced by a fresh review. Never delete state or switch stores to retry.
2. Verify the original ledger, every installation and current aggregate reservations privately. Only this installation may send. Preserve all previous unresolved usage. Stop on other activity, ambiguous installation history or changed bounds. Verify the same personal account, fresh plan grant and listed model using the separately authorized catalog check.
3. In [ChatGPT usage settings](https://help.openai.com/en/articles/20001542-using-your-chatgpt-plan-in-other-apps-and-sites) check that the app is enabled with a weekly limit below 100%, connected-app credit use is off and both the app and overall plan have included usage left. Automatic purchases are a separate control. Keep settings unchanged through the request. These are owner checks. The command cannot read those settings or convert local reservations into a percentage of plan usage. Stop if any check fails.
4. Only for a separately reviewed live test, run `node scripts/auth/qualify-once.mjs review ABSOLUTE_PRIVATE_DIR`. Inspect the exact prompt, destination, limits, expiry and randomly generated X-Client-Request-Id. Keep that ID private for support if needed. Enter cancels. Typing the displayed challenge within two minutes attests to the checks and accepts the proposed one-use policy, including all retained holds. **This sends the request immediately.** Never paste credentials or the challenge into a chat.
5. Keep the result private. If interrupted, inspect status when safe. Preserve the encrypted review, intent, receipt and any stale lock. A consumed intent without a receipt is unresolved even if no answer appeared. Stop on incomplete files or a lock conflict for manual recovery. Never replay, restore older accounting or infer that failure was free. Even a verified result conveys no tool or further request authority.

### Response diagnostics

When available, `provider_failure` records the first SDK failure kind, HTTP status and recognized code and parameter. An unrecognized value becomes `unknown` or null. Never share the raw stream, credentials, challenge or complete receipt. Preserve the unresolved hold on an invalid stream. Inspect [OpenAI recovery guidance](https://developers.openai.com/siwc/token-sharing-open-source/errors-and-recovery) before considering any future request. A subsequent event cannot clear a failure.

A closed `media` result means the HTTP client saw status 200 and rejected the response headers before decoding any events. It cannot confirm an answer or consumption. New receipts use `media_diagnostic` for header rejection and bounded inspection of untyped responses. Each value comes from a fixed set.

| Field | Interpretation |
| --- | --- |
| `http_status` | Always 200 for this result. Other HTTP statuses take a separate path. |
| `content_type` | The fixed streaming request accepts `event_stream` or `absent` for decoding. Empty, repeated or incompatible fields still stop processing. |
| `content_encoding` | Only `absent` or `identity` passes. Separate labels identify multiple codings, gzip, br, deflate, zstd or other values. |
| `request_id` | A single valid reference is `hashed`. Absent, multiple or invalid references have no digest. This check is independent of media acceptance. |
| `inspection` | For an untyped body, `empty`, `oversize`, `incomplete` and `invalid_stream` cannot settle usage. With `decoded`, check the terminal outcome, usage and verification separately. |

For new `invalid_stream` results, `decoder_diagnostic` can distinguish a reader rejection from a decoder timeout, process failure or malformed decoder output. Read the saved result with the status command for that operation. Leave the remaining reviews unused while investigating.

| Field | Interpretation |
| --- | --- |
| `body_hint` | The first 128 bytes suggest SSE, JSON, markup or other data. This hint never selects a different parser. |
| `reason` | A fixed category such as `framing`, `json`, `protocol`, `unsupported`, `missing_terminal`, `usage` or `limit`. A category can cover multiple causes. |
| `stage` and `validated_events` | Last successful stage and number of accepted response events. Process failures omit parser progress. |
| `event_class` and `item_class` | Most recently examined labels, which may describe the preceding event if framing failed before dispatch. Unknown values never echo provider text. |

A single unnamed `data: [DONE]` may follow a validated completion. It cannot replace completion, usage or a server request ID. A rejected stream retains its full reservation. Do not repeat a request to obtain richer diagnostics.

A `matched` answer with reported usage may still have `verified: false` when no valid server reference was returned. A client-generated support ID cannot prove receipt or completion. No previously discarded response body can be recovered.

Use `status` for the original operation, `diagnostic-status` for the media diagnostic and `stream-status` for the stream checks. Never reuse its approval. Prior receipts without these fields cannot reveal the specific rejection. Keep the full unresolved reservation and original records. Never collect raw headers, response bodies or authorization material for troubleshooting.

### Separate media diagnostic

This optional operation sends the same synthetic prompt once more to classify a previously unexplained media rejection. It consumes new plan usage and cannot recover the original response. The original qualification stays closed. Stop if the original records are missing, the intent was interrupted, a reference or diagnostic labels are already available, or the outcome differs.

1. Use the reviewed package and original returning store. Run `node scripts/auth/qualify-once.mjs diagnostic-status ABSOLUTE_PRIVATE_DIR` locally. This unlocks the existing store without contacting a provider. The new operation starts unused with four prior holds totaling 1,053,072 local planning units. The original `status` still describes only the first operation.
2. Independently repeat the identity, installation, model, plan, credit and allowance checks above. Account for every installation and hold. Review the [diagnostic limits](inference-architecture.md#diagnostic-policy) and stop on uncertainty. A release, merge or earlier approval cannot authorize this operation.
3. Only after separate owner review, `node scripts/auth/qualify-once.mjs diagnostic-review ABSOLUTE_PRIVATE_DIR` displays the fixed request and a fresh two-minute challenge. Press Enter alone to decline. **Typing the displayed DIAGNOSE challenge sends one new request immediately.** Do not share the challenge or credentials.
4. Use `diagnostic-status` to inspect the saved outcome. Preserve both journals and the original account records. A lost response or another media failure retains the new reservation. Stop after this attempt regardless of outcome. The diagnostic stays closed.

### Owner-limited stream checks

These optional tests use the same fixed arithmetic request. Only the [specific missing-header history](inference-architecture.md#stream-check-policy) qualifies. Keep the original returning store and all its journals together. Never copy, delete or restore records to gain an attempt.

1. From the reviewed release, run `node scripts/auth/qualify-once.mjs stream-status ABSOLUTE_PRIVATE_DIR`. This local inspection sends nothing. Check the previous result, prior count and retained units. The initial state is `disabled` with limit zero. Leaving it there requires no action.
2. Before each test, independently confirm the same account, eligible grant and model, sole active installation, plan and app allowance, app cap below 100% and app credits off. Review all unresolved usage and the full aggregate reservation. Stop if uncertain. Each send may consume included usage without a per-request output cap.
3. For a separately reviewed test, run `node scripts/auth/qualify-once.mjs stream-review ABSOLUTE_PRIVATE_DIR 1` for a ceiling of one. Use `2` instead of `1` only if willing to permit a later, separately approved review. Inspect the previous result, proposed request, client support ID, limits and expiry. Press Enter alone to decline. **Typing the displayed CHECK challenge sends one request immediately and locks the selected ceiling on first use.** Keep the challenge and support ID private.
4. Check `stream-status` again. The individual receipt closes that attempt. The sequence can show `waiting_expiry` until a declined review expires after two minutes, or `available` if another review is possible. A second test requires the same ceiling of two, a reason to proceed after reviewing the first result, fresh checks and a new challenge. Never repeat a request simply to recover a missing reference.
5. Stop on `closed`, `interrupted`, missing evidence or any conflict. Preserve the full store for private review. No status, merge, prior challenge or unused capacity authorizes a send.

## One browser message

Use the original installation, the [SDK setup](#sdk-setup-for-qualification) and a trusted sibling `atomos-projects` built with `browser-plan`. The owner controls this release and the absolute private catalog path. Never accept an executable, directory or project argument from the page. Use a disposable project and check its identity against the configured entry. No review is available without a closed, confirmed [end-to-end result](#end-to-end-qualification) with the expected SDK observation and reported usage.

1. [Prepare a sample](offline-chat.md#one-reviewed-message). In a private interactive terminal run `node qualify-once.mjs browser-status ACCOUNT_DIR CATALOG_DIR PROJECT_ID`. Status checks local history only. Verify the prepared text, model, exact body, unchanged prior holds and proposed maximum. Keep the preview private.
2. Separately confirm the same personal plan, available included capacity in every applicable window and the app, app limit below 100%, app credit spending off, and only one sending installation. The provider offers no output cap on this route. Stop if any condition is uncertain.
3. Only when ready for account access, run `node qualify-once.mjs browser-review ACCOUNT_DIR CATALOG_DIR PROJECT_ID --check-model-and-renew-if-needed --confirm-included-only`. This may refresh the grant and check model listing. Read the exact message and limits before deciding. Press Enter to decline. Only the fresh terminal challenge can approve one request. A declined review must expire before a fresh review.
4. Check local status and **Latest**. A closed answer with reported usage confirms the provider exchange. It cannot verify the content. If the terminal closes, usage is unavailable or the project and receipt disagree, stop and preserve both stores. There is no automatic retry, paid fallback or second message. Keep private receipts, identifiers and challenges out of shared reports.

## Project chat session

Use the same protected installation, account and catalog as [one browser message](#one-browser-message). Keep the matching `atomos-projects` binary with feature `chat-session` beside the owner utility. Use an absolute catalog path and the configured project ID. Disable core dumps. For the terminal workflow, keep the prompt private. Never put the secret in arguments, environment variables or chat. The optional [browser service](#browser-session-service) provides a dedicated unlock form.

1. Run `node chat-session.mjs status ACCOUNT_DIR CATALOG_DIR PROJECT_ID`. This checks the closed chain and local project without network access. Compare prior calls and retained units to the previous receipt. A fresh installation of this feature starts with unused session history and a closed project session. Status grants zero requests.
2. Verify the same personal account, available included usage in every window and for the app, app limit below 100%, app credits off, one sending installation and unchanged prior holds. These are owner checks. Stop if uncertain.
3. Run `node chat-session.mjs start ACCOUNT_DIR CATALOG_DIR PROJECT_ID --confirm-included-only 2` for a two-message check. The optional final count accepts 1 through 32 and defaults to 32. Review the project, limits, destination and disclosure. Accept once within two minutes or press Enter to decline. No prompt leaves until an explicit [browser send](offline-chat.md#live-chat-session). The utility can renew access and check the model before sending. There is no provider output cap on this route.
4. Keep the terminal open. Access ends on stop, exhaustion, error or four hours from review. Stop before changing account settings. Known usage denial ends the session and retains the reservation. Recheck included capacity and make a new decision to continue. Ambiguous delivery blocks further use. Do not resend, delete a journal, restore an old store or try another account.

In the browser workspace the owner reviews one project for up to four hours. The session can use the remaining journal space without choosing a message count. The review binds that mode and the worst-case aggregate to the approval. A capacity pause, full journal, unknown outcome or Stop ends sending. Single-request planning and implementation reviews stay separate.

Compare status after closing. Each completed turn should add one call and its reported usage. Earlier unknown usage remains unresolved. The journal allows at most 256 session attempts across grants. Further use needs a separate review of retention and accounting.

## Browser session service

The browser option keeps the same required project and prior account history. It never provisions an account or reopens a one-use decision.

- Build the entry with `browser-session` and use `--browser-chat ORIGIN ADDRESS PREFIX OWNER IPC_DIRECTORY PROJECT_ID`. The existing offline and owner-only modes never enable this route. Keep the normal private catalog bridge and `chat-session` project binary.
- Use a private, administrator-controlled IPC directory. The supervisor must own the directory and supply one Unix stream listener named `session.sock`, mode 0600, owned by the dedicated service user. Use socket activation with `Accept=no`, one inherited descriptor and a bounded backlog. The web process can connect but cannot replace the socket. No TCP broker listener.
- Run `node browser-session.mjs ACCOUNT_DIR CATALOG_DIR PROJECT_ID` as the unprivileged owner from the trusted release with the original SDK, decoder and sibling project binary. Use absolute directories and the fixed project. Provide the supervisor socket activation environment and access to the Unix socket table. Use a clean environment, private file creation, no core dumps, no incoming network listener and no request logging. Grant the broker access to the account, catalog and approved provider network. Keep those privileges separate from HTTPS and the offline queue.
- Stop the private service before any upgrade and reconcile outstanding delivery. Preserve all journals, catalog and witness. Rollback must not restore old usage or expose a new listener. Keep the terminal utility for private recovery.

The HTTPS process relays the passphrase in memory. The broker checks the history in a disposable worker and returns only an opaque decision digest, counts and deadline. A fresh review is tied to one authenticated login and browser attempt. The session becomes available to authenticated owner tabs for that project only after approval. Service shutdown cannot resume the grant.

In a multi-project workspace, [server vault unlock](server-vault.md) can supply the passphrase inside the disposable worker. Keep the default manual workflow unless the dedicated server configuration has been verified.

## Workspace sessions

Use the [workspace operator contract](project-workspace.md#operator-contract) for several projects. The login, review and spending checks still apply. A workspace review explicitly includes recent same-project context across sessions. The original single-project mode limits context to its current session.
