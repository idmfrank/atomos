# AtomOS current engineering state

**Next deliverable is offline release qualification and rollback (Step 8).** The [roadmap](docs/agent-roadmap.md) defines the order of work. The [MVP contract](docs/mvp-contract.md) defines the broader release criteria.

## Progress

| Capability | Status | What remains |
| --- | --- | --- |
| Durable task runtime | Implemented | Preserve queue, cancellation and restart limits as proposals are added. |
| Authenticated LAN browser | Implemented for synthetic and opt-in local tasks | Exercise direct and mock report flows with disposable PAM and Chromium during release qualification. |
| Scoped local execution | Implemented for explicit actions and the sample report command | Preserve the single-dispatch limit through interruption and recovery. |
| Identity and policy | Report tasks bind the owner, agent, capability, limits and decision | Verify both report routes after promotion and restart. |
| Reasoning and accounting | Scripted proposals, replay and task-bound synthetic accounting exist | Require approved identity, pricing, transport and usage evidence before any live qualification. |
| Graph memory | Scoped storage, retrieval, revision and recovery exist | Add bounded learning, correction and retention across derived records. |
| Service administration | Deferred | Require a concrete task and independent disposable-service evidence before integration. |

## Implemented scope

The [durable local worker](docs/durable-local-tasks.md) binds a typed request, label and idempotency key to a workspace, executable digest, policy and limits. A pinned, isolated child runs after durable acceptance and intent. A successful receipt precedes independent read-only verification. Duplicate or ambiguous work cannot silently repeat. Cancel and interrupted results can retain uncertain effects.

Synthetic and local stores have separate policies. Explicitly initialize local mode. Preserve older stores, graph revisions, account identity and unresolved usage. Existing CLI and strict replay behavior remain compatibility requirements. Tool and web builds use Rust 1.95. Separately tested core and task compiler floors are 1.75 and 1.77.

[Sample report status](docs/durable-local-tasks.md#sample-report-command) accepts a small vocabulary in local mode. The worker verifies the registered sample, stores the result and identifies the local route with zero model calls. Ambiguous requests fail before dispatch. A failed sample export is a valid finding. [Report decisions](docs/durable-local-tasks.md#report-identity-and-policy) retain the same task-specific agent ID across retries and restarts. This policy covers the fixed report command only. General planning remains unavailable.

[Scripted report proposals](docs/inference-architecture.md#scripted-report-proposals) use the same worker and report policy. The allowed scenario displays verified evidence separately from a simulated explanation. The substitution scenario records a denial without dispatch. No provider credentials, transport or spending are involved.

[Offline task attempts](docs/inference-architecture.md#offline-task-attempts) exercise call and cost reservations, simulated send, settlement and one-time delivery. Unknown usage survives cancellation and restart. The accounting fixture creates its own capped store and leaves existing worker, replay and account data unchanged. It has no browser or provider transport.

## Candidate validation

The [merged scripted report baseline](https://github.com/idmfrank/atomos/commit/f0e62c86d42babd374c95ff57bbb1bd507d6fe72) passed the [main publication check](https://github.com/idmfrank/atomos/actions/runs/49177204570). Its tree passed the [PR workspace tests](https://github.com/idmfrank/atomos/actions/runs/49177042501). The candidate adds offline task accounting and failure tests. See the PR for results.

The verified runtime baseline is [a6c964d17fb5db266c36b0e9ae8c5e0eae380f37](https://github.com/idmfrank/atomos/commit/a6c964d17fb5db266c36b0e9ae8c5e0eae380f37). Its [hosted offline job](https://github.com/idmfrank/atomos/actions/runs/46224829260/job/141227411069) passed, including the workspace lease regression, isolated tools, task recovery, browser and PAM journeys, replay, accounting and compiler checks. Twenty hosted verified file-task completions recorded zero errors, p50 15.47 ms and p95 16.82 ms. Compare equivalent fixtures only.

The direct and scripted report journeys still require release qualification. Live qualification needs separate authorization. A quick PR check cannot establish release readiness. Record exact candidate checks and benchmark comparisons in the reviewed PR. Keep real installation and performance evidence private.

## Operations and remaining gates

Use [the release procedure](docs/resource-budget.md#offline-checks) and [web recovery guidance](docs/lan-web.md#configuration-and-operations). Preserve SSH, enforce owner-only scopes, keep inference off by default and require human review before a runtime merge or deployment. The full A01–A13 acceptance suite remains open.
