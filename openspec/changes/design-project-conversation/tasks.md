# Tasks

These work items describe the proposed capability. Completing the design does not authorize deployment or live requests.

## 1. Design and feasibility

- [x] 1.1 Define one conversation per bound project, separate local records from provider state and specify independent acceptance scenarios.
- [x] 1.2 [Evaluate the OpenAI adapter offline](../../../docs/provider-feasibility.md) with synthetic credentials, usage signals, error states and a deterministic alternative. Document unsupported features and any separate live qualification needs.
- [x] 1.3 [Prototype the return journey](../../../prototype/README.md) with a narrow screen and keyboard.
- [x] 1.3.1 Review the simplicity of the one-conversation direction with the owner. Test decision comprehension independently during qualification.
- [x] 1.4 Reconcile the [release contract](../../../docs/workspace-release.md), migration plan, resource budgets and implementation sequence before enabling new behavior.

## 2. Private project workspace

- [x] 2.1 Implement a disabled-by-default [readiness entry](../../../crates/atomos-entry/src/lib.rs). Verify certificate and address failure, port conflicts and off-network rejection with [synthetic settings](../../../docs/resource-budget.md#https-entry-checks).
- [x] 2.1a Add an opt-in [owner page](../../../docs/linux-cli-deployment.md#owner-page-trial) and verify its isolated session scope and fixed assets. Keep provider and project access separate.
- [ ] 2.1b Record independent LAN, OS account, last logout, boot and rollback evidence for the candidate before activation.
- [x] 2.1.1 Implement [single-owner sessions](../../../docs/linux-cli-deployment.md#owner-sessions) and test synthetic authentication, rotation, expiry, logout, origin checks, cross-project denial and reconnect.
- [x] 2.1.2 [Rehearse independent service lifetime](../../../docs/linux-cli-deployment.md#disposable-service-rehearsal), completion after browser disconnect, supervised restarts and rollback to readiness only with disposable services.
- [ ] 2.1.3 Test revocation on active event streams and reads against provisioned projects before exposing project data.
- [ ] 2.1.4 Before activation, verify sustained operation after the user manager exits, reboot, SSH recovery and release rollback under the deployment supervisor. Require separate approval for installation and real account checks.
- [x] 2.2 [Exercise local Git provisioning](../../../docs/resource-budget.md#git-project-checks), missing bindings, bare origin substitution, branch changes, conflicting keys and interrupted activation using disposable repositories.
- [ ] 2.2.1 Before hosted provisioning, verify authenticated remote identity and reconcile an ambiguous external creation without repeating it. Require separate authority for any remote write.
- [x] 2.3 [Exercise local history](../../../docs/project-history.md) with concurrent clients, lost acknowledgements, delayed input, restart, scoped search, retention, mismatched restores and independent checks for paired rollback.
- [x] 2.4 [Compare fixed histories](../../../docs/resource-budget.md#conversation-checks) by serialized bytes, local latency and storage growth. Retrieve beyond the latest page and label unknown measurements.
- [ ] 2.4.1 Check retrieval beyond the actual provider window, late streamed events, authenticated device continuity and full restore reconciliation before release.

## 3. Reasoning and execution

- [x] 3.1 [Test adapter replacement](../../../docs/project-provider.md) across fresh processes. Exercise scoped disclosure, cancellation, attribution, revocation and shared simulated holds. Refuse tool streams and prevent proposals from causing effects.
- [x] 3.1b Check [terminal evidence](../../../docs/owner-auth.md#terminal-observation) on synthetic streams with an unfamiliar event, separate consent and no second dispatch.
- [x] 3.1c Exercise the [official SDK adapter](../../../docs/inference-architecture.md#openai-sdk-adapter) offline with synthetic errors, conflicting events and one-use recovery.
- [x] 3.1d Exercise [one SDK decision](../../../docs/owner-auth.md#one-use-sdk-qualification) offline with authenticated prior rejection, cancellation, preserved holds, successful response, failure and lost receipt.
- [x] 3.1a Exercise the [owner completion check](../../../docs/owner-auth.md#plan-completion-check) with synthetic history, an expiring grant, stream metadata, missing request evidence and interruption.
- [ ] 3.1.1 Before live access, verify independent identity, allowance and settlement evidence, actual provider compatibility and confinement. Obtain separate approval for any live qualification.
- [x] 3.2 [Round-trip an add-only change](../../../docs/project-changes.md) in a disposable repository. Reject stale bases, private fields and unsupported changes. Verify the four files separately from execution.
- [x] 3.2a [Plan from one owner message](../../../docs/workspace-work.md#plan-a-task) and check clarification, revision binding, exact review tasks, local assignment, isolated delivery and the separate Codex wait offline.

- [x] 3.2b Exercise [local planning questions](../../../docs/workspace-work.md#plan-a-project-through-questions), resume, source isolation and review-only tasks offline.
- [ ] 3.2.1 Before hosted publication, qualify remote identity, outbound content, branch rules, recovery after an ambiguous write and independent task evidence.
- [x] 3.3 [Exercise assigned local work](../../../docs/project-execution.md) without a submitting client. Check zero routine prompts, a single simulated outside request, revocation, expiry, cancellation, restart, changed inputs and independent progress.
- [x] 3.3.1 Exercise [finite catalog checks](../../../docs/project-schedules.md) under disposable supervision with duplicate delivery, cancellation, missed windows, worker restarts and clock boundaries.
- [ ] 3.3.1a Verify last logout, interface restart, boot recovery and release rollback separately before claiming deployed continuity.
- [ ] 3.3.2 Qualify real outside effects and privileged operations independently before enabling them.
- [ ] 3.4 Exhaust a simulated shared allowance with concurrent projects. Check paused, unknown, cancelled and recovered cases with zero duplicate dispatches and no paid fallback.
- [ ] 3.5 Check decision comprehension without technical panels. Run applicable security, usability, recovery, resource and release gates before proposing promotion of verified behavior into baseline specs.
