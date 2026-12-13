# AtomOS current engineering state

**Next deliverable is scripted reasoning proposals (Step 6).** The [roadmap](docs/agent-roadmap.md) defines the order of work. The [MVP contract](docs/mvp-contract.md) defines the broader release criteria.

## Progress

| Capability | Status | What remains |
| --- | --- | --- |
| Durable task runtime | Implemented | Preserve queue, cancellation and restart limits as proposals are added. |
| Authenticated LAN browser | Implemented for synthetic and opt-in local tasks | Exercise the report flow with disposable PAM and Chromium during release qualification. |
| Scoped local execution | Implemented for explicit actions and the sample report command | Keep the same limits when the proposal comes from a mock provider. |
| Identity and policy | Report tasks bind the owner, agent, capability, limits and decision | Distinguish scripted proposals from direct owner commands. |
| Reasoning and accounting | Offline text replay, extended outcomes, admission and settlement exist | Add structured mock proposals, fault handling and separately authorized provider qualification. |
| Graph memory | Scoped storage, retrieval, revision and recovery exist | Add bounded learning, correction and retention across derived records. |
| Service administration | Deferred | Require a concrete task and independent disposable-service evidence before integration. |

## Implemented scope

The [durable local worker](docs/durable-local-tasks.md) binds a typed request, label and idempotency key to a workspace, executable digest, policy and limits. A pinned, isolated child runs after durable acceptance and intent. A successful receipt precedes independent read-only verification. Duplicate or ambiguous work cannot silently repeat. Cancel and interrupted results can retain uncertain effects.

Synthetic and local stores have separate policies. Explicitly initialize local mode. Preserve older stores, graph revisions, account identity and unresolved usage. Existing CLI and strict replay behavior remain compatibility requirements. Tool and web builds use Rust 1.95. Separately tested core and task compiler floors are 1.75 and 1.77.

[Sample report status](docs/durable-local-tasks.md#sample-report-command) accepts a small vocabulary in local mode. The worker verifies the registered sample, stores the result and identifies the local route with zero model calls. Ambiguous requests fail before dispatch. A failed sample export is a valid finding. [Report decisions](docs/durable-local-tasks.md#report-identity-and-policy) retain the same task-specific agent ID across retries and restarts. This policy covers the fixed report command only. General planning remains unavailable.

## Candidate validation

The [merged report baseline](https://github.com/idmfrank/atomos/commit/28d8b85c1ef51d7fbe6fdad342709b63917c505a) passed the [main publication check](https://github.com/idmfrank/atomos/actions/runs/49063508721). The same source tree passed the [PR workspace tests](https://github.com/idmfrank/atomos/actions/runs/49063367718). The candidate adds identity, substitution, stale-policy, restart and browser attribution tests. See its PR for exact results.

The verified runtime baseline is [a6c964d17fb5db266c36b0e9ae8c5e0eae380f37](https://github.com/idmfrank/atomos/commit/a6c964d17fb5db266c36b0e9ae8c5e0eae380f37). Its [hosted offline job](https://github.com/idmfrank/atomos/actions/runs/46224829260/job/141227411069) passed, including the workspace lease regression, isolated tools, task recovery, browser and PAM journeys, replay, accounting and compiler checks. Twenty hosted verified file-task completions recorded zero errors, p50 15.47 ms and p95 16.82 ms. Compare equivalent fixtures only.

Release qualification of the report journey, structured model proposals and live qualification are pending. A quick PR check cannot establish release readiness. Record exact candidate checks and benchmark comparisons in the reviewed PR. Keep real installation and performance evidence private.

## Operations and remaining gates

Use [the release procedure](docs/resource-budget.md#offline-checks) and [web recovery guidance](docs/lan-web.md#configuration-and-operations). Preserve SSH, enforce owner-only scopes, keep inference off by default and require human review before a runtime merge or deployment. The full A01–A13 acceptance suite remains open.
