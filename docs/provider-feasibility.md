# Offline provider feasibility

**Keep live inference disabled.** The [project replay](project-provider.md) exercises attribution, pauses and recovery in local history using synthetic events. No reviewed route establishes both the remaining application allowance and safe unattended resumption. Do not show a fabricated percentage or reset countdown.

This evaluation covers the [provider proposal](../openspec/changes/design-project-conversation/specs/provider-access/spec.md). It uses public documentation, source inspection and an [offline experiment](../scripts/test-provider-access.py). It does not sign in, query usage, start Codex or send a prompt. Existing account records, holds, approval limits and recovery procedures stay independent.

## Which adapter fits?

| Candidate | Useful properties | Limit and decision |
| --- | --- | --- |
| OpenAI Responses with the owner's eligible ChatGPT plan | AtomOS chooses the exact context, owns the conversation and can withhold tools. One HTTP exchange is easier to account for than an agent turn. | First candidate for a text-only integration. Validate streaming, admission, settlement and availability before enabling. The current decoder is a fixed qualification fixture. |
| Codex app-server with the same plan route | Structured agent events, thread recovery and interruption. | Retain as a candidate for coding assistance. Require evidence for every downstream call, local tool boundary, retry and separate copy of history before granting access. |
| Deterministic substitute | Predictable answers, no credentials or remote dependency. | Prototype and contract checks only. Label simulated output. Never silently replace an unavailable provider. |

The provider is a replaceable source of suggestions. AtomOS owns the one project conversation, selected knowledge, task state and verification. A provider turn can succeed while a project task remains unverified.

## Supported by documentation

