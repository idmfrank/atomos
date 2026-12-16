# AtomOS current engineering state

**Step 14c adds a [session handoff](docs/project-memory.md#session-handoff).** A fresh authorized session can recover selected decisions, open work and a proposed next action. Changed or forgotten entries are omitted. Step 13 remains deferred. The [next step](docs/agent-roadmap.md#immediate-next-step) is learning from verified outcomes.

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
| [Reasoning](docs/inference-architecture.md) | Local review drafts, scripted proposals, response replay and accounting tests | No active model routing. The standalone owner utility is separate. External qualification is paused. |

## Candidate validation

The [reviewed baseline](https://github.com/idmfrank/atomos/commit/7facc9199465ace6cc03b078dd45188c96d7c799) provides structured decisions and work. The project fixtures, workspace tests and local task suite passed offline. Disposable projects covered fresh sessions, read-only recall, scope separation, changed or forgotten records, explicit next actions, size limits and clearing. A prior command closing work and forgetting a decision also invalidated the selection. Full release qualification and installation checks remain separate.

## Operations and remaining gates

Preserve SSH, release recovery, owner data, graph revisions, existing task policies, strict and extended replay, account identity, consumed approvals and all uncertain usage. Never silently initialize or replace an existing store. Use a separate private checkout for validation. Keep deployment evidence private. Human review precedes runtime merge and installation. The full acceptance suite remains open.
