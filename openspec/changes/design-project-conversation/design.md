# Design

## Context

The current project command stores selected records. The worker separately records task intent and receipts. Neither can reconstruct an entire conversation. A provider session may expire while a local task is still running. See the [current architecture](../../../docs/architecture.md).

## Goals / Non-Goals

Give one owner a continuous workspace with a short path from request to verified outcome. Make it possible to change AI services without losing context or granting new authority. Preserve useful offline behavior. Defer framework selection, additional providers, migration and live requests. A general chat client and desktop development environment are outside scope.

## Decisions

### Start with the project

Show a project list, one conversation and a composer. Selecting a project opens its latest position with an unread marker. Search, decisions, specifications, changes and activity jump to entries in the same history. Keep logs and technical controls behind details. Never require the owner to pick a thread, model or worktree to resume. Show text labels alongside icons. Support keyboard navigation and a collapsible project list on narrow screens.

For example, an owner asks “Can we ship the import?” The instance reports that the check finished and the import missed the required count. An AI suggestion explains the trade-off between correcting the input and changing the requirement. The owner can inspect the receipt and the exact criterion inline. No action follows from opening that card.

### Keep an authoritative local history

A stable project ID owns one ordered history. Use a private store outside the checkout. Keep repository identity, workspace binding, owner and policy version separate from mutable names, branches and URLs. Verify the local root and authenticated remote identity where applicable. Stage provisioning privately, then publish the binding and initial history together. Reconcile ambiguous remote creation before retry. Rebinding requires an explicit review. Existing unbound stores remain accessible through their current tools.

For each accepted entry persist project, sequence, event ID, submission key, actor, kind, time, content or protected reference and optional causal links to a revision, task, turn or receipt. Order by committed sequence. Deduplicate by project and submission key with a content digest. Reject conflicting reuse. Append corrections linked to the original. Save owner-visible interactions, including interrupted responses, approval decisions and verified outcomes. Keep credentials, hidden reasoning, raw transport frames and unrelated records out.

Commit accepted input and durable work intent before acknowledging. Reconcile task events by stable identity across stores. A stream cursor only reads events. Resume from a bounded page after cursor expiry. Represent incomplete output explicitly. Discard duplicate provider events and prevent late results crossing projects or superseding cancellation. After restart, reconcile external effects before advancing.

Keep curated graph records separate. A message can support a decision without becoming one. Rebuild summaries and indexes from authorized records with source revisions. Apply owner retention, correction and deletion to derived data and restored backups before reuse. Bound pages, attachments, log growth and storage. On capacity exhaustion stop intake visibly and preserve acknowledged work and unresolved accounting. Never silently truncate history to make an AI request fit.

### Connect intent to engineering work

For a change, gather missing constraints conversationally, present the intended outcome and show the exact revision for an owner decision. Keep private drafts in project storage. Map authorized engineering content to an OpenSpec proposal, requirement deltas with scenarios, design and tasks in the bound repository. Validate against a pinned schema. Compare the base commit, draft revision and current files before writing. Surface conflicts for reconciliation. Record commit and task links. Specification approval, permission to publish and authority to execute are distinct.

### Put provider sessions behind a narrow interface

AtomOS owns login to the local application. Provider authorization is separate. Use an authenticated, encrypted private-network endpoint with session expiry, origin checks and per-project authorization on reads, writes and streams. Keep provider credentials and local process transports out of the browser. Pass capabilities through a trusted adapter. Never let an adapter bypass the worker for shell, Git, network or administrative actions.

| Operation | Adapter result | AtomOS responsibility |
| --- | --- | --- |
| Discover and authorize | Supported features, account binding, authorization state | Require an eligible account and an allowed destination. Discovery alone grants nothing. |
| Start or resume | Opaque provider handle, supported continuation mode | Map it to a project and local turn. Reconstruct minimal context if the handle expires. |
| Stream and cancel | Ordered text, proposed actions, finish or interruption | Persist attributed events, mediate proposals and reject late effects. |
| Inspect usage | Reported usage, limit scope, availability, optional reset and freshness | Preserve unknowns, enforce owner limits and reconcile each attempt. |

