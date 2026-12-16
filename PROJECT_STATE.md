# AtomOS current engineering state

**Step 14d adds [learning from a verified outcome](docs/ssh-workspace.md#learning-from-a-verified-outcome).** The owner can review one proposed count in a local procedure summary, compare it with the original and explicitly approve, reject, roll back or forget it. Step 13 remains deferred. The [next step](docs/agent-roadmap.md#immediate-next-step) is an isolated review before any installation.

[Roadmap](docs/agent-roadmap.md) · [Release contract](docs/mvp-contract.md) · [Operations](docs/linux-cli-deployment.md)

## Implemented scope

| Component | Available | Remaining boundary |
| --- | --- | --- |
| [Task runtime](docs/task-runtime.md) | Durable identity, bounded queues, cancellation and restart reconciliation | The [supervisor](docs/worker-service.md) runs a synthetic recipe only. |
| [Local worker](docs/durable-local-tasks.md) | Typed file operations, pinned isolated executable, durable intent, receipt and read-only verification | The only tool action is the fixed read. No general file command or planner. |
| [Registry](docs/durable-local-tasks.md#report-identity-and-policy) | One active sample report read. Direct requests, a versioned procedure and scripted proposals share policy and limits. | The count evaluator and interpretation replay are offline fixtures with no dispatch path. |
| [Schedule](docs/ssh-workspace.md#scheduled-checks) | One opt-in series per project, durable occurrence keys, cancellation and saved exceptions | No general job runner, external action or automatic catch-up. |
| [Memory](docs/amg-architecture.md) | A private graph stores the sample assessment, revisions and source binding. Recall rechecks the verified receipt. | No automatic ingestion, chat archive or execution grant. Broader fact types and managed backup deletion remain pending. |
| [Project memory](docs/project-memory.md) | Separate keys for notes, decisions and work. Scoped lists, revision-checked changes, forgetting and a bounded handoff. | Owner assertions only. No automatic chat retrieval, execution or verification of cited sources. |
| [Outcome learning](docs/ssh-workspace.md#learning-from-a-verified-outcome) | One fixed summary improvement derived from a verified procedure report. Source and target proofs are checked before use. | No automatic training, general rule generation, dispatch or changes to ordinary results. |
| [Reasoning](docs/inference-architecture.md) | Local review drafts, scripted proposals, response replay and accounting tests | No active model routing. The standalone owner utility is separate. External qualification is paused. |

## Candidate validation

The [reviewed baseline](https://github.com/idmfrank/atomos/commit/b4612186b649bce36f986644b647816873d93e9c) provides the session handoff. Offline project fixtures, workspace tests and the local task suite passed. The new sample tests cover the fixed comparison, refusal of invalid inputs, restart, explicit approval, rejection, rollback, deletion, independent assessment corrections and damaged evidence. Full release qualification and installation checks remain separate.

## Operations and remaining gates

Preserve SSH, release recovery, owner data, graph revisions, existing task policies, strict and extended replay, account identity, consumed approvals and all uncertain usage. Never silently initialize or replace an existing store. Use a separate private checkout for validation. Keep deployment evidence private. Human review precedes runtime merge and installation. The full acceptance suite remains open.
