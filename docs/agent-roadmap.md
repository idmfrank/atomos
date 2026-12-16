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

## Immediate next step

The proposed priority is reliable project recovery. Prove that a stable, owner-invoked command can reopen the intended project and that a synthetic backup can be recovered in isolation. Test refusal of mismatched roots and stale data before considering any change to live stores. Keep the sample summary trial separate and require owner review before installation.

Then evaluate a read-only project review that answers *What changed, what is still open, and what needs my decision?* Compare it with the complete open list across new sessions. Only consider linking a work item to a worker receipt after defining how to verify the source without starting a task.

The optional specialist evaluation (Step 13) remains deferred. Revisit it only for a measured gap on independent tasks. No model is required for the core workflow.

## Regression and release gates

- Test the direct report read and explicit [mock proposal](inference-architecture.md#scripted-report-proposals). Preserve the original decision across retries and restart. Refuse substitutions and conflicting keys. Keep a failed report distinct from failure to verify it.
- Require one matching owner, capability, workspace, tool digest and policy before dispatch. Changed bindings cannot grant a new action. A stale task must leave later valid work runnable.
- Keep [accounting](inference-architecture.md#offline-task-attempts) isolated. A cancelled unsent reservation can be voided. Unknown usage after possible send survives restart. Settlement cannot revive cancelled delivery. Preserve consumed attempts and never retry automatically.
- Run [focused offline checks](resource-budget.md#which-checks-run-when). Require the [acceptance gates](mvp-contract.md#acceptance-gates) before claiming a release. A merge does not change an installation.
