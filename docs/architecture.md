# Agent architecture

One always-running local agent on existing Linux, with one owner using authenticated HTTPS restricted to the LAN. CLI is maintenance. [Roadmap](agent-roadmap.md) | [State](../PROJECT_STATE.md).

| Component | Responsibility | Status |
| --- | --- | --- |
| Task/service runtime | Durable goals, action IDs, bounded queue, cancellation, restart reconciliation | Synthetic persistence/actor and opt-in durable local-file worker implemented; authenticated LAN adapter supports both modes |
| LAN web | Owner login, tasks, cancel/resume, activity and reconnect | Synthetic and scoped file actions implemented. Approval and knowledge controls pending |
| Executor | Local policy checks, bounded tools, mediated administration, verification/recovery | Isolated workspace tools and durable task/browser wiring implemented; administration pending |
| Learning | Scoped observations, consolidation, provenance, retention/derived deletion | Planned |
| Memory | SQLite/FTS5 identity, typed facts/relationships, source/revisions, retrieval/recovery | Foundations implemented; automatic learning planned |
| Local reasoning | Commands, reusable procedures, useful local model | Fixed sample command, offline count evaluation, [source review and correction preview](durable-local-tasks.md#shortfall-source-review). No model routing |
| External reasoning | Complete context binding, admission, approved transport, settlement | Offline fixtures and [one-use owner qualification](owner-auth.md#one-use-qualification) only. Runtime integration pending |
| CLI | Local/mock text, bounded session, memory administration | Implemented |

The [MVP contract](mvp-contract.md) defines the required state machine, action/approval persistence, work limits, browser semantics and verification gates. Initial implementation uses synthetic actions before real tools. The [HTTPS/PAM adapter](lan-web.md) owns the same actor directly; it adds no resident bridge.

## Task lifecycle

Submitting work assigns a durable identity. Reconnect reads existing state without resubmission; browser closure does not cancel a task. Explicit cancel prevents stale delivery and requests bounded shutdown. Restart reconciles interrupted work before retrying ambiguous effects. The [task library](task-runtime.md) and [worker/service](worker-service.md) implement the synthetic persistence/lifecycle subset. Synthetic browser behavior is implemented; explicit typed local-file execution is implemented separately; natural-language planning remains pending. Deployment details are private.

Keep web handling unprivileged. Separate administrative execution and external authority: unrestricted root cannot be claimed as confined by application checks. Protect SSH and recovery resources. Test bypass/failure cases on disposable hosts before enabling administration.

## Local command and scripted reasoning path

In local mode, the browser pairs a goal with the typed `sample_report` request. The [compiled capability registry](durable-local-tasks.md#report-identity-and-policy) matches the typed request and evaluates the complete goal before queueing. The worker uses the same definition when revalidating the stored decision. The isolated tool chooses a fixed filename and checks its contents against the bundled sample. The coordinator verifies the saved receipt with a fresh read. Inspection of a completed task uses the durable result.

The local web adapter requires the authenticated owner configuration to match the worker's store owner. The worker records a [task-scoped report decision](durable-local-tasks.md#report-identity-and-policy) with the request and revalidates it before intent, launch and resume. The decision and the execution outcome remain distinct. Explicit [mock mode](inference-architecture.md#scripted-report-proposals) supplies one typed read proposal to this decision. The runtime owns the target, identity and limits. The executable receives only the existing sample read operation. External reasoning requires separate qualification.

Resolve the fixture identifier in trusted code. Accept only a bounded, typed proposal. Record the decision and task identity even for refusals. The existing worker records intent, executes and independently verifies an allowed action. Show the route, source, outcome and usage status to the owner. Treat sending tool evidence back to a provider as a fresh disclosure decision.

The [offline attempt simulation](inference-architecture.md#offline-task-attempts) commits a task-bound reservation before a simulated send in a dedicated SQLite store. The send marker makes usage uncertain until settlement. Recovery never sends or delivers work. Existing report flows and replay journals remain independent. The [offline provider library](inference-architecture.md#offline-provider-exchange) uses this simulation and the core SSE decoder. Only the test harness supplies the peer. No adapter runs inside the web service. The separate [owner command](owner-auth.md#one-use-qualification) handles one fixed external request and passes bounded response bytes to the provider crate's decoder binary. General task integration requires its own authorization and accounting.

## Learning and persistence

Interactions/verified outcomes feed bounded learning queues. Host/network observations follow configured scope. Separate rotating raw evidence from graph assertions, procedures and task metadata. Keep source, time, confidence, sensitivity, retention and derivation links. Data/model output never grants authority.

Serialize writes through typed interfaces; short transactions must not cross inference or external actions. Keep SQLite/FTS5 until equivalent measurements justify replacement. Retain necessary migration/integrity compatibility for existing stores without removed disclosure interfaces.

## Boundaries

Only approved external paths may disclose context or invoke inference. Subprocesses, package managers and remote mounts also need enforcement. Credentials stay outside memory/task output/accounting. No public service, idle remote inference or automatic model training. [Security](threat-model.md), [inference](inference-architecture.md).

## Local tool process

The [Scoped file executor](local-tools.md) is a one-request Rust process with mandatory openat2, Landlock V3 and seccomp, typed filesystem operations, explicit quotas, recoverable writes and read-only aggregate inspection. The [opt-in durable worker](durable-local-tasks.md) launches the pinned ELF through pipes after committing scoped intent. Child entry clears capabilities/descriptors and binds process death to its parent; mandatory kernel isolation still follows. Its direct SDK is read-only verification infrastructure, not an isolation boundary. Service administration remains unimplemented.
