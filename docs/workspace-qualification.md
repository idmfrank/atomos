# Workspace qualification

**Release on hold.** The [controlled project journey](integrated-qualification.md#reproduce-the-controlled-trial), the [owner page](linux-cli-deployment.md#owner-page-trial) and the [project worker](project-execution.md) have separate entry points. The [offline chat fixture](offline-chat.md) exercises one Git conversation and simulated replies over loopback with synthetic credentials. A successful login does not establish that a browser can submit a project task or obtain a model response.

## First run

1. Freeze reference builds from the reviewed baseline. Run the [project journey](resource-budget.md#draft-and-recovery-checks) in a disposable workspace. Compare the recovered decision, open items, evidence and signed reads to the fixture's independent expectations. Save the exact tree and measurements privately.
2. Run the [entry and PAM checks](resource-budget.md#https-entry-checks) and [isolated restart rehearsal](resource-budget.md#service-isolation-checks). Verify that the owner page requires explicit configuration and rejects project routes. Record the worker identity independently of the entry.
3. In an operator-controlled, temporary LAN trial, verify the hostname and certificate from a separate device, OS login, denial before login and after logout, and loss of access on shutdown. Keep the worker, SSH and existing policies intact. Separate browser logout from last OS logout and reboot.
4. Check the [provider boundary](#provider-boundary) independently. Hold any unproven route. Complete the remaining [workspace release checks](workspace-release.md#release-checks) before promotion.

## Evidence still required

These checks supplement the full [acceptance criteria](mvp-contract.md#acceptance-gates). Keep unavailable evidence marked unknown. Never promote a release by counting passing fixtures alone.

| Gate | Independent evidence needed on the release candidate |
| --- | --- |
| A01 | Recover the same verified task across authenticated clients, disconnect and reboot. |
| A02 | Run the full useful-work corpus and record owner effort and incorrect outcomes. |
| A03 | Confirm bound repository access and rejection of substituted paths under the deployed identity. |
| A04 | Trace destinations and child processes. Show no unapproved external effect. |
| A05 | Exercise conflicting keys, retries, capacity and reconnect through the actual interface. |
| A06 | Inject interruption at each effect boundary. Reconcile uncertain work and verify rollback. |
| A07 | Measure cancellation under load and verify that later events cannot revive work. |
| A08 | Check evidence, corrections and scope independently of model output. |
| A09 | Recheck deletion, retention and restore against indexes and backups. |
| A10 | Recover a scheduled occurrence under system supervision beyond the last login. |
| A11 | Verify OS identity, session expiry, revocation, LAN denial and project isolation on the deployed path. |
| A12 | Complete the 24-hour resource and recovery run with measured limits and error counts. |
| A13 | Distinguish local, simulated and provider results. Reconcile all attempts and prove zero paid fallback. |

## Provider boundary

The Linux account authenticates the local owner. The independent [account utility](owner-auth.md#existing-utility) can check a saved ChatGPT plan grant. The owner may inspect the existing registration and use the model catalog without a model call. Never supply vault credentials to the browser. TLS connectivity, an eligible model and an active subscription alone cannot demonstrate inference.

The [offline SDK checks](resource-budget.md#provider-access-experiment) use synthetic data and provide no evidence of live entitlement or capacity. The SDK fixture checks final response assembly with a synthetic extension. Missing item evidence, SDK exceptions and verifier faults must withhold the answer. A [stage code](owner-auth.md#plan-response-diagnostics) describes the local check that rejected a stream. Compare original SDK events with and without nested metadata. Check that direct conflicts are rejected and metadata cannot supply missing text or usage. Confirm a [diagnostic match](owner-auth.md#sdk-observation) can coexist with withheld usage after local rejection. Earlier metadata rejection codes cannot identify the rejected event or field. Live compatibility remains unknown. A [separately reviewed plan check](owner-auth.md#plan-completion-check) can demonstrate a single synthetic completion. Record whether the server supplied a request reference independently. A [terminal observation](owner-auth.md#terminal-observation) alone does not pass the stream gate. The [one-use SDK qualification](owner-auth.md#one-use-sdk-qualification) independently checks one fixed response with the prior holds preserved. The separate [usage recovery review](owner-auth.md#usage-recovery-qualification) also requires owner confirmation of available included usage. The [native answer check](owner-auth.md#native-answer-qualification) uses the SDK event path after a separate offline preview and fresh approval. The [final response check](owner-auth.md#final-response-qualification) is a separate one-use decision after an exact undiagnosed native rejection. The [metadata compatibility check](owner-auth.md#metadata-compatibility-qualification) adds an independent preview and owner decision only after the exact generic metadata rejection. The [snapshot check](owner-auth.md#snapshot-qualification) requires the exact closed field rejection before an independent owner decision. The [diagnostic qualification](owner-auth.md#sdk-diagnostic-qualification) requires the exact snapshot payload rejection and one fresh approval. Compare SDK output classification and verification on the same response. The [end-to-end check](owner-auth.md#end-to-end-qualification) tests one fixed request after the paired diagnostic result. Require a recovered receipt and report missing HTTP correlation separately from answer and usage confirmation. None of these checks qualifies arbitrary project disclosure, automatic resumption or concurrent live admission.

The [plan route](https://developers.openai.com/siwc/token-sharing-open-source/models-and-inference) requires an authorized Responses request. The [preview limitations](https://developers.openai.com/siwc/token-sharing-open-source/preview-limitations) exclude a request-level output cap. Preserve consumed attempts, prior usage uncertainty and spending controls. Require [separate qualification](provider-feasibility.md#before-a-live-integration) for any live send. The [project adapter](project-provider.md) still uses replay. Do not connect an account token to the page or silently substitute an API key.
