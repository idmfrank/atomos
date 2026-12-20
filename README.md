<h1><img src="assets/atomos.svg" width="320" alt="AtomOS"></h1>

**AtomOS keeps project decisions, unfinished work and verified results on a Linux host you control.** Return to a project, see what changed and pick up where you left off.

**Available today.** An authorized ChatGPT or Codex session can use SSH to read selected records and check supported tasks. The sample worker can continue after disconnect. This path needs no resident model or web service.

**Git-bound projects.** The optional [local catalog](docs/git-projects.md) creates a checkout and local Git origin or verifies an existing checkout. A branch or display-name change keeps the project ID. Enable [local project history](docs/project-history.md) to post a message, reconnect from another client and search or correct earlier work. Existing notes stay separate. Hosted provisioning and browser creation remain future work.

**Offline provider replay.** [Try a simulated turn](docs/project-provider.md) in a disposable project. Review one selected message, inspect a labeled OpenAI fixture reply, cancel it or choose a deterministic replacement. Nothing leaves the catalog process for inference.

**From conversation to specification.** [Review an OpenSpec change](docs/project-changes.md) from one selected owner message. Keep the draft private, inspect the four proposed files and authorize a local write separately. Verify the files without running the proposed tasks.

**Assign local work.** The optional [project worker](docs/project-execution.md) can publish and check an approved OpenSpec change or check catalog health after you disconnect. A separate worker invocation runs the queue. A simulated outside request pauses only the affected task. No network access or standing schedule is enabled.

**Schedule a check.** In a disposable project catalog, [set a time and a run count](docs/project-schedules.md), then leave an independent worker running. Come back to the saved results or cancel the remaining checks. A missed window stops the series for review. This feature is opt-in and installs no service.

