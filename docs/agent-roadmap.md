# Hybrid execution and memory roadmap

Qualify [project intake](project-intake.md) through the intended client. Verify the receipt against the saved request, repeat after renewal and confirm no worker assignment. Execution approval, cancellation and results remain separate milestones.

Qualify [task progress](renewable-discovery.md#read-project-progress) on the intended phone. Compare individual outcomes to the workspace panel before and after token expiry. Keep submission, cancellation and access to evidence separate.

For the optional [workspace selection](renewable-discovery.md#automatically-include-new-projects), separately verify a fresh grant and the actual phone result against the private operator review. A sample and a real list can have the same count.

Next qualify [client renewal and phone access](renewable-discovery.md) on one disposable selection. Verify the intended client after expiration, reconnect and withdrawal before enabling selected real projects. Qualify the optional restricted inbox independently.

**Current priority.** Verify [private client connectivity](private-execution.md#connection-and-handoff-gates) with the intended client before adding remote execution. Reuse the existing queue. The next acceptance test requires zero routine operator sessions, including approval and recovery from a transport disconnect. Keep other clients and the private inbox working during migration.

Exercise [verified fast-forwards](github-publication.md#automatic-merging) in a private project. Treat a successful read of an existing merge separately from a new write. Test [successive assignments](github-publication.md#continuing-from-a-verified-merge) across restarts. Importing unrelated upstream changes and resolving conflicts automatically remain future work.

[Local plan execution](project-workspace.md#local-project-tasks) covers bounded inspection, documentation and automatic verification of supported results. Extend it with independent runtime checks and verified changes for additional file types. Each new operation needs an explicit effect boundary and a way to distinguish a failed test from an unavailable test.

[Inbox requests](issue-inbox.md#when-an-issue-closes) have a separate lifecycle from execution. A saved task appears before a build starts. Automatic closure covers verified application previews, project lookups and dismissals. Broader work needs a trusted completion record linked to the original request.

[Program repair](offline-program.md#workspace-repair) covers repeatable wrong outputs during a first build. [Program revisions](offline-program.md#workspace-revisions) cover follow-up requests for local computations. Next run a blind revision and record each intervention, then verify delivery from the workspace. Keep broader source editing and automatic usage recovery separate from first-build verification.

[Collection repair](project-workspace.md#repair-a-collection) covers a missing browser store and recurring loss after a database repair. Test the standalone file in the target browser and confirm recovery after closing and reopening the app. Broader revisions still need a way to select affected tasks, prove a failure and independently test the proposed changes across application types.

The [local collection](project-workspace.md#offline-card-collections) path exercises direct assignment from the conversation. Keep testing unfamiliar requests outside the collection renderer. The conversation now delivers the checked app and its files. Track intervention, owner acceptance and whether downloaded data survives reopening in the target browser.

Follow the [project-builder acceptance order](mvp-review.md#remaining-work-for-the-project-builder-mvp). Repeat the [workspace program path](offline-program.md#workspace-builds) with unseen checks and a recoverable defect. Keep [issue intake](issue-inbox.md) and [remote selection](issue-inbox.md#choose-a-project-remotely) optional and separate from publishing.

Today an owner can reach a Linux host from an authorized ChatGPT or Codex session over SSH. The opt-in [browser workspace](project-workspace.md) implements parts of the [project conversation design](../openspec/changes/design-project-conversation/design.md). A project has one conversation across devices and provider sessions. Keep the existing command path available for maintenance and recovery.

[State](../PROJECT_STATE.md) · [Architecture](architecture.md) · [Acceptance](mvp-contract.md) · [Validation](resource-budget.md)

## MVP definition

A returning owner can see what changed, what still needs a decision and why. An authorized session can recover the last verified result without replaying work. Accepted tasks and scheduled work continue after the last browser disconnects. Assigned repository and host work should require zero routine access prompts. An uncovered outside effect waits for one scoped decision. Local operations must remain useful with inference disconnected. Evaluate the proposed workspace separately from the current [release gates](mvp-contract.md#acceptance-gates).

Use the [MVP review](mvp-review.md) to distinguish supported paths from the next acceptance test. Prioritize a fresh project that can reach a checked preview without an operator preparing implementation files.

[Local results](git-projects.md#project-documentation) should be useful before GitHub setup. Exercise a local build and preview, then link for a subsequent publication. Treat the README, specifications and any approved screenshots as part of the result to verify.

Test a previously private README and a fresh linked assignment through [delivery](github-publication.md#verified-readme-delivery). Verify remote bytes and the inbox decision independently, including a failed readback and recovery without another push.

## Application delivery

[Review and accept](workspace-work.md#private-browser-review) the latest checked single-file application in its project. For an eligible linked repository, verify automatic delivery after closing the browser by comparing the [verified GitHub commit](github-publication.md#accepted-applications) with the reviewed build. Exercise a change request and an interrupted delivery independently. Publishing a branch does not deploy or host the application.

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
| 16c | [Interactive prototype](../prototype/README.md) using synthetic data | Can the owner find the next decision and understand the trade-offs in one view? |
| 16d | [Release contract](workspace-release.md), [admission](resource-budget.md#workspace-admission) and [migration](linux-cli-deployment.md#workspace-migration-and-rollback) | What must be verified before implementation and release? |
| 17 | Private HTTPS and local owner sessions | Is the browser isolated from worker lifetime and SSH recovery? |
| 18 | Verified Git binding and project creation | Can an interrupted creation be reconciled without duplication? |
| 19 | One persistent conversation per project | Can a fresh client recover the right project without resubmitting? |
| 20 | First provider behind the adapter | Can it stay inside disclosure and spending limits, including during interruption? |
| 21 | Conversational OpenSpec changes | Can the owner distinguish intent, publication, execution and evidence? |
| 22 | Repository and host execution | Are covered operations autonomous and outside effects held before dispatch? |
| 23 | Unattended scheduling and recovery | Does work survive disconnection, waits and restart without duplicate effects? |
| 24 | Integrated qualification | Do the reviewed release gates pass with independent evidence? |
| 25 | Project conversations | Can a signed-in owner return to the right history and control provider access? |
| 26 | [Local project work](workspace-work.md) | Can an owner inspect a pinned revision and recover independently verified local work after disconnecting? |
| 27 | [Implement a rule](workspace-work.md#implement-a-rule) | Does the worker install only tested code and recover the same report without a browser? |
| 28 | [Review a ChatGPT proposal](workspace-work.md#review-a-chatgpt-proposal) | Can a single approved send produce a tested local function without giving the model repository access? |
| 29 | [Update existing functions](workspace-work.md#update-an-existing-function) | Can local and provider edits preserve all prior cases, leave files unchanged on failure and recover after a lost completion receipt? |

## Immediate next step

**Optional [server vault](server-vault.md).** Verify dedicated account and web identities, hardware protection, disposable credentials, manual fallback and recovery before enrollment. Keep approval independent of unlock.

**Step 49 · [Browser planning and task status](workspace-work.md#assisted-planning).** Check the project task list, a recovered preview, decline and one private proposal. Verify the installed client isolation and account binding before a live review. Leave implementation off.

**Step 48 · [Resume planning](workspace-work.md#assisted-planning).** Check a saved request after status questions. Confirm that supported work stays local and that a broader request reaches private review with only the intended text. Verify a new proposal separately before any assignment.

**Step 47 · [Project status](project-workspace.md#everyday-workflow).** Read the next action from the conversation. Check that a status question consumes no send and leaves the current question intact. Broader language understanding remains separate work.

**Step 50 · [Written deliverables](workspace-work.md#written-deliverables).** Verify one draft across related tasks, local document checks and a scoped commit. Read the content against each saved criterion before acceptance.

**Step 44 · [Assisted application builds](workspace-work.md#assisted-application-builds).** Check that a saved plan outside local coverage can become a tested local branch using one reviewed design. Repeat with unrelated inputs and the same worker. Confirm the resulting app meets the original requirements before any publication.

**Step 43 · [Automatic planning handoff](workspace-work.md#assisted-planning).** Verify that a new compound request reaches the isolated planner without selecting a task or copying a response. Check one separate owner-reviewed live proposal after offline acceptance. Evaluate its completeness before considering implementation.

## Supported workflows

**Step 40 · [Local application assignment](workspace-work.md#build-a-local-expense-tracker).** Verify one saved five-task plan through a disconnected worker, test the resulting application and reconcile the local branch after interruption. Check the installed workspace separately. Broader implementation and application publication need independent acceptance.

**Step 39 - [Clarify a saved plan](workspace-work.md#clarify-a-saved-plan).** Verify an existing proposal in a disposable project, reconnect between decisions and inspect the durable task list. Before general implementation, verify owner answers and task saving in the deployed conversation. Keep the execution and publication boundary separate.

**Step 38e · [Recover after unknown project usage](offline-executor.md#unknown-project-usage).** Test an offline owner acknowledgment and a separately reviewed new task with a disposable account. Verify the installed reader and prior receipt before any real acknowledgment. Assess live planning separately.

**Step 38c · [Handle fragmented and missing replies](offline-executor.md#missing-replies).** Qualify free-text streams at the event boundary and preserve usage on failure. Review any future live planning turn separately after the offline checks. Never reuse a closed decision.

**Step 38 · [Route requests and rehearse Codex planning](workspace-work.md#assisted-planning).** Keep clear rules local. Preserve compound goals for assistance and test a single structured proposal in isolation. Before any live trial, review the selected text, account limits and disclosure policy. Qualify plan quality separately before connecting review to durable project tasks.

**Step 37 · [One conversation per project](project-workspace.md).** Describe a goal, answer the local planner, check the behavior, approve a plan and follow an assigned task without filling out a specification. Keep live sharing explicit and preserve the repository boundary.

**Step 34 · [Project GitHub publisher](github-publication.md).** Check multiple unattended deliveries under one private GitHub App binding with disposable Git fixtures. Check assignment scope, stale jobs, conflicting branches, lost replies, restart and conversation receipts. Qualify the isolated publisher and an owner-selected remote separately before enabling the timer. Repository onboarding and base synchronization remain separate work.

**Step 33 · [Scoped Codex fallback](offline-executor.md#one-project-task).** Verify a supported local rule bypasses inference, then rehearse one reviewed prompt for a waiting task. Check the saved usage, provider attribution, generated tests and local branch. Exercise refusal, stale scope, limits and uncertain delivery offline.

**Next · Demonstrate useful work.** Exercise a real owner project from the first question through a verified GitHub branch. Close the browser during work, reconnect and check the recorded tests. Address remaining gaps in general implementation, usage-aware resumption and repository onboarding. Track the separate [release gates](mvp-contract.md#acceptance-gates).

**MVP direction.** Connect each project to a selected GitHub repository. Turn conversation into OpenSpec changes and durable tasks. Let the worker test a candidate, publish authorized commits and link results in the conversation. Keep the interface focused on decisions and progress. Pause on usage limits and resume only with fresh evidence and valid authority. The offline check grants none of these permissions.

## Delivery checks

Keep the [simple prototype layout](../prototype/README.md) and implement private access in small increments. Use the [release checks](workspace-release.md#release-checks) before promoting any behavior.

1. **17a · Private entry.** The [readiness library](linux-cli-deployment.md#private-browser-entry) and [isolated checks](resource-budget.md#https-entry-checks) are in source. A separate [owner page](linux-cli-deployment.md#owner-page-trial) can be built for qualification. Installation is separate.
2. **17b · Owner sessions.** [Scoped login and logout](linux-cli-deployment.md#owner-sessions) are available in source. Test authentication with disposable identities. No project data is served.
3. **17c · Service isolation.** The [disposable rehearsal](linux-cli-deployment.md#disposable-service-rehearsal) checks unattended completion, logout, independent crash recovery and intake rollback. Installation, real account checks, continued operation after the user manager exits and reboot remain [activation gates](linux-cli-deployment.md#activation-requirements).

**Step 18 · Local Git binding.** The [project catalog](git-projects.md) supports a private checkout and local bare origin, verifies existing repositories and reconciles interrupted creation. Keep hosted repository identity, remote writes and browser activation under separate review.

**Step 19 · Local conversation.** The [opt-in command](project-history.md) keeps one history per verified project. Independent readers can recover a lost reply, navigate earlier entries and see later corrections. Keep the data private until browser authorization and recovery checks pass.

**Step 20 · Offline provider adapter.** The [project replay](project-provider.md) uses one reviewed message revision with a fixed OpenAI stream or deterministic substitute. It persists synthetic holds and suppresses stale or cancelled replies. Keep live requests behind the [qualification gates](provider-feasibility.md#before-a-live-integration).

**Step 21 · Conversational OpenSpec changes.** The [local command](project-changes.md) saves one structured draft against a selected owner message. It checks the reviewed revision and Git base before writing four authorized artifacts. File verification and task evidence remain separate.

**Step 22 · Assigned repository and host work.** The [opt-in worker](project-execution.md) can finish one reviewed change and check catalog health without routine prompts. An outside notification is simulated. Real remote and privileged operations require their own controlled executors and qualification.

**Step 23 · Unattended scheduling and recovery.** The [project scheduler](project-schedules.md) can run finite catalog checks after the submitting process exits. Disposable tests cover duplicate triggers, interruptions, two due times, clock boundaries, cancellation and progress during a wait. A transient supervisor exercises process restart.

**Step 24a · Integrated qualification.** The [qualification checklist](workspace-qualification.md) ties the synthetic project journey and owner page to A01–A13. Validate HTTPS, the actual OS account, logout and rollback independently in a bounded trial. Keep the installed worker independent.

**Step 24b · Provider connectivity.** The [standalone owner check](owner-auth.md#plan-completion-check) tests a single fixed completion after model discovery. Separate successful inference from request correlation, quota evidence and approval to send. A [terminal observation](owner-auth.md#terminal-observation) can report the fixed answer separately when an intermediate event is unfamiliar. Test the [official SDK adapter](inference-architecture.md#openai-sdk-adapter) offline with synthetic responses. A [single SDK qualification](owner-auth.md#one-use-sdk-qualification) requires a fresh owner decision after the exact prior rejection. A [usage recovery review](owner-auth.md#usage-recovery-qualification) requires independently checked capacity and a separate one-use decision. Test automatic resumption of unsent work with [synthetic signals](project-provider.md#pause-and-resume). Keep the project provider offline until independently qualified.

**Step 24c · SDK response handling.** Exercise the [SDK plan adapter](inference-architecture.md#openai-sdk-adapter) against synthetic streams. Require one normalized answer, matching identity and valid reported usage. Check failures, inert metadata and interruptions without replaying live attempts.

**Step 24d · Final response and diagnostics.** Use the pinned SDK to assemble the answer. Check contradictory or missing evidence, first failures and [private rejection codes](owner-auth.md#plan-response-diagnostics) with offline fixtures. Confirm that an older closed receipt remains readable and cannot be replayed.

**Step 24e · Final response qualification.** Inspect the [offline preview](owner-auth.md#final-response-qualification) against the exact closed native rejection. A separate owner decision can authorize one fixed SDK request after independent capacity checks. All previous decisions remain consumed.

**Step 24f · Metadata compatibility.** Pass validated keepalives to the SDK. Test the shared notice budget, consistency checks, [rejection codes](owner-auth.md#plan-response-diagnostics) and recovery of older receipts using synthetic data.

**Step 24g · Metadata qualification.** Review the [offline preview](owner-auth.md#metadata-compatibility-qualification) after the exact closed generic metadata rejection. Verify the prior holds, single request and included usage controls before any separate owner decision.

**Step 24h · SDK stream verification.** Compare SDK text deltas with the terminal response. Keep the wire checks for missing evidence, ordering, policy and contradictions. Rehearse bounded keepalive attributes and [fixed diagnostics](owner-auth.md#plan-response-diagnostics) with synthetic data. Preserve all consumed decisions.

**Step 24i · Snapshot qualification.** Inspect the [offline preview](owner-auth.md#snapshot-qualification) after the original field rejection. Recheck the prior reservations and included capacity before a separate owner decision on one SDK snapshot request.

**Step 24j · SDK event handling and diagnostics.** Give the [SDK](inference-architecture.md#openai-sdk-adapter) the unmodified stream. Compare its terminal event with independent evidence and test [diagnostic mode](owner-auth.md#sdk-observation) on that same request. Preserve closed receipts.

**Step 24k · SDK diagnostic qualification.** Check the [offline preview](owner-auth.md#sdk-diagnostic-qualification) against the original snapshot payload rejection. Require diagnostics and a separate owner decision for one fixed request. Compare the SDK observation with the local verdict on the same response.

**Step 24L · Supplemental metadata.** Let the [SDK](inference-architecture.md#openai-sdk-adapter) decode notice attributes. Check that structured extras cannot change the answer, usage or tool restrictions. Preserve previous receipts and test offline.

**Step 24m · End-to-end qualification.** Inspect the [offline preview](owner-auth.md#end-to-end-qualification) after the diagnostic both observed the expected answer and rejected the stream. Require a fresh owner decision for one fixed request. Compare the SDK observation, confirmed answer, reported usage, HTTP correlation and recovered receipt.

**Step 25a · Offline project chat.** Connect an explicitly scoped HTTPS session to one [persistent project conversation and replay adapter](offline-chat.md). Exercise sign-in, attribution, lost responses, duplicate delivery and restart with disposable data. Keep account credentials and live transport out of this path.

**Step 25b · Isolated browser evaluation.** Rehearse the UI with synthetic data. Separate the browser entry, private catalog and original worker. Preserve the owner-only rollback path.

**Step 25c · Offline SDK chat.** Use [one on-demand SDK worker](offline-chat.md#sdk-worker) over a private socket. Verify selected-message scope, attribution, simulated limits, interrupted replies and restart with the official client and no external transport.

**Step 25d · Durable offline queue.** Save a pending SDK turn with the message. Let one [queue worker](offline-chat.md#durable-queue) resume eligible unsent work after disconnect, recheck the reviewed revision, release the catalog lock during simulation and preserve ambiguous claims. Verify restart and reads independently of the page.

**Step 25e · Qualify the queue in isolation.** Rehearse the service boundary, restart, usage pause and recovery with a disposable project. Review disclosure, usage, available capacity, recovery and explicit authorization independently before any live request.

**Step 25f · One reviewed browser message.** Prepare a synthetic message in the Git conversation. A separate [owner review](owner-auth.md#one-browser-message) can send the exact message once and save an unverified provider reply. Keep both offline routes available and credentials out of the browser and workers.

**Step 25g · Browser conversation.** After the first confirmed browser exchange, authorize a [bounded session](offline-chat.md#live-chat-session) once. Allow explicit sends in that project with recent context, visible remaining turns and immediate revocation of queued work.

**Step 25h · Browser session controls.** Offer [unlock and review](offline-chat.md#browser-session-controls) for a configured project without a foreground terminal. Start only after an explicit decision and keep the same session, context, accounting and stop limits.

**Browser acceptance.** Confirm no active session after installation. Cancel one review and verify zero sends. With separate approval, test a short exchange, reload, ask a follow-up and stop with capacity remaining. Check that no new send is possible. Preserve prior state on rollback.

Apply the [storage lifecycle](storage-lifecycle.md) at every increment. Keep durable data separate from scratch work and require tested recovery before extending any cleanup to the runtime.

The optional specialist evaluation (Step 13) remains deferred. Revisit it only for a measured gap on independent tasks. No model is required for the core workflow.

**Step 25j · Workspace continuity.** [Remember the selected project](project-workspace.md) and opt into workspace startup. Verify an authenticated return after a real reboot, separate histories, a closed provider session and unchanged worker policy. Then use an owner-approved pair of synthetic messages with a refresh between turns. Keep actual deployment and account evidence private.

## Regression and release gates

- Test the direct report read and explicit [mock proposal](inference-architecture.md#scripted-report-proposals). Preserve the original decision across retries and restart. Refuse substitutions and conflicting keys. Keep a failed report distinct from failure to verify it.
- Require one matching owner, capability, workspace, tool digest and policy before dispatch. Changed bindings cannot grant a new action. A stale task must leave later valid work runnable.
- Keep [accounting](inference-architecture.md#offline-task-attempts) isolated. A cancelled unsent reservation can be voided. Unknown usage after possible send survives restart. Settlement cannot revive cancelled delivery. Preserve consumed attempts and never retry automatically.
- Run [focused offline checks](resource-budget.md#which-checks-run-when). Require the [acceptance gates](mvp-contract.md#acceptance-gates) before claiming a release. A merge does not change an installation.
