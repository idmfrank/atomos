# AtomOS current engineering state

**Step 7 defines the hybrid architecture. Step 8 is the [persistent workspace](docs/agent-roadmap.md#immediate-next-step).** ChatGPT or Codex provides the owner conversation. An authorized session can use SSH. The host requires no model. The integrated task interface, cross-session retrieval and unattended procedures are planned.

[Roadmap](docs/agent-roadmap.md) · [Release contract](docs/mvp-contract.md) · [Operations](docs/linux-cli-deployment.md)

## Implemented scope

| Component | Available | Remaining boundary |
| --- | --- | --- |
| [Task runtime](docs/task-runtime.md) | Durable identity, bounded queues, cancellation and restart reconciliation | The [supervisor](docs/worker-service.md) runs a synthetic recipe only. |
| [Local worker](docs/durable-local-tasks.md) | Typed file operations, pinned isolated executable, durable intent, receipt and read-only verification | Library only. A scoped SSH command and independent supervision for real tasks are pending. |
| [Registry](docs/durable-local-tasks.md#report-identity-and-policy) | One active sample report read. Direct and scripted proposals share policy and limits. | The count evaluator and interpretation replay are offline fixtures with no dispatch path. |
| [Memory](docs/amg-architecture.md) | Scoped graph storage, retrieval, revision, deletion and recovery | Select facts explicitly. No automatic ingestion, shared chat history or learned execution grants. |
| [Reasoning](docs/inference-architecture.md) | Scripted proposals, response replay and accounting tests | No active model routing. The standalone owner utility is separate. External qualification is paused. |

## Candidate validation

The baseline is [merged main](https://github.com/idmfrank/atomos/commit/d9ee1e64c7d2664d7e57df0d3b2d5b6b91e2b2b0). Locked offline workspace tests, task service checks, scoped local worker and isolation fixtures, and the shortfall example tests passed. The compatibility test requires the [frozen schema](docs/resource-budget.md#offline-checks). No hosted checks or model requests were used. This change retires the dedicated web application from source. Installed services and owner stores have a separate lifecycle.

## Operations and remaining gates

Preserve SSH, release recovery, owner data, graph revisions, existing task policies, strict and extended replay, account identity, consumed approvals and all uncertain usage. Never silently initialize or replace an existing store. Use a separate private checkout for validation. Keep deployment evidence private. Human review precedes runtime merge and installation. The full acceptance suite remains open.
