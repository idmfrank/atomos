# AtomOS current engineering state

**Next deliverable is task identity and policy (Step 5).** The [roadmap](docs/agent-roadmap.md) defines the order of work. The [MVP contract](docs/mvp-contract.md) defines the broader release criteria.

## Progress

| Capability | Status | What remains |
| --- | --- | --- |
| Durable task runtime | Implemented | Preserve queue, cancellation and restart limits as proposals are added. |
| Authenticated LAN browser | Implemented for synthetic and opt-in local tasks | Exercise the report flow with disposable PAM and Chromium during release qualification. |
| Scoped local execution | Implemented for explicit actions and the sample report command | Attribute proposals and policy decisions to the task agent. |
| Identity and policy | Owner authentication, task identity and workspace restrictions exist | Bind a task-specific agent identity and audit each allowed and denied proposal. |
| Reasoning and accounting | Offline text replay, extended outcomes, admission and settlement exist | Add structured mock proposals, fault handling and separately authorized provider qualification. |
| Graph memory | Scoped storage, retrieval, revision and recovery exist | Add bounded learning, correction and retention across derived records. |
| Service administration | Deferred | Require a concrete task and independent disposable-service evidence before integration. |

## Implemented scope

The [durable local worker](docs/durable-local-tasks.md) binds a typed request, label and idempotency key to a workspace, executable digest, policy and limits. A pinned, isolated child runs after durable acceptance and intent. A successful receipt precedes independent read-only verification. Duplicate or ambiguous work cannot silently repeat. Cancel and interrupted results can retain uncertain effects.

Synthetic and local stores have separate policies. Explicitly initialize local mode. Preserve older stores, graph revisions, account identity and unresolved usage. Existing CLI and strict replay behavior remain compatibility requirements. Tool and web builds use Rust 1.95. Separately tested core and task compiler floors are 1.75 and 1.77.

[Sample report status](docs/durable-local-tasks.md#sample-report-command) accepts a small vocabulary in local mode. The worker verifies the registered sample, stores the result and identifies the local route with zero model calls. Ambiguous requests fail before dispatch. A failed sample export is a valid finding. General planning remains unavailable.

## Candidate validation

The engineering baseline at [92192169aff76c925884549a3482b77d3453e400](https://github.com/idmfrank/atomos/commit/92192169aff76c925884549a3482b77d3453e400) passed the [routine workflow](https://github.com/idmfrank/atomos/actions/runs/49062130813). The report change adds isolated browser API tests in `scripts/test-local-tasks.sh` and browser state tests in `scripts/test-web.sh`. See the candidate PR for exact results.

The verified runtime baseline is [a6c964d17fb5db266c36b0e9ae8c5e0eae380f37](https://github.com/idmfrank/atomos/commit/a6c964d17fb5db266c36b0e9ae8c5e0eae380f37). Its [hosted offline job](https://github.com/idmfrank/atomos/actions/runs/46224829260/job/141227411069) passed, including the workspace lease regression, isolated tools, task recovery, browser and PAM journeys, replay, accounting and compiler checks. Twenty hosted verified file-task completions recorded zero errors, p50 15.47 ms and p95 16.82 ms. Compare equivalent fixtures only.

Release qualification of the report journey, structured model proposals and live qualification are pending. A quick PR check cannot establish release readiness. Record exact candidate checks and benchmark comparisons in the reviewed PR. Keep real installation and performance evidence private.

## Operations and remaining gates

Use [the release procedure](docs/resource-budget.md#offline-checks) and [web recovery guidance](docs/lan-web.md#configuration-and-operations). Preserve SSH, enforce owner-only scopes, keep inference off by default and require human review before a runtime merge or deployment. The full A01–A13 acceptance suite remains open.
