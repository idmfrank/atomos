# Hybrid execution and memory roadmap

Use ChatGPT or Codex for conversation, planning and review. Reach one Linux host through authorized SSH when needed. Keep verified work, evidence and selected knowledge on the host. No resident model, dedicated UI, inbound application port or automatic call back to chat is required.

[State](../PROJECT_STATE.md) · [Architecture](architecture.md) · [Acceptance](mvp-contract.md) · [Validation](resource-budget.md)

## MVP definition

A second authorized session can recover the last verified result and project context without a transcript or repeat execution. A reviewed procedure can run on a schedule while chat is closed. When a procedure needs judgment, the worker saves the outcome or stop reason for owner review. The core path must pass with all inference disconnected on the host. Chat itself may use tokens.

## Delivery stages

These are source capabilities. Installation and release acceptance require separate evidence.

| Area | Available today | Limit |
| --- | --- | --- |
| Execution and verification | [Durable task state](task-runtime.md), [scoped tools](local-tools.md) and a [private workspace](ssh-workspace.md) | Only the fixed sample report is registered. The synthetic supervisor is separate. |
| Procedure reuse | One [reviewed procedure](ssh-workspace.md#reusable-procedure), a [finite schedule](ssh-workspace.md#scheduled-checks) and [owner review](ssh-workspace.md#review-before-sharing) | No general scheduler or automatic message to chat. |
| Project continuity | [Notes, decisions and work](project-memory.md), plus a [session handoff](project-memory.md#session-handoff) | The briefing is selective. Check the open list and verify changing sources separately. |
| Outcome review | A [sample assessment](ssh-workspace.md#project-memory) and one [reviewable summary improvement](ssh-workspace.md#learning-from-a-verified-outcome) | Adoption requires an explicit owner decision. Original evidence and execution policy stay fixed. |

## Specification-driven interaction

| Increment | Outcome and evidence required |
| --- | --- |
| 15a · Development foundation | [Public requirements](specifications.md), pinned authoring tools and synthetic Rust draft and attribution checks. No private spec writes. |
| 15b · Instance identity | Optional [signed open-work read](instance-interaction.md) with explicit enrollment, per-request SSH correlation, expiry, replay rejection and compact local display. Other operations remain outside this binding. |
| 15c · Recovery before persistence | [Stable selection and recovery](project-specifications.md), scoped native draft revisions, guarded edits and forgetting. Same-root restore and earlier binary compatibility have disposable fixtures. |
| 15d · Conversation and review | [Client-selected proposals and owner decisions](conversation-review.md). Ask about missing fields and check the exact source and revision. The caller supplies meaning and consent. |
| 15e · Handoff | [Selected specifications and open work](specification-handoff.md) show pending decisions and changes since selection. Each read requires a fresh disclosure list. Stale entries are withheld. |
| 15f · Work links | [Explicit pairs](specification-work-links.md) bind open work to current draft revisions. Changed pairs appear as stale. Dispatch, review and closure remain separate. |
| 15g · Evidence links | [Sample receipt checks](criterion-evidence.md) bind an exact criterion to a verified observation. A recheck can return met, unmet, stale or unknown without dispatch. |
| 15h · Interchange | [One-draft interchange](draft-interchange.md) offers two projections, three-way review and separately confirmed application. Archive and forgetting invalidate old bases. |
| 15i · Qualification | [Controlled cross-session trial](integrated-qualification.md) covers synthetic retrieval, local overhead, restore and stale links. Real owner usability and release qualification remain open. |

## Immediate next step

With explicit consent, run the [two-conversation owner trial](integrated-qualification.md#owner-trial) on disposable data. Measure missing or incorrect context, retelling and extra lookups. Review the gap between the available worker and the [proposed corpus](mvp-contract.md#core-evaluation-corpus) before expanding scope. Keep release promotion on hold. Production installation, signed-read enrollment and sample summary activation remain separate owner decisions.

Apply the [storage lifecycle](storage-lifecycle.md) at every increment. Keep durable data separate from scratch work and require tested recovery before extending any cleanup to the runtime.

The optional specialist evaluation (Step 13) remains deferred. Revisit it only for a measured gap on independent tasks. No model is required for the core workflow.

## Regression and release gates

- Test the direct report read and explicit [mock proposal](inference-architecture.md#scripted-report-proposals). Preserve the original decision across retries and restart. Refuse substitutions and conflicting keys. Keep a failed report distinct from failure to verify it.
- Require one matching owner, capability, workspace, tool digest and policy before dispatch. Changed bindings cannot grant a new action. A stale task must leave later valid work runnable.
- Keep [accounting](inference-architecture.md#offline-task-attempts) isolated. A cancelled unsent reservation can be voided. Unknown usage after possible send survives restart. Settlement cannot revive cancelled delivery. Preserve consumed attempts and never retry automatically.
- Run [focused offline checks](resource-budget.md#which-checks-run-when). Require the [acceptance gates](mvp-contract.md#acceptance-gates) before claiming a release. A merge does not change an installation.
