# AtomOS current engineering state

**Step 10 adds [one reusable procedure](docs/ssh-workspace.md#reusable-procedure). Step 11 covers [scheduling and recovery](docs/agent-roadmap.md#immediate-next-step).** The sample runs on demand through authorized SSH. Project memory remains explicit and cannot grant execution authority. The host requires no model. Deployment is separate.

[Roadmap](docs/agent-roadmap.md) · [Release contract](docs/mvp-contract.md) · [Operations](docs/linux-cli-deployment.md)

## Implemented scope

| Component | Available | Remaining boundary |
| --- | --- | --- |
| [Task runtime](docs/task-runtime.md) | Durable identity, bounded queues, cancellation and restart reconciliation | The [supervisor](docs/worker-service.md) runs a synthetic recipe only. |
| [Local worker](docs/durable-local-tasks.md) | Typed file operations, pinned isolated executable, durable intent, receipt and read-only verification | The only tool action is the fixed read. No general file command, planner or scheduling. |
| [Registry](docs/durable-local-tasks.md#report-identity-and-policy) | One active sample report read. Direct requests, a versioned procedure and scripted proposals share policy and limits. | The count evaluator and interpretation replay are offline fixtures with no dispatch path. |
| [Memory](docs/amg-architecture.md) | A private graph stores the sample assessment, revisions and source binding. Recall rechecks the verified receipt. | No automatic ingestion, chat archive or execution grant. Broader fact types and managed backup deletion remain pending. |
| [Reasoning](docs/inference-architecture.md) | Scripted proposals, response replay and accounting tests | No active model routing. The standalone owner utility is separate. External qualification is paused. |

## Candidate validation

The [reviewed project memory baseline](https://github.com/idmfrank/atomos/commit/161857bb2d3672e60f599df2bdc42e8fca17c42b) supports explicit assessments. Locked offline workspace, service and local task checks passed. [Process tests](docs/ssh-workspace.md#acceptance-scenarios) cover procedure reuse, duplicate submissions after restart, conflicting keys and independence from owner corrections. Worker fixtures reject stale bindings before intent. No hosted job, model request or permanent installation. Full release, last-logout availability and boot qualification remain open.

## Operations and remaining gates

Preserve SSH, release recovery, owner data, graph revisions, existing task policies, strict and extended replay, account identity, consumed approvals and all uncertain usage. Never silently initialize or replace an existing store. Use a separate private checkout for validation. Keep deployment evidence private. Human review precedes runtime merge and installation. The full acceptance suite remains open.
