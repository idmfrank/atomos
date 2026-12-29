# Durable task runtime

A [submitted request](project-intake.md) is ready to plan. Show it separately from assigned work until superseded by planning or a build. Only the existing assignment flow starts a worker.

The optional [project status tool](renewable-discovery.md#read-project-progress) uses the workspace queue. Only individual checked and verified steps count toward checked progress. A reported limitation, a passing example suite, a committed build and a merged delivery are distinct outcomes. A status read creates no work.

On an enrolled merge, the catalog retains the verified commit before recording the receipt and current base together. A crash can leave an unselected reference. Recovery accepts only the same object. New work pins the base at assignment. Changing that base invalidates stale decisions while completed jobs reconstruct their own inputs.

A verified delivery with merge enrollment enters `merge_queued`. The publisher records `merging` before one update. Only the original claim can write. Later polls read the default branch. A separate `checking_default` operation reconciles a historical publication without a write. The catalog persists the target, candidate, observed tip and `merged` status. Conflicts or missing evidence can leave `merge_held` for inspection. Queue removal and revocation protect in-flight claims.

For an authorized README the worker consumes an assigned delivery after verification, records a deterministic branch commit and queues the publisher. The original local job stays verified. A held assignment cannot be sent. The publisher claims the queued delivery once. A sending record permits only remote reconciliation. The catalog writes the published state, file digest receipt and commit link in one transaction.

An idle commit worker selects one unreviewed local result from its active workspace. It never reassigns the plan. The verifier reconstructs the assignment, replays pure checks and independently reads the Git tree, guide, source references and specification excerpts. A single transaction stores a verification record and an activity entry, advancing the job to `verified` only when complete. The initial step rows remain intact. A recorded inconclusive review stays visible and prevents automatic retries. The inbox reader rechecks the proof and active scope before returning completion.

[Local plan tasks](project-workspace.md#local-project-tasks) share the existing assignment key with the design route to keep a saved source exclusive. Local work starts queued with an empty provider prompt. An explicit replacement preserves the old job and marks it superseded. Only a waiting design with its original prompt, a single owner event and no answer or commit qualifies. A worker restart can recompute an unfinished local check. A stale scratch index stops the run for inspection.

The plan fingerprint, ordered operations, project generation, Git base and selected source identify the assignment. Recheck before recording. One transaction saves the job outcome, per-step evidence, guide bytes when available and an activity entry. A missing prerequisite holds dependents. A storage report can describe a blocked or unsupported probe. Verification of that report concerns the recorded observation only. Checked counts represent individual mechanical checks. The plan and acceptance decision stay separate.

Each program revision uses a new `update:<position>` job. Assignment queues local checks. A review can transition once from review to sending and back to checking with a settled proposal. The account serial and transport mode must match. A newer note makes an unsent review stale. The worker checks scope again after testing outside the catalog lock. Success records the parent identifier and a manifest of file digests. A failure leaves the previous committed job current.

A failed browser computation can create one `program_repair` row alongside its existing job. Preserve the initial answer, record its digest and the first failed index, and bind any additional provider approval to a distinct review key and account sequence. A local correction and its result settle together. For a provider correction the failed job moves through sending and checking under that same job identity. A consumed review never reopens. Stale work cannot publish. An outstanding request can still record an unknown or paused outcome when a newer message has changed the selection.

A browser program job has a distinct `utility:` change key. A direct request consumes its planning position. A saved plan uses a separate implementation claim. The supervisor selects only pending workspace program checks for its anchor. It rechecks the request and base after running guests outside the catalog lock. A restart before receipt storage may repeat local checks against the same proposal. The existing deterministic Git writer handles a matching branch. A changed scope blocks the job. The worker never consumes private trial jobs. Only saved tasks with machine-readable checks can show that their examples passed. Prose remains subject to review.

A collection revision uses one unique job per parent task. The worker checks the latest queue event, verifies the branch chain, simulates the failure and tests the proposed changes. A second local repair requires a failed browser database revision and compatible feedback. No third repair or automatic model call is possible. Git checks the direct parent and default references before creating each new branch. Each commit keeps its review. A blocked job leaves the prior version available. The storage task moves through changes requested, queued and browser retest. Acceptance restores the fourth check.

A [collection assignment](project-workspace.md#offline-card-collections) saves a pending build and four ordered checks in one transaction. The project queue derives their status from that build. All four pass together only after the shared suite and local commit succeed. The catalog lock serializes consumers. The regular workspace worker and a one-job operator run (`--collection-once <anchor> <task>`) share the same checks. The latter can only consume a matching pending job. Reopening chat never queues a job. A completed collection uses the existing per-project, per-commit review record. Repeating an identical decision is idempotent. A conflicting decision is rejected. A move through Trash invalidates the open review. A blocked build requires inspection before further work.

A [conversation assignment](offline-program.md#one-request-to-one-utility) claims one source position before sending. A saved plan uses its own implementation claim keyed to the validated plan fingerprint. An answered proposal enters `checking` only after structural validation. The checker releases the catalog lock during guest execution and rechecks the exact job, history, repository and Trash generation before writing. A stale selection stops. A failed suite leaves no new branch. A committed result still requires independent acceptance. There is no automatic resend or repair for this path.

The [offline program experiment](offline-program.md) uses a distinct job key in the existing workspace queue. The development worker accepts a candidate only through the private simulation control. The ordinary workspace has no source submission action.

The `atomos-tasks` Rust library implements the persistence foundation for [A05–A07](mvp-contract.md#acceptance-gates). The [synthetic supervisor](worker-service.md) exercises the lifecycle. Planning and external approvals are separate.

The [workspace plan](workspace-release.md#work-without-an-open-browser) separates the accepted task from the browser session. Future outside-access, usage and pressure waits must release execution capacity while retaining durable intent and limits. These reasons do not extend the current runtime API or store schema.

The [catalog worker](project-execution.md) is a separate opt-in implementation for two project operations and a simulated outside decision. It uses the project catalog's recovery guard, change checkpoints and event order. It neither migrates the task runtime nor grants the sample service new capabilities.

## Interfaces and state

`Runtime::initialize` explicitly creates a fresh private store with owner, policy version and a required main-database byte cap. `open` never initializes/replaces missing state. Goals, submission keys, task/action state, bounded failure categories and metadata events are durable. Goals are private application state needed for recovery, not diagnostic logs or an automatic chat archive. Task Debug and event/action-status views omit goal text and keys.

`submit` returns the existing task for an identical key/goal and rejects conflicting reuse, including after restart or terminal completion. Maximum goal size is 8 KiB UTF-8. Token fields are bounded ASCII identifiers. Terminal tasks and idempotency keys are retained in this slice; automatic retention/compaction is not implemented. The store fails closed at its configured capacity instead of dropping acknowledged tasks.

`start` selects the first queued task and permits one running/cancelling task. Up to 16 queued/waiting/interrupted tasks may be newly admitted; recovery can additionally retain the already accepted active task as interrupted. Recovery never discards it to satisfy admission capacity. `wait_for_approval` releases the slot, but is only a synthetic planning state. `requeue` does not grant external permission; there is no external-effect approval/dispatch API.

`prepare` commits immutable synthetic action intent before effects and increments the dispatch count. Only built-in `Add` and `Assert` operations on private fixture counters exist. There are no arbitrary callbacks, subprocesses, commands, credentials or network calls. `apply` commits a fixture effect and its result separately from `verify`; duplicate application fails. `verify` uses that durable fixture result, not a model claim or arbitrary command exit code. `complete` requires verified fixture actions. It does not interpret or independently prove an arbitrary natural-language goal; real goal verification is later work.

`cancel` commits the stop state before acknowledging. Further prepare/apply calls fail. `finish_cancel` closes unresolved intents without executing them; existing effects remain visible through bounded `actions` status. Cancellation is not rollback. The Runtime primitive is synchronous; the separate worker serializes cancellation and cooperative stop. Process fixture tests qualify that implementation subset, not cancellation on a deployed system under load.

## Recovery and concurrency

The main SQLite database uses DELETE journal mode and FULL synchronous transactions. A separate SQLite connection holds an exclusive transaction on the lease file for the runtime lifetime; another runtime fails busy. Process death releases the OS lock without deleting lock files or treating stale markers as permission. Database changes remain separate transactions. Directory entries are synced during initialization.

After every open, mutating calls are blocked until explicit `recover`. Recovery marks active work interrupted, preserves cancellation intent and reconciles no effects automatically. It conservatively counts time since the last running checkpoint, including downtime. An interrupted action with a known fixture effect can be verified without reexecution; an intent with no durable effect proof stays ambiguous and cannot be requeued. It can be cancelled. This is a synthetic guarantee, not exactly-once execution for arbitrary future tools.

Caller-supplied nonnegative timestamps must not precede the last durable accepted timestamp. They make tests deterministic but are not an authenticated clock. Production adapters must supply reviewed time/policy inputs, independently of request timestamps. Task execution limit: 32 dispatches and 600,000 ms; ordinary fixture effect deadline: 60,000 ms from intent. Approval waiting is excluded. Task-time, dispatch-limit, action-deadline and fixture-mismatch failures retain their category across restart. Budget exhaustion fails durably before further effect; already committed effects are not refunded.

## Scheduled project checks

The [project catalog](project-schedules.md) reserves the `schedule-` task prefix. Each project, generation and one-based position identifies one task. Admission writes the assignment, occurrence link, history and cursor in one transaction. The terminal transition saves the receipt and advances or stops the series together. Status reads never drive work. The shared lease serializes competing workers.

After a crash a queued occurrence still needs valid timing and authority. A running occurrence with no receipt is interrupted even though the check is read-only. This prevents a second dispatch after an uncertain completion. The separate sample worker below has its own recovery policy.

## Scheduled sample recovery

The [local actor](../crates/atomos-tasks/src/local/schedule.rs) creates the optional `report_schedule` table on the first explicit authorization. Opening a store alone does not install it. Each generation records the schedule, binding, number admitted, latest task reference and state. The latest generation is the only candidate for admission. The worker checks a deadline in its existing loop. No process or model is started to decide what is due.

The occurrence key uses a reserved namespace, generation and one-based position. The same SQLite transaction inserts the task and report plan and advances the schedule cursor. A cursor conflict rolls back all three changes. A crash after admission but before start leaves a queued occurrence. On open the worker cancels it and records the interruption before ordinary queue processing. Running work follows normal interruption handling. A saved completion must pass the report proof before the next occurrence. Review [timing and cancellation](ssh-workspace.md#scheduled-checks) before retrying anything.

## Synthetic attempt recovery

[Simulation](inference-architecture.md#offline-task-attempts) initializes a separate versioned store. Only that store adds the [attempt table and trigger](../crates/atomos-tasks/src/attempts.sql) in the initial schema transaction. No migration or reset is required for existing worker stores. The ordinary task action count and simulated call count are independent.

Opening the simulation checks the owner, limits and schema and performs task recovery. Leaving the running state closes any unsent reservation or suppresses any pending settled delivery in the same transaction. Unknown usage remains outstanding. The task stays interrupted or cancelled even if matching usage arrives later. Reopen a failed writer before relying on persisted status.

## Storage and trust

Linux canonical owner-private directory (0700), regular owner-private files (0600), one hard link, no symlink paths/sidecars; application/schema IDs, owner/policy, quick integrity and foreign keys checked on open. Unexpected WAL/SHM files are rejected. Main DB cap is 64 KiB to 256 MiB in 4 KiB pages, fixed at initialization. It does not bound rollback journal bytes, total filesystem use or free-space reserve. Those deployment controls remain required. No store reset, repair, forgetting, migration or automatic deletion interface is added.

Any SQL persistence/commit failure poisons the runtime: it will not report unconfirmed state or perform further actions. Reopening requires file/integrity checks and recovery. Same-UID/root modification, filesystem rollback, power-loss durability, backup deletion and privileged/network confinement are not solved by this library. No private AMG or inference journal is touched.

`events` provides at most 64 metadata transitions after a durable cursor, rejects future/invalid cursors and never resubmits work. `actions` returns at most 32 statuses, including committed-effect presence after cancellation. The worker exposes bounded state inspection through a Rust handle and local stdio process. Streaming, event expiry and bulk snapshots remain unimplemented.

## Validation and measurement

Synthetic store tests cover restart/idempotency, FIFO/exclusivity/capacity, exact fixture effects, false-success prevention, wait time, cancellation before/after effects, time/dispatch limits, rollback clocks, bounded cursors/redaction, invalid/cross-task inputs, private files, missing state and database-full poisoning. One parent actually kills a child at eight boundaries: before intent, after intent, inside an uncommitted effect transaction, after effect, after verification, after completion, and cancellation before/after effect. The ignored child-only helper is not an additional test. Tests use temporary synthetic data only.

The 30-trial cancellation test measures durable library acknowledgement. Process shutdown is tested separately. A07 under deployment load and power-loss recovery require independent evidence. The task crate declares Rust 1.77. Run [compiler checks](resource-budget.md#offline-checks) separately for the task crate, core and full workspace.

```bash
cargo test --locked --offline -p atomos-tasks --all-targets
bash scripts/benchmark-tasks.sh
```

The benchmark requires private persistent TMPDIR and reports 200 submissions/intents, 100 effects/verifications, 100 cancellations, one open/recovery sample, p50/p95/p99, process RSS, binary and apparent store bytes. Independent assertions require 100 completed, 100 cancelled, counter 100, 700 transition events and zero real calls. It is an initial measurement with no equivalent prior task engine or optimization claim. [Resource method](resource-budget.md).

The bounded service loop is implemented. The [workspace command](ssh-workspace.md) uses the existing submission key and reads saved results across disconnects. The [reviewed summary rule](ssh-workspace.md#learning-from-a-verified-outcome) lives in the workspace command and leaves the task receipt unchanged. Full deployment acceptance remains open.

## Real tool integration boundary

The [opt-in durable local worker](durable-local-tasks.md) uses a distinct store policy and immutable scoped requests, durable intent/receipts, pinned isolated processes, independent file/recovery verification and conservative interruption. The [report policy](durable-local-tasks.md#report-identity-and-policy) records an agent identity and decision in the existing plan transaction. The worker includes a redacted summary on report task responses. Synthetic mode is preserved. Local mode requires explicit setup and never resets or silently migrates the existing store. The runtime cannot plan from natural language, administer the host, call a model or change its own policies.

## Optional GitHub work

[GitHub delegation](github-work.md#phone-protocol) uses a separate queue with pinned issue and PR state, approval, local checks and optional draft verification. Repository association alone grants no execution.
