# Hybrid execution and memory roadmap

Today an owner can reach a Linux host from an authorized ChatGPT or Codex session over SSH. The [proposed workspace](../openspec/changes/design-project-conversation/design.md) moves the primary interaction into AtomOS. A project has one conversation across devices and provider sessions. Keep the existing command path available for maintenance and recovery.

[State](../PROJECT_STATE.md) · [Architecture](architecture.md) · [Acceptance](mvp-contract.md) · [Validation](resource-budget.md)

## MVP definition

A returning owner can see what changed, what still needs a decision and why. An authorized session can recover the last verified result without replaying work. A reviewed procedure can run while the browser is closed. Local operations must remain useful with inference disconnected. Evaluate the proposed workspace separately from the current [release gates](mvp-contract.md#acceptance-gates).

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
| 15i · Qualification | [Controlled cross-session trial](integrated-qualification.md) covers synthetic retrieval, local overhead, restore and stale links. Use the consent-based return trial to assess clarity. Full release qualification remains open. |

## Project workspace plan

These are planned outcomes. The design adds no operational privileges.

| Step | Deliverable | Review question |
| --- | --- | --- |
| 16a | [Architecture and proposed requirements](../openspec/changes/design-project-conversation/proposal.md) | Can one local history outlive a provider session, restart and device change? |
| 16b | [Offline provider evaluation](provider-feasibility.md) | Simulated recovery requires fresh capacity and reconciliation. Live usage signals and tool confinement remain unverified. |
| 16c | Interactive prototype using synthetic data | Can the owner find the next decision and understand the trade-offs in one view? |
| 16d | Reconcile contracts, documentation and migration | What must be verified before implementation and release? |
| 17–19 | Private browser access, Git provisioning and local history | Is each project isolated, recoverable and usable offline? |
| 20–21 | First provider and conversational OpenSpec changes | Are proposals, review, execution and verification distinct? |
| 22–23 | Scoped repository and host operations, scheduling and recovery | Can work pause safely and continue within current grants? |
| 24 | Integrated qualification | Do the reviewed release gates pass with independent evidence? |

## Immediate next step

Build the Step 16c interactive prototype with synthetic projects and a deterministic provider. Show one conversation per project. Let the owner find a pending decision, inspect why it matters and compare the consequences. Demonstrate a [usage pause](provider-feasibility.md#what-the-owner-sees) without inventing a reset time. Show cancellation, independent local work and explicitly simulated recovery. Use no account access, automatic calls or production data. Live inference, deployment, enrollment and any expansion of authority require separate decisions.

Apply the [storage lifecycle](storage-lifecycle.md) at every increment. Keep durable data separate from scratch work and require tested recovery before extending any cleanup to the runtime.

The optional specialist evaluation (Step 13) remains deferred. Revisit it only for a measured gap on independent tasks. No model is required for the core workflow.

## Regression and release gates

- Test the direct report read and explicit [mock proposal](inference-architecture.md#scripted-report-proposals). Preserve the original decision across retries and restart. Refuse substitutions and conflicting keys. Keep a failed report distinct from failure to verify it.
- Require one matching owner, capability, workspace, tool digest and policy before dispatch. Changed bindings cannot grant a new action. A stale task must leave later valid work runnable.
- Keep [accounting](inference-architecture.md#offline-task-attempts) isolated. A cancelled unsent reservation can be voided. Unknown usage after possible send survives restart. Settlement cannot revive cancelled delivery. Preserve consumed attempts and never retry automatically.
- Run [focused offline checks](resource-budget.md#which-checks-run-when). Require the [acceptance gates](mvp-contract.md#acceptance-gates) before claiming a release. A merge does not change an installation.
