# AtomOS current engineering state

**The fixed sample read remains the only active registry operation.** [Shortfall replay and correction](docs/durable-local-tasks.md#shortfall-source-review) are offline exercises with no dispatch path. Direct and scripted requests share the registered policy and limits. Step 9d reports bounded stream rejection details and recognizes a final transport marker. Live verification remains unproven. The [roadmap](docs/agent-roadmap.md) defines the order of work. The [MVP contract](docs/mvp-contract.md) defines the broader release criteria.

## Progress

| Capability | Status | What remains |
| --- | --- | --- |
| Durable task runtime | Implemented | Preserve queue, cancellation and restart limits as proposals are added. |
| Authenticated LAN browser | Implemented for synthetic and opt-in local tasks | Run isolated login and Chromium checks when deploying changes to this path. |
| Scoped local execution | Implemented for explicit actions and the sample report command | Preserve the single-dispatch limit through interruption and recovery. |
| Identity and policy | Report tasks bind the owner, agent, capability, limits and decision | Keep restart and post-promotion checks in the release procedure. |
| Reasoning and accounting | Scripted proposals, replay, synthetic accounting and an [owner-only qualification path](docs/owner-auth.md#one-use-qualification) exist | Require approved identity, pricing, transport and usage evidence before any live qualification. |
| Graph memory | Scoped storage, retrieval, revision and recovery exist | Add bounded learning, correction and retention across derived records. |
| Service administration | Deferred | Require a concrete task and independent disposable-service evidence before integration. |

## Implemented scope

The [durable local worker](docs/durable-local-tasks.md) binds a typed request, label and idempotency key to a workspace, executable digest, policy and limits. A pinned, isolated child runs after durable acceptance and intent. A successful receipt precedes independent read-only verification. Duplicate or ambiguous work cannot silently repeat. Cancel and interrupted results can retain uncertain effects.

Synthetic and local stores have separate policies. Explicitly initialize local mode. Preserve older stores, graph revisions, account identity and unresolved usage. Existing CLI and strict replay behavior remain compatibility requirements. Tool, web and provider builds use Rust 1.95. Separately tested core and task compiler floors are 1.75 and 1.77.

[Sample report status](docs/durable-local-tasks.md#sample-report-command) accepts a small vocabulary in local mode. The worker verifies the registered sample, stores the result and identifies the local route with zero model calls. Ambiguous requests fail before dispatch. A failed sample export is a valid finding. [Report decisions](docs/durable-local-tasks.md#report-identity-and-policy) retain the same task-specific agent ID across retries and restarts. This policy covers the fixed report command only. General planning remains unavailable.

[Scripted report proposals](docs/inference-architecture.md#scripted-report-proposals) use the same worker and report policy. The allowed scenario displays verified evidence separately from a simulated explanation. The substitution scenario records a denial without dispatch. No provider credentials, transport or spending are involved.

[Offline task attempts](docs/inference-architecture.md#offline-task-attempts) exercise call and cost reservations, simulated send, settlement and one-time delivery. Unknown usage survives cancellation and restart. The accounting fixture creates its own capped store and leaves existing worker, replay and account data unchanged. It has no browser or provider transport.

## Candidate validation

The [merged observation example](https://github.com/idmfrank/atomos/commit/d9ee1e64c7d2664d7e57df0d3b2d5b6b91e2b2b0) is the baseline for source review. Focused offline example and registry tests passed. Both original replays reproduced their scores byte for byte. A separate 40-case synthetic replay exposed limited wording coverage. Interactive checks covered double counting, missing values, stale edits, conflicting totals and extra actions. Keep language routing disabled. No hosted deployment checks, external inference or service changes were needed.

The observation example builds on the [verified shortfall calculation](https://github.com/idmfrank/atomos/commit/94dfacca50ff84783c7356dd440543e3f147eeaa). Focused offline registry and scorer tests passed. Both replay formats were checked with 40 synthetic cases each, including refusal of mismatched or incomplete replay sets. The primary replay reproduced its original scores. No language route is qualified. The standard local worker excludes the example. No hosted deployment check, external inference or service change was involved.

The offline `count.shortfall@1` candidate builds on [the merged report registry](https://github.com/idmfrank/atomos/commit/de0fbfa27eadedee85662e9bb82e2dc501741572). The focused registry tests and synthetic example passed for partial and full recovery, uncertain overlap, inconsistent totals and compound-action refusal. The normal local worker build excludes the example. The local task, browser and isolation fixtures passed with `bash scripts/test-local-tasks.sh`. No hosted checks, model calls or deployment were performed.

The [report registry](docs/durable-local-tasks.md#report-identity-and-policy) was compared offline with the policy at [9cb3c1a](https://github.com/idmfrank/atomos/commit/9cb3c1aa91c8146fc6dfde59d09789e66481698e) using identical synthetic task, scope and nonce inputs. Stored bindings matched for 21 direct and scripted cases. After integration, `bash scripts/test-local-tasks.sh` passed the focused worker, browser and process isolation fixtures. This change adds no provider access or new action. No hosted deployment check or live inference was run.

The [stream decoder baseline](https://github.com/idmfrank/atomos/commit/83678ac7028e40a3d54054cf441701cf7d25bdcb) passed the isolated deployment fixtures in the [hosted run](https://github.com/idmfrank/atomos/actions/runs/49326954805/job/151789402969). The overall run timed out during authentication testing. The interrupted suite and remaining checks passed separately on the same revision. Keep private evidence outside the repository.

[Validation](docs/resource-budget.md#offline-checks) now runs in the approved development checkout. GitHub Actions is manual and limited to isolated deployment checks for web login and tool privileges. Routine changes need no hosted run. A workflow change alone does not establish that a hosted deployment check has run.

The [provider test peer](crates/atomos-provider/src/tests.rs) verifies the exact preview body digest, TLS identity and streamed outcomes against a disposable ledger. The adapter accepts an in-memory stream and a test certificate. It has no network dialer, vault access or browser entry point. It can verify the fixed answer only after successful settlement and a committed delivery. Keep external authorization and accounting independent of test results.

The preview identifies a [plan route constraint](docs/inference-architecture.md#proposed-qualification-sequence). A per-request output token limit is unsupported. Local byte and time limits cannot guarantee a provider generation ceiling. The optional read-only inspection checks linked reservation records without opening credentials. Neither operation establishes the account, settles usage, registers a host, grants a request or changes the running service. [Account continuity](docs/owner-auth.md#returning-account-on-a-new-host) checks the unlocked identity against the original chain. A separate destination starts signed out with a distinct host ID and the outstanding reservation summary. Fresh returning authentication must verify the same client and subject. Offline tests cannot establish actual provider access. The separate [one-use command](docs/owner-auth.md#one-use-qualification) records encrypted approval intent before a fixed POST and requires a complete validated stream, reference and persisted usage before reporting success. Plan settings, remaining allowance and cross-installation accounting need independent owner review. No runtime or browser credentials are enabled. Keep real installation, account and recovery evidence private.

## Operations and remaining gates

Use [the release procedure](docs/resource-budget.md#offline-checks) and [web recovery guidance](docs/lan-web.md#configuration-and-operations). Preserve SSH, enforce owner-only scopes, keep inference off by default and require human review before a runtime merge or deployment. The full A01–A13 acceptance suite remains open.
