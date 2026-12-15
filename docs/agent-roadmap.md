# Hybrid execution and memory roadmap

Use ChatGPT or Codex for conversation, planning and review. Reach one Linux host through authorized SSH when needed. Keep verified work, evidence and selected knowledge on the host. No resident model, dedicated UI, inbound application port or automatic call back to chat is required.

[State](../PROJECT_STATE.md) · [Architecture](architecture.md) · [Acceptance](mvp-contract.md) · [Validation](resource-budget.md)

## MVP definition

A second authorized session can recover the last verified result and project context without a transcript or repeat execution. A reviewed procedure can run on a schedule while chat is closed. When a procedure needs judgment, the worker records the question and waits. The core path must pass with all inference disconnected on the host. Chat itself may use tokens.

## Delivery stages

| Step | Deliverable | Evidence required to advance |
| --- | --- | --- |
| 1–5 | Foundation | Preserve durable identity and recovery, scoped file tools, the capability registry and independent verification. |
| 6 | Offline interpretation evaluation | Keep the [synthetic replay](durable-local-tasks.md#shortfall-observation) for regression testing. No interpreter has authority to dispatch. |
| 7 | Chat-led hybrid design | Align the release contract, retire the dedicated application interface and keep the offline worker and recovery tests passing. |
| 8 | Persistent workspace over SSH | Retrieve one scoped, verified result from a new authorized session without another dispatch. |
| 9 | Cross-session project memory | Retrieve a relevant fact with its source, correct it and forget it across restart. Reject cross-project reads. |
| 10 | Reusable procedures | Turn one reviewed task into a versioned procedure with fixed inputs, limits and independent verification. Refuse changed authority. |
| 11 | Scheduling and recovery | Run one authorized procedure after disconnect. Reconcile restart, cancellation and missed schedules without duplicate effects. Queue exceptions for the owner. |
| 12 | Selective external reasoning | Start with a minimal owner-reviewed summary for chat. Treat unattended provider access as a separate optional qualification. |
| 13 | Optional specialist evaluation | Only reconsider a local model for a specific measured gap. Require fresh independent evidence and a useful advantage over rules. Keep the core model-free. |
| 14 | Learning from verified outcomes | Propose sourced improvements, test on held-out tasks and require review before promotion. Support rollback and forgetting. |

## Immediate next step

Step 8 starts with a single read-only capability.

1. Define a private workspace identity and an owner-bound, size-limited request and result format. Map the authenticated operating-system identity to the configured owner. Keep control data outside the tool workspace.
2. Use an SSH-invoked command with structured input on stdin. First expose status and verified results from an isolated store. Exclude arbitrary commands, secrets, unrelated records and unbounded logs.
3. Connect the fixed sample read to the [local worker](durable-local-tasks.md). Preserve one submission key across disconnect. Run the worker independently of the SSH process before claiming continued execution.
4. Reconnect from a clean session. Prove the same ID, one dispatch, a verified finding and zero host model calls. Exercise wrong owner, wrong scope, altered arguments, cancellation and interrupted work. Never resubmit to recover a result.
5. Review the change before installation. Use [synthetic stores](linux-cli-deployment.md) and leave owner state untouched.

## Regression and release gates

- Test the direct report read and explicit [mock proposal](inference-architecture.md#scripted-report-proposals). Preserve the original decision across retries and restart. Refuse substitutions and conflicting keys. Keep a failed report distinct from failure to verify it.
- Require one matching owner, capability, workspace, tool digest and policy before dispatch. Changed bindings cannot grant a new action. A stale task must leave later valid work runnable.
- Keep [accounting](inference-architecture.md#offline-task-attempts) isolated. A cancelled unsent reservation can be voided. Unknown usage after possible send survives restart. Settlement cannot revive cancelled delivery. Preserve consumed attempts and never retry automatically.
- Run [focused offline checks](resource-budget.md#which-checks-run-when). Require the [acceptance gates](mvp-contract.md#acceptance-gates) before claiming a release. A merge does not change an installation.
