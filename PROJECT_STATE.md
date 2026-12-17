# AtomOS current engineering state

**AtomOS provides project continuity and a verified sample worker for one Linux owner.** An authorized session can reopen [project records](docs/project-memory.md) and inspect unfinished work without a running service. The separate [sample workspace](docs/ssh-workspace.md) can recover evidence for an accepted check without repeating it. This page describes source capabilities. See the [proposed next step](docs/agent-roadmap.md#immediate-next-step) for the next implementation increment.

[Roadmap](docs/agent-roadmap.md) · [Release contract](docs/mvp-contract.md) · [Operations](docs/linux-cli-deployment.md)

## Proposed workspace

The [active OpenSpec change](openspec/changes/design-project-conversation/proposal.md) defines a private, single-owner browser workspace. Each new project binds to Git and keeps one continuous local conversation. Provider sessions are replaceable. OpenAI is the first planned adapter. The [offline comparison](docs/provider-feasibility.md) exercises synthetic provider replacement, shared admission and recovery. It establishes no live entitlement or authoritative capacity signal. The [interactive preview](prototype/README.md) demonstrates one in-memory conversation per fictional project, a decision with evidence, and simulated usage controls. It has no connection to an account, task store or repository. Browser persistence and deployment remain proposed.

The [workspace release contract](docs/workspace-release.md) defines unattended ownership, the access boundary, admission limits and recovery checks. The [private HTTPS entry library](docs/linux-cli-deployment.md#private-browser-entry) supports readiness and optional [owner sessions](docs/linux-cli-deployment.md#owner-sessions). The next increment is service isolation and recovery with a disposable worker. The current service has no new listener, repository authority or general-purpose scheduler.

## Implemented scope

| Component | Available | Remaining boundary |
| --- | --- | --- |
| [HTTPS entry](crates/atomos-entry/src/lib.rs) | Disabled by default. Explicit private binding, readiness and optional login, scoped session check and logout with a separate Linux PAM helper. | No web launcher, project data, event stream, worker connection, installed policy or service activation. |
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

## Specification foundation

[Engineering specifications](docs/specifications.md) use the pinned OpenSpec CLI and project-scoped Codex integration. Ten public contracts cover project continuity, private drafts, conversation review, specification handoff, work links, criterion evidence, draft interchange, the sample workspace, local display cards and instance binding. The opt-in [project specification command](docs/project-specifications.md) binds a stable selection, supports stopped logical recovery and stores bounded, versioned drafts under a separate graph subject. It checks generation and revision, supports forgetting and preserves the existing schema. [Conversation review](docs/conversation-review.md) accepts a client-selected intent, clarifies incomplete fields and records a separate approval or rejection against the exact saved revision and source. The trusted client handles general language and owner consent. There is no transcript import or implied execution grant. The optional [specification handoff](docs/specification-handoff.md) resolves selected revisions against a fresh disclosure list. It distinguishes pending decisions, reviews recorded since selection and open work. [Work links](docs/specification-work-links.md) bind open work to exact draft revisions. Changed records leave stale links until explicit removal. [Criterion evidence](docs/criterion-evidence.md) supports two exact sample checks. An explicit local request rechecks the original worker receipt and distinguishes an unmet criterion from an unavailable proof. [Draft interchange](docs/draft-interchange.md) compares one restricted or full OpenSpec snapshot with the retained base and current draft. Applying a change requires separate confirmation. Archive and reactivation create new revisions. General Markdown import and arbitrary criterion evaluation remain outside the supported subset.

The optional [instance read](docs/instance-interaction.md) links the source policy into `atomos-project` under `instance-read`. Explicit enrollment, an independently pinned SSH channel and a one-use signed challenge support only the open-work index. The default build, graph schema, task registry and worker remain unchanged. Other operations have no such binding. Enrollment and installation remain separate owner decisions.

The [scratch helper](docs/storage-lifecycle.md) scopes temporary OpenSpec test data and reports active or abandoned jobs. Production retention, project deletion, releases and recovery are unchanged. No cleanup daemon is installed.

## Candidate validation

The [reviewed baseline](https://github.com/idmfrank/atomos/commit/78de0df12d9fce67f7dd6a8af65a02484375e2cc) provides the isolated readiness library. The [entry tests](crates/atomos-entry/src/tests.rs) use ephemeral loopback sockets, private test identities, a synthetic password verifier and a simulated missing address. The [PAM fixture](crates/atomos-entry/pam/test.py) uses Linux-PAM with a disposable module and policy. Real account verification, service lifetime and restart testing remain open. See [scope and limits](docs/resource-budget.md#https-entry-checks). The [prototype checks](prototype/model.test.js) exercise simulated behavior. The simple layout is the design direction. Test decision comprehension separately at qualification. The [provider fixture](scripts/test-provider-access.py) replays a fixed stream through the existing decoder and models selected Codex events, cancellation and usage holds in a disposable store. See [commands and limitations](docs/resource-budget.md#provider-access-experiment). Use the [integrated fixture](scripts/test-project-journey.py) for project continuity and a compatible release for recovery.

[Qualification remains open](docs/integrated-qualification.md#release-gaps). The current workspace cannot meet the proposed useful-work corpus. Broader usability evaluation, independent transport checks, sustained load, hardware failure testing and release review remain outstanding. No production enrollment, hosted jobs or live inference are included.

## Operations and remaining gates

Preserve SSH, release recovery, owner data, graph revisions, existing task policies, strict and extended replay, account identity, consumed approvals and all uncertain usage. Never silently initialize or replace an existing store. Use a separate private checkout for validation. Keep deployment evidence private. Human review precedes runtime merge and installation. The full acceptance suite remains open.
