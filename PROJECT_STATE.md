# AtomOS current engineering state

**Step 12 adds [local review before sharing](docs/ssh-workspace.md#review-before-sharing).** The owner can preview a verified sample result or a recorded schedule exception. Sharing is manual. The [next decision](docs/agent-roadmap.md#immediate-next-step) is whether a measured gap warrants an optional specialist.

[Roadmap](docs/agent-roadmap.md) · [Release contract](docs/mvp-contract.md) · [Operations](docs/linux-cli-deployment.md)

## Implemented scope

| Component | Available | Remaining boundary |
| --- | --- | --- |
| [Task runtime](docs/task-runtime.md) | Durable identity, bounded queues, cancellation and restart reconciliation | The [supervisor](docs/worker-service.md) runs a synthetic recipe only. |
| [Local worker](docs/durable-local-tasks.md) | Typed file operations, pinned isolated executable, durable intent, receipt and read-only verification | The only tool action is the fixed read. No general file command or planner. |
| [Registry](docs/durable-local-tasks.md#report-identity-and-policy) | One active sample report read. Direct requests, a versioned procedure and scripted proposals share policy and limits. | The count evaluator and interpretation replay are offline fixtures with no dispatch path. |
| [Schedule](docs/ssh-workspace.md#scheduled-checks) | One opt-in series per project, durable occurrence keys, cancellation and saved exceptions | No general job runner, external action or automatic catch-up. |
| [Memory](docs/amg-architecture.md) | A private graph stores the sample assessment, revisions and source binding. Recall rechecks the verified receipt. | No automatic ingestion, chat archive or execution grant. Broader fact types and managed backup deletion remain pending. |
| [Reasoning](docs/inference-architecture.md) | Local review drafts, scripted proposals, response replay and accounting tests | No active model routing. The standalone owner utility is separate. External qualification is paused. |

## Candidate validation

The [reviewed schedule baseline](https://github.com/idmfrank/atomos/commit/b30cc0bb1ff33b0d24ef42fe3fa528f701e83e21) supplies the saved occurrences and stop reasons. The focused offline local task suite passed. [Disposable checks](docs/ssh-workspace.md#acceptance-scenarios) cover preview selection, missing or changed evidence, stale scope, owner corrections, forgetting and exclusion of private fields. No provider request, hosted job or deployment for this change. Full release acceptance and installation-specific checks remain separate.

## Operations and remaining gates

Preserve SSH, release recovery, owner data, graph revisions, existing task policies, strict and extended replay, account identity, consumed approvals and all uncertain usage. Never silently initialize or replace an existing store. Use a separate private checkout for validation. Keep deployment evidence private. Human review precedes runtime merge and installation. The full acceptance suite remains open.
