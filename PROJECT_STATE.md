# AtomOS current engineering state

**AtomOS provides project continuity and a verified sample worker for one Linux owner.** An authorized session can reopen [project records](docs/project-memory.md) and inspect unfinished work without a running service. The separate [sample workspace](docs/ssh-workspace.md) can recover evidence for an accepted check without repeating it. This page describes source capabilities. See the [proposed next step](docs/agent-roadmap.md#immediate-next-step) for recovery and review priorities.

[Roadmap](docs/agent-roadmap.md) · [Release contract](docs/mvp-contract.md) · [Operations](docs/linux-cli-deployment.md)

## Implemented scope

| Component | Available | Remaining boundary |
| --- | --- | --- |
| [Task runtime](docs/task-runtime.md) | Durable identity, bounded queues, cancellation and restart reconciliation | The [supervisor](docs/worker-service.md) runs a synthetic recipe only. |
| [Local worker](docs/durable-local-tasks.md) | Typed file operations, pinned isolated executable, durable intent, receipt and read-only verification | Only the fixed read is exposed through the sample registry. No general file command or planner. |
| [Registry](docs/durable-local-tasks.md#report-identity-and-policy) | One active sample report read. Direct requests, a versioned procedure and scripted proposals share policy and limits. | The count evaluator and interpretation replay are offline fixtures with no dispatch path. |
| [Schedule](docs/ssh-workspace.md#scheduled-checks) | One opt-in series per project, durable occurrence keys, cancellation and saved exceptions | No general job runner, external action or automatic catch-up. |
| [Memory](docs/amg-architecture.md) | A private graph stores the sample assessment, revisions and source binding. Recall rechecks the verified receipt. | No automatic ingestion, chat archive or execution grant. Broader fact types and managed backup deletion remain pending. |
| [Project memory](docs/project-memory.md) | Separate keys for notes, decisions and work. Scoped lists, revision-checked changes, forgetting and a bounded handoff. | Owner assertions only. No automatic chat retrieval, execution or verification of cited sources. |
| [Outcome learning](docs/ssh-workspace.md#learning-from-a-verified-outcome) | One fixed summary improvement derived from a verified procedure report. Source and target proofs are checked before use. | No automatic training, general rule generation, dispatch or changes to ordinary results. |
| [Reasoning](docs/inference-architecture.md) | Local review drafts, scripted proposals, response replay and accounting tests | No active model routing. The standalone owner utility is separate. External qualification is paused. |

## Project and instance identity

The [README](README.md) includes the project mark and a captioned 30-second sample workflow. The optional [instance avatar renderer](docs/instance-avatars.md) produces a standalone local card from an owner-selected portrait and display profile. Profiles remain outside source control, project memory and worker configuration.

## Candidate validation

The [reviewed baseline](https://github.com/idmfrank/atomos/commit/f428ffeac595dead725d1e6864c69a77639b706c) includes the project continuity guide, shared request reader and offline regression coverage. This candidate changes presentation, documentation and offline tooling. Validation covers synthetic profiles, private output handling, local links, vector artwork, video playback and publication checks. No runtime, deployment or account changes are included.

## Operations and remaining gates

Preserve SSH, release recovery, owner data, graph revisions, existing task policies, strict and extended replay, account identity, consumed approvals and all uncertain usage. Never silently initialize or replace an existing store. Use a separate private checkout for validation. Keep deployment evidence private. Human review precedes runtime merge and installation. The full acceptance suite remains open.
