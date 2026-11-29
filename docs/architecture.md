# Agent architecture

One always-running local agent on existing Linux, with one owner using authenticated HTTPS restricted to the LAN. CLI is maintenance. [Roadmap](agent-roadmap.md) | [State](../PROJECT_STATE.md).

| Component | Responsibility | Status |
| --- | --- | --- |
| Task/service runtime | Durable goals, action IDs, bounded queue, cancellation, restart reconciliation | Synthetic persistence, bounded actor and local supervised process implemented; synthetic HTTPS/PAM LAN adapter implemented |
| LAN web | Owner login, synthetic tasks/actions, cancel/resume, activity and reconnect | Implemented for synthetic work; approvals/knowledge controls unavailable |
| Executor | Local policy checks, bounded tools, mediated administration, verification/recovery | Isolated workspace tools implemented separately; task/browser wiring and administration pending |
| Learning | Scoped observations, consolidation, provenance, retention/derived deletion | Planned |
| Memory | SQLite/FTS5 identity, typed facts/relationships, source/revisions, retrieval/recovery | Foundations implemented; automatic learning planned |
| Local reasoning | Commands, reusable procedures, useful local model | Commands implemented; autonomous procedures/models planned |
| External reasoning | Complete context binding, admission, approved transport, settlement | Offline foundations implemented; production integration planned |
| CLI | Local/mock text, bounded session, memory administration | Implemented |

The [MVP contract](mvp-contract.md) defines the required state machine, action/approval persistence, work limits, browser semantics and verification gates. Initial implementation uses synthetic actions before real tools. The [HTTPS/PAM adapter](lan-web.md) owns the same actor directly; it adds no resident bridge.

## Task lifecycle

Submitting work assigns a durable identity. Reconnect reads existing state without resubmission; browser closure does not cancel a task. Explicit cancel prevents stale delivery and requests bounded shutdown. Restart reconciles interrupted work before retrying ambiguous effects. The [task library](task-runtime.md) and [worker/service](worker-service.md) implement the synthetic persistence/lifecycle subset. Synthetic browser behavior is implemented; real task execution remains pending. Deployment details are private.

Keep web handling unprivileged. Separate administrative execution and external authority: unrestricted root cannot be claimed as confined by application checks. Protect SSH and recovery resources. Test bypass/failure cases on disposable hosts before enabling administration.

## Learning and persistence

Interactions/verified outcomes feed bounded learning queues. Host/network observations follow configured scope. Separate rotating raw evidence from graph assertions, procedures and task metadata. Keep source, time, confidence, sensitivity, retention and derivation links. Data/model output never grants authority.

Serialize writes through typed interfaces; short transactions must not cross inference or external actions. Keep SQLite/FTS5 until equivalent measurements justify replacement. Retain necessary migration/integrity compatibility for existing stores without removed disclosure interfaces.

## Boundaries

Only approved external paths may disclose context or invoke inference. Subprocesses, package managers and remote mounts also need enforcement. Credentials stay outside memory/task output/accounting. No public service, idle remote inference or automatic model training. [Security](threat-model.md), [inference](inference-architecture.md).

## Local tool process

The [Step 4a executor](local-tools.md) is a one-request Rust process with mandatory openat2, Landlock V3 and seccomp, typed filesystem operations, explicit quotas, recoverable writes and read-only aggregate inspection. It is not launched by the current web/worker. Its direct SDK is not isolated. The future launcher must clear listener capabilities and inherited descriptors; durable intent/reconciliation must precede real dispatch. Service administration remains unimplemented.