Evaluate OpenAI first, including Codex app-server. Require proof of confinement before allowing any execution integration. Use a deterministic second adapter in tests. Switching providers requires a matching disclosure grant. Never send prior provider handles, account secrets or the whole history by default. No silent provider or billing fallback.

Assemble context from the current request, authorized recent entries, relevant sourced decisions, active specifications, fresh open work and verified evidence. Budget context per request and disclose only allowed fields. Identify omissions. A change in source revisions invalidates dependent summaries. Provider context length cannot determine the lifetime of a project.

### Pause safely

Track each provider attempt separately from local work. Before dispatch, check authorization and applicable account, application and owner ceilings. Reserve within known bounds and serialize conflicting admissions. Do not infer remaining allowance from a model list, token count or credit balance. If the configured spending boundary cannot be enforced, keep inference disabled.

On a confirmed usage limit, checkpoint the affected task with a waiting reason, attempt identity, completed effects, pending step, applicable limit and any authoritative reset hint. Suspend new calls sharing that exhausted scope. Release the worker slot. A reset time permits a bounded availability check. Resume only with fresh confirmation, current policy, reconciled effects and a valid task. If the signal is absent, explain the wait and allow an owner-initiated recheck. A timer alone cannot authorize another inference. Keep uncertain sends charged against local reservations until reconciled. Distinguish expired login, temporary transport failure and exhausted allowance.

### Grant autonomy by scope

Owner policy can authorize repository operations including commits, pushes and merges to the bound destination under its branch rules. Host maintenance uses a separate controlled executor with named operations. A scheduled task inherits the same boundaries. Recheck identity, inputs, policy and resource limits at each occurrence and before effects. Use a durable occurrence key. Protect other projects, credential stores, recovery, audit records and the policy mechanism.

Evaluate effective destinations and subprocess effects, including hooks, submodules, CI triggers and downloaded dependencies. An action outside standing authority waits for approval bound to its exact effect. Reject attempts to change the enforcement mechanism. A repository checkout and a scheduled time confer no administrative authority.

### Keep the session separate from accepted work

Use the [workspace release contract](../../../docs/workspace-release.md) for the effective scope of repository and host work. Apply the same checks to scheduled and immediate actions. The browser can submit and observe but has no worker lease to keep alive. Reconnect to the saved task by identity. A logout revokes interactive access. Revoking a task grant or cancelling has a separate effect.

Use the [private entry checks](../../../docs/linux-cli-deployment.md#private-browser-entry) and [admission budget](../../../docs/resource-budget.md#workspace-admission). Keep the listener disabled until separately configured. Fail independently of the worker if the private address, access policy or trusted certificate is unavailable.

## Risks / Trade-offs

A single history can be noisy. Group progress by task and collapse detail while retaining searchable entries. Durable history expands privacy and recovery obligations. Test deletion and restore before retaining real conversations. A provider may lack usable quota signals or a safe execution mode. In that case keep that capability unavailable and preserve local operation.

## Migration Plan

Follow the [staged migration and rollback procedure](../../../docs/linux-cli-deployment.md#workspace-migration-and-rollback). Deliver behind disabled features with disposable stores first. Test recovery and rollback before enabling persistence. Roll back by stopping new intake, reconciling outstanding work and disabling the new entry point. Preserve data for a compatible reader. Never pass a newer store to an older writer or silently import external chats.

## Open Questions

The [offline comparison](../../../docs/provider-feasibility.md) recommends a deterministic prototype. The documented plan configuration does not establish a trustworthy application capacity check. Per-call accounting and tool confinement still need independent evidence before connecting a provider. Use the [interactive preview](../../../prototype/README.md) to check whether a returning owner can identify the next decision and its consequences without navigating technical panels. The scripted prototype provides no evidence of live provider access.