**Try owner access.** The optional [HTTPS owner page](docs/linux-cli-deployment.md#owner-page-trial) checks a local Linux account. It has no project or model access. The [qualification checklist](docs/workspace-qualification.md) distinguishes working local commands, browser trials and the gates for live responses.

**Proposed workspace.** [One continuous conversation per Git project](openspec/changes/design-project-conversation/design.md) brings messages, decisions and local actions together in a private browser interface. Choose a project and ask “Where did we leave off?” Open details only when needed. AtomOS would own the history, with OpenAI as the first planned provider. The production browser and provider integration are design targets. The [offline evaluation](docs/provider-feasibility.md) explains when the interface should show a pause. Live inference and automatic resumption remain disabled.

**Assign work and step away.** The [workspace plan](docs/workspace-release.md) calls for accepted tasks and scheduled jobs to continue without an open browser. Assigned work on the instance and its bound repository should run without repeated approvals. When outside access is missing, hold that step, show one request and let independent work continue. The [private HTTPS foundation](docs/linux-cli-deployment.md#private-browser-entry) enforces port 443. The [owner session library](docs/linux-cli-deployment.md#owner-sessions) supports a designated Linux account in isolation. The [isolation rehearsal](docs/linux-cli-deployment.md#disposable-service-rehearsal) checks that a scheduled sample finishes after logout and entry shutdown. No browser service starts with the worker.

[Current state](PROJECT_STATE.md) · [Architecture](docs/architecture.md) · [Roadmap](docs/agent-roadmap.md) · [Release criteria](docs/mvp-contract.md)

## Try the workspace preview

Open [prototype/index.html](prototype/index.html) from a local checkout. A sample catalog needs your decision. Inspect the evidence, compare two approaches and switch projects without opening another thread. Try a usage pause from **Prototype**. The [walkthrough](prototype/README.md) explains the controls. This offline demo uses fictional data, keeps changes in one tab and resets on reload.

## How AtomOS works in 30 seconds

[![Animated walkthrough of a sample project from the initial decision to the verified result](assets/how-it-works.svg)](assets/atomos.mp4)

[Watch or download the silent MP4](assets/atomos.mp4?raw=true) · [Read the steps](#what-you-can-do-today)

## What you can do today

| You want to… | Use | What comes back |
| --- | --- | --- |
| Resume a project | [`atomos-project`](docs/project-memory.md) | Selected decisions with reasons and sources, open work and a suggested next action. Works with the worker stopped. |
| Revise a private requirement | [Optional project drafts](docs/project-specifications.md) | The selected requirement, acceptance criterion and source, with an exact revision for the next edit. |
| Review an external edit | [OpenSpec interchange](docs/draft-interchange.md) | Compare a returned requirement with the original and current draft, resolve conflicts and confirm the exact change. |
| Resume a review in another chat | [Selected specification handoff](docs/specification-handoff.md) | Which requirements still need a decision, which reviews changed since selection and which selected items remain open. |
| See which work addresses a requirement | [Work links](docs/specification-work-links.md) | Which open items refer to the current version and which relationships need review. |
| Check an acceptance criterion | [Sample evidence](docs/criterion-evidence.md) | The worker confirmed nine of twelve records. The export missed its target and the failure was correctly flagged. |
| Review a requirement in chat | [Conversation review](docs/conversation-review.md) | Questions for missing details, a proposal, and an optional owner decision tied to the saved revision. |
| Check a result after disconnecting | [`atomos-workspace`](docs/ssh-workspace.md) | The verified result for the original task key. The only registered check reads a fixed sample report. |

For example, you decide to stage an export before release and leave a review of the export totals open. In a later authorized session, ask *Why did we choose staging, and what still needs attention?* The session can open the project, read the [handoff](docs/project-memory.md#session-handoff) and compare it with the full open list. A current handoff can omit work added later. Starting a chat alone retrieves nothing.

A work item records intent. Closing it records your decision. Neither operation runs a task. Submit the sample check separately and keep its task key. The supervised worker can finish after you disconnect. Query that key later to see the verified receipt without repeating the read. The export failed because only 9 of 12 records arrived. The check succeeded because it verified that shortfall.

**Picking up where you left off?** A saved briefing can be current even if new work was added later. Ask for a fresh open list as well. The [cross-session walkthrough](docs/integrated-qualification.md) shows how to check both and verify a result without running the task again.

## Give your instance its own identity

With the optional [signed project read](docs/instance-interaction.md), you can tell which open-work keys came from a fresh request to the instance you enrolled. A saved briefing stays saved context. Recommendations remain assistant proposals. The adapter requires separate setup on Linux.

The [wordmark](assets/atomos.svg) and [symbol](assets/atomos-mark.svg) identify AtomOS. Your instance can have a completely different name, portrait, personality, color and frame. No product badge is required.

The optional [avatar framework](docs/instance-avatars.md) turns a private profile and a square PNG into a self-contained card you can open offline. It changes presentation only. Keep personal profiles, images and exported cards outside the repository.

## Try it offline

Use a prepared Linux checkout with Rust 1.95, a C compiler, pkg-config, SQLite development files with FTS5, Python 3 and locked dependencies already cached. Run as a regular user. These checks use temporary synthetic data.

```bash
cargo build --locked --offline --release -p atomos-tasks --features local-tools --bin atomos-project
ATOMOS_PROJECT_BIN="${CARGO_TARGET_DIR:-target}/release/atomos-project" python3 -I scripts/test-project.py
```

Try the [disposable project walkthrough](docs/project-memory.md#try-a-disposable-project) to save a decision and reopen it in another process. No service installation or credentials are needed.

For the worker, prepare the [frozen test references](docs/resource-budget.md#offline-checks) and run `bash scripts/test-local-tasks.sh`. The sample contains 9 of 12 expected records. The worker verifies that finding with one local read and zero model calls. It can also run the [reviewed procedure](docs/ssh-workspace.md#reusable-procedure) on an [opt-in schedule](docs/ssh-workspace.md#scheduled-checks), [prepare a question for review](docs/ssh-workspace.md#review-before-sharing) and [propose showing the missing count](docs/ssh-workspace.md#learning-from-a-verified-outcome). The owner decides whether to adopt the summary change. The original receipt stays intact.

## Specifications and interaction evidence

AtomOS uses [OpenSpec for engineering](docs/specifications.md). Developers can check public requirements against the existing [project](openspec/specs/project-continuity/spec.md), [draft](openspec/specs/project-specifications/spec.md), [review](openspec/specs/conversation-review/spec.md), [handoff](openspec/specs/specification-handoff/spec.md), [work link](openspec/specs/specification-work-links/spec.md), [evidence](openspec/specs/criterion-evidence/spec.md), [interchange](openspec/specs/draft-interchange/spec.md), [worker](openspec/specs/sample-workspace/spec.md), [instance](openspec/specs/instance-binding/spec.md) and [avatar](openspec/specs/instance-presentation/spec.md) behavior. The host needs no OpenSpec service or Node.js installation for everyday work.

The [offline Rust experiment](docs/specifications.md#offline-draft-experiment) shows how a selected requirement can become a reviewable document. A valid specification grants no permission. With the optional [private draft command](docs/project-specifications.md), you can save one requirement and its acceptance criterion, return in another session and revise the exact version you read. You can also [recover a stopped project](docs/project-specifications.md#stopped-recovery) under its original root. In [a review conversation](docs/conversation-review.md#example-conversation), the assistant selects the relevant fields. AtomOS checks for gaps and records your explicit approval or rejection against the saved version. Neither decision starts a task. The [interaction guide](docs/instance-interaction.md) explains when a statement can be attributed to a host and when it comes from saved context or the assistant.

## Development and operations

- [Engineering guide](AGENTS.md) and [offline checks](docs/resource-budget.md#which-checks-run-when) cover testing and publication. Run affected checks locally. GitHub Actions is reserved for manual privileged deployment checks.
- [Storage lifecycle](docs/storage-lifecycle.md) covers private temporary jobs, stale reports and protection of persistent records.
- The [Linux operations guide](docs/linux-cli-deployment.md) covers supervision, backups and rollback. A merge leaves existing installations unchanged.
- [Security and authority](docs/threat-model.md) explains what may leave the host. A stored note or proposal grants no permission. Keep private records, credentials and deployment details out of public artifacts.
- The [maintenance CLI](docs/cli-session-contract.md), [offline reasoning fixtures](docs/inference-architecture.md) and [owner utility](docs/owner-auth.md) are separate from everyday project work. Each [plan check](docs/owner-auth.md#plan-completion-check) or [terminal observation](docs/owner-auth.md#terminal-observation) requires a separate owner decision. The [official OpenAI SDK](docs/inference-architecture.md#openai-sdk-adapter) assembles streamed text and the final plan response. AtomOS compares them with the original completion and checks the answer and usage in Rust. [Rejection codes](docs/owner-auth.md#plan-response-diagnostics) distinguish notice placement, count, type, restrictions and fields without exposing the reply. The [SDK qualification](docs/owner-auth.md#one-use-sdk-qualification) has its own one-use approval. [Usage recovery](docs/owner-auth.md#usage-recovery-qualification) preserves a closed attempt and requires a fresh owner decision. [Project replay](docs/project-provider.md#pause-and-resume) resumes unsent work on a simulated capacity check. The [metadata compatibility preview](docs/owner-auth.md#metadata-compatibility-qualification) checks the exact sealed rejection and shows the fixed request and cumulative limits offline. Only a fresh owner decision can authorize a single send. Project chat remains offline. Preserve account identity, consumed approvals and unresolved usage.
