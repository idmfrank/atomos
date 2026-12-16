# AtomOS current engineering state

**Step 14a adds [named project notes](docs/project-memory.md).** An authorized owner can open one project, inspect its note names and recall a selected fact across sessions. The sample worker remains separate. Step 13 is deferred. The [next step](docs/agent-roadmap.md#immediate-next-step) is structured decisions and open work.

[Roadmap](docs/agent-roadmap.md) · [Release contract](docs/mvp-contract.md) · [Operations](docs/linux-cli-deployment.md)

## Implemented scope

| Component | Available | Remaining boundary |
| --- | --- | --- |
| [Task runtime](docs/task-runtime.md) | Durable identity, bounded queues, cancellation and restart reconciliation | The [supervisor](docs/worker-service.md) runs a synthetic recipe only. |
| [Local worker](docs/durable-local-tasks.md) | Typed file operations, pinned isolated executable, durable intent, receipt and read-only verification | The only tool action is the fixed read. No general file command or planner. |
| [Registry](docs/durable-local-tasks.md#report-identity-and-policy) | One active sample report read. Direct requests, a versioned procedure and scripted proposals share policy and limits. | The count evaluator and interpretation replay are offline fixtures with no dispatch path. |
| [Schedule](docs/ssh-workspace.md#scheduled-checks) | One opt-in series per project, durable occurrence keys, cancellation and saved exceptions | No general job runner, external action or automatic catch-up. |
| [Memory](docs/amg-architecture.md) | A private graph stores the sample assessment, revisions and source binding. Recall rechecks the verified receipt. | No automatic ingestion, chat archive or execution grant. Broader fact types and managed backup deletion remain pending. |
| [Project notes](docs/project-memory.md) | A standalone command uses one private graph per project, with scoped recall, revision checks and forgetting. | Owner-entered notes only. No automatic chat access, decision workflow or task authority. |
| [Reasoning](docs/inference-architecture.md) | Local review drafts, scripted proposals, response replay and accounting tests | No active model routing. The standalone owner utility is separate. External qualification is paused. |

## Candidate validation

The [reviewed baseline](https://github.com/idmfrank/atomos/commit/68dc6c850b0a696cb6104154373b2cc324519421) provides local review before sharing. The focused project tests, workspace tests and local task suite passed offline. Disposable projects cover independent processes, duplicate creation, scope substitution, stale updates, index bounds, deletion and replay. Full release qualification and installation checks remain separate.

## Operations and remaining gates

Preserve SSH, release recovery, owner data, graph revisions, existing task policies, strict and extended replay, account identity, consumed approvals and all uncertain usage. Never silently initialize or replace an existing store. Use a separate private checkout for validation. Keep deployment evidence private. Human review precedes runtime merge and installation. The full acceptance suite remains open.