- **Plan access.** Check the selected registration, account, workspace, host binding, granted plan scope and eligible model. [Sign in with ChatGPT](https://developers.openai.com/siwc/token-sharing-open-source) grants no access to earlier ChatGPT conversations. The [account catalog](https://developers.openai.com/siwc/token-sharing-open-source/models-and-inference) informs selection. It cannot prove that a turn will succeed.
- **Direct HTTP.** Send a bounded authorized input array to the documented Responses endpoint with streaming enabled and storage disabled. Supply needed context locally. The [preview restrictions](https://developers.openai.com/siwc/token-sharing-open-source/preview-limitations) exclude HTTP continuation via `previous_response_id` and request fields including `max_output_tokens` and `background`. Local byte or time limits do not cap provider generation or charges.
- **Codex.** The [plan configuration](https://developers.openai.com/siwc/token-sharing-open-source/codex-app-server) uses an application-managed OAuth token and a private standard input/output channel. Initialize, start or resume a thread, then start a turn. A refreshed token requires a new child process in this configuration. Bind the handle to the project and account. Rebuild from allowed records if it is lost. If the previous send is uncertain, reconcile it before any further request.
- **Progress and cancellation.** The [app-server protocol](https://learn.chatgpt.com/docs/app-server) separates message deltas, usage notifications, interruptions and terminal turn states. An interrupt acknowledgement alone cannot confirm an interrupted turn. Suppress late effects after cancellation regardless of the final message. A completed turn alone cannot settle usage.

## Limits that matter

[App limits](https://help.openai.com/en/articles/20001542-using-your-chatgpt-plan-in-other-apps-and-sites) restrict shared usage. They do not reserve capacity. [Account and session guidance](https://developers.openai.com/siwc/token-sharing-open-source/profiles-and-sessions) directs owners to the usage settings. Neither a credit balance nor a local token total establishes remaining included usage.

The general Codex protocol exposes `account/rateLimits/read`. Its applicability depends on authentication. In the reviewed source, a [thread-scoped read](https://github.com/openai/codex/blob/5bf4ab4919cd25b26bf4a32c4793870841751bfe/codex-rs/app-server/src/request_processors/account_processor.rs#L1215-L1264) without a provider usage URL rejects providers outside the [first-party authentication path](https://github.com/openai/codex/blob/5bf4ab4919cd25b26bf4a32c4793870841751bfe/codex-rs/model-provider/src/provider.rs#L440-L446). The documented plan example supplies an environment key, disables built-in OpenAI authentication and provides no usage URL. That combination fails this check. An unscoped result from a separate Codex login cannot establish headroom for the selected application. This is a version-specific source finding, not a live account result.

Treat automatic restart as conditional. A production availability signal must be trusted, fresh, bound to the applicable account and application, and cover every exhausted window and owner ceiling. It must permit a bounded call without credit spending. No such combined signal was established here. Never send a test prompt to check capacity, silently select another account, purchase credits or consume a reset.

## What the owner sees

Use the structured status and code together on the [direct plan route](https://developers.openai.com/siwc/token-sharing-open-source/errors-and-recovery). Do not parse error prose. The states below are proposed presentation and policy, separate from the deployed task schema.

| Observation | Message and behavior |
| --- | --- |
| Confirmed plan or app limit (HTTP 429 or a streamed error with `subscription_sharing_usage_limit_exceeded`) or a Codex usage-limit failure | **Paused for usage.** Save the pending step. Release execution capacity and pause affected calls across projects. If scope is ambiguous, cover the shared account. Show the usage settings and a recheck action. |
| No trustworthy reset or a timer fires | **Waiting for confirmation.** Keep local search and independent approved work available. Only a supported non-inference check can establish renewed capacity. An owner can request a recheck without overriding the limit. |
| Usage check unavailable (503 with `subscription_sharing_usage_unavailable`) | **Usage unavailable.** Keep credentials. Back off before a bounded status recheck. Never classify a generic 429 as proof of plan exhaustion. |
| Invalid identity, revoked access or policy denial | **Access needs attention.** Block inference for that binding. Distinguish terminal refresh failure from transient failure. Require reauthorization after confirmed revocation. Do not loop or change billing. |
| Unsupported capability | **Feature unavailable.** Reject the operation. No silent tool, provider or model substitution. |
| Connection lost after possible dispatch, incomplete stream or missing settlement | **Result uncertain.** Preserve the attempt and hold. A limit notice by itself never proves zero usage. Do not repeat a possible effect. |
| Fresh capacity and reconciled state | Resume only an eligible, still-authorized task at the first safe unfinished step. Revalidate policy, project, account, bounds, cancellation and previous effects. A cancelled task stays cancelled. |

## Independent checks and limits of the experiment

Use the [offline commands](resource-budget.md#provider-access-experiment). Evidence stays private.

| Probe | Independent expectation | Still unverified |
| --- | --- | --- |
| Direct replay | The existing Rust decoder must match the fixed arithmetic answer and exact fixture counts. A missing final event separator and inconsistent usage must fail. | Real stream variants, model eligibility and end-to-end billing. |
| Codex projection | Accept the expected text only for the matching thread, turn and completed status. Reject partial, interrupted, extra, foreign, approval and retry events. | A real child process, RPC schema compatibility, retry prevention, tool confinement and retained thread deletion. |
| Replacement and local access | After losing a handle, send only one authorized synthetic message. Require a matching destination grant to switch. Preserve actor order across reopen. Local records remain searchable with no adapter. | Production context selection, deletion and multi-device history. |
| Shared pause | Two SQLite connections observe one active admission. Old, expired, foreign or missing capacity evidence cannot authorize work. A new synthetic permit and separate settlement allow one safe continuation. | Real availability reporting, clock protection, concurrent load and distribution across installations. |
| Cancellation and recovery | Reopening after possible dispatch retains a hold. Late completion cannot deliver after cancellation. Recovered capacity cannot revive cancelled work. | Integration with the real worker and reconciliation of a live provider attempt. |

The experiment models a single account, one task per project and abstract one-use permits. It supplies settlement independently of the model reply. Its test database never opens an owner store. The existing [attempt simulator](inference-architecture.md#offline-task-attempts) tests durable accounting separately. None of these checks grants access or changes the qualification journals.

## Before a live integration

1. Confirm client eligibility, token renewal and the owner-configured spending boundary independently. Require conservative per-call and aggregate bounds. If these cannot be enforced, keep the route off.
2. Prove that retries, subprocesses, local tools, network destinations, credential exposure and retained history stay inside policy. Reject any route that can bypass the executor or dispatch unseen calls.
3. Bind provider references and reported usage to durable attempts. Demonstrate reconciliation after disconnect and cancellation with no duplicated effect. Preserve all prior unresolved usage.
4. Obtain a separate owner decision for any live qualification. Keep unattended resumption unavailable until a reliable non-inference capacity check is established.
