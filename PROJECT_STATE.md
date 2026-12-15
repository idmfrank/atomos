# AtomOS current engineering state

**Step 8 adds the [sample workspace](docs/ssh-workspace.md). Step 9 is [project memory](docs/agent-roadmap.md#immediate-next-step).** An authorized SSH session can submit one fixed read, query or cancel by the original key and retrieve verified evidence. The host requires no model. Deployment is separate.

[Roadmap](docs/agent-roadmap.md) · [Release contract](docs/mvp-contract.md) · [Operations](docs/linux-cli-deployment.md)

## Implemented scope

| Component | Available | Remaining boundary |
| --- | --- | --- |
| [Task runtime](docs/task-runtime.md) | Durable identity, bounded queues, cancellation and restart reconciliation | The [supervisor](docs/worker-service.md) runs a synthetic recipe only. |
| [Local worker](docs/durable-local-tasks.md) | Typed file operations, pinned isolated executable, durable intent, receipt and read-only verification | The workspace supervisor exposes only the fixed read. No general file command, planner or scheduling. |
| [Registry](docs/durable-local-tasks.md#report-identity-and-policy) | One active sample report read. Direct and scripted proposals share policy and limits. | The count evaluator and interpretation replay are offline fixtures with no dispatch path. |
| [Memory](docs/amg-architecture.md) | Scoped graph storage, retrieval, revision, deletion and recovery | Select facts explicitly. No automatic ingestion, shared chat history or learned execution grants. |
| [Reasoning](docs/inference-architecture.md) | Scripted proposals, response replay and accounting tests | No active model routing. The standalone owner utility is separate. External qualification is paused. |

## Candidate validation

The [reviewed baseline](https://github.com/idmfrank/atomos/commit/717465a0afa4b3f06e89da166ccd39d94962f9b8) provides the worker and fixed report contract. Locked offline workspace, task service, local task and replay checks passed. [Workspace checks](docs/ssh-workspace.md#acceptance-scenarios) cover lost acknowledgement, restart, interruption, denial and cancellation. The compatibility test requires the [frozen schema](docs/resource-budget.md#offline-checks). No hosted run, model request or permanent service installation was involved. Boot and last-logout availability remain unqualified.

## Operations and remaining gates

Preserve SSH, release recovery, owner data, graph revisions, existing task policies, strict and extended replay, account identity, consumed approvals and all uncertain usage. Never silently initialize or replace an existing store. Use a separate private checkout for validation. Keep deployment evidence private. Human review precedes runtime merge and installation. The full acceptance suite remains open.
