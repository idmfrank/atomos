# AtomOS current engineering state

**Step 11 adds [scheduled checks and recovery](docs/ssh-workspace.md#scheduled-checks). Step 12 covers [owner-reviewed context for chat](docs/agent-roadmap.md#immediate-next-step).** Only an authorized owner can schedule the fixed procedure. The worker runs without host inference and records exceptions locally. Continuous availability requires a separately qualified supervisor.

[Roadmap](docs/agent-roadmap.md) · [Release contract](docs/mvp-contract.md) · [Operations](docs/linux-cli-deployment.md)

## Implemented scope

| Component | Available | Remaining boundary |
| --- | --- | --- |
| [Task runtime](docs/task-runtime.md) | Durable identity, bounded queues, cancellation and restart reconciliation | The [supervisor](docs/worker-service.md) runs a synthetic recipe only. |
| [Local worker](docs/durable-local-tasks.md) | Typed file operations, pinned isolated executable, durable intent, receipt and read-only verification | The only tool action is the fixed read. No general file command or planner. |
| [Registry](docs/durable-local-tasks.md#report-identity-and-policy) | One active sample report read. Direct requests, a versioned procedure and scripted proposals share policy and limits. | The count evaluator and interpretation replay are offline fixtures with no dispatch path. |
| [Schedule](docs/ssh-workspace.md#scheduled-checks) | One opt-in series per project, durable occurrence keys, cancellation and saved exceptions | No general job runner, external action or automatic catch-up. |
| [Memory](docs/amg-architecture.md) | A private graph stores the sample assessment, revisions and source binding. Recall rechecks the verified receipt. | No automatic ingestion, chat archive or execution grant. Broader fact types and managed backup deletion remain pending. |
| [Reasoning](docs/inference-architecture.md) | Scripted proposals, response replay and accounting tests | No active model routing. The standalone owner utility is separate. External qualification is paused. |

## Candidate validation

The [reviewed procedure baseline](https://github.com/idmfrank/atomos/commit/c1e1c7c2784fc03bd9f54abac621a843fc9817a4) supplies the fixed read and independent verification. Locked offline workspace, service and local task checks passed. [Disposable tests](docs/ssh-workspace.md#acceptance-scenarios) cover execution without a connected client, duplicate requests, restart, cancellation, missed runs and resource limits. No hosted job, model request or permanent installation. Last-logout availability, boot recovery and full release acceptance remain open.

## Operations and remaining gates

Preserve SSH, release recovery, owner data, graph revisions, existing task policies, strict and extended replay, account identity, consumed approvals and all uncertain usage. Never silently initialize or replace an existing store. Use a separate private checkout for validation. Keep deployment evidence private. Human review precedes runtime merge and installation. The full acceptance suite remains open.
