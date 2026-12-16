# AtomOS

AtomOS is a persistent execution and memory platform for one Linux owner. ChatGPT or Codex handles the conversation and open-ended reasoning. An authorized session can use SSH when it needs the host. AtomOS keeps task state, checks work and stores selected knowledge locally. **The design requires no model on the host, dedicated web application or unattended provider access.**

[Roadmap](docs/agent-roadmap.md) · [Current state](PROJECT_STATE.md) · [Architecture](docs/architecture.md) · [Acceptance](docs/mvp-contract.md) · [Security](docs/threat-model.md)

## How work continues

To resume a project in a new authorized chat, ask for its [session handoff](docs/project-memory.md#session-handoff). The project command can return selected decisions, open work and one proposed next action. It checks each saved revision and flags stale selections. A session with access to the host can request this briefing without replaying a transcript.

For ongoing projects, use [project notes](docs/project-memory.md). Save a short, selected fact under a name such as `goal`. In a later authorized session, open that project, check its list of keys and recall only what the current task needs. Corrections require the current revision. A note carries its local source and time and cannot authorize a task. This standalone command works with the worker stopped.

Use [decisions and unfinished work](docs/project-memory.md#decisions-and-unfinished-work) to answer two questions in a later chat. Why did we choose this approach? What is still open? Save a decision with its reason and source. List open work separately from closed work and explicitly record why an item changed state. Project records never start tasks.

With the [sample workspace](docs/ssh-workspace.md) running, submit a report check over authorized SSH. A fresh session can use the original key to retrieve the verified result after disconnect or restart. The supervisor runs independently of the SSH client. A foreground process alone cannot guarantee continuity.

Use [`check_sample_report` version 1](docs/ssh-workspace.md#reusable-procedure) to run the reviewed check on demand. An identical request returns the same task even after a worker restart. A new key requests a fresh check. The worker refuses other versions, reports and caller-supplied permissions.

The sample workspace can [remember one project assessment](docs/ssh-workspace.md#project-memory). Once saved, a new session can recall it with the project scope alone. For example, an owner can mark an issue resolved while the original report still shows a failed export. Forgetting clears the assessment history and search entries. The task receipt stays intact. Automatic chat contact remains outside the worker.

An owner can [schedule the same check](docs/ssh-workspace.md#scheduled-checks) for up to 24 runs. The worker must remain supervised when the session closes. A duplicate request preserves the original schedule. Missed runs, conflicts and interruptions stop the series for owner review. No schedule is enabled by default.

When a check needs judgment, [preview one result or schedule exception](docs/ssh-workspace.md#review-before-sharing) in your own terminal. AtomOS summarizes what happened, what remains unknown and a question for chat. Review the text and choose what to share. No automatic message, model call or retry follows.

## What works today

- The [task library](docs/task-runtime.md) stores identities, actions, events and outcomes. The [synthetic supervisor](docs/worker-service.md) exercises recovery and cancellation.
- The [local worker library](docs/durable-local-tasks.md) runs typed requests in a scoped workspace using [isolated file tools](docs/local-tools.md). The registry has one active command for a fixed sample report. Other typed file operations have their own checks.
- [Graph memory](docs/amg-architecture.md) supports explicit writes, scoped retrieval, provenance, correction, forgetting and recovery. Chat history is never imported automatically.
- The [maintenance CLI](docs/cli-session-contract.md) supports local and mock sessions. [Scripted proposals](docs/inference-architecture.md#scripted-report-proposals), [shortfall replay](docs/durable-local-tasks.md#shortfall-observation) and [accounting fixtures](docs/inference-architecture.md#offline-task-attempts) exercise boundaries offline. No language route is active.

## Check a local result

In a prepared Linux development checkout with locked dependencies and the [compatibility reference](docs/resource-budget.md#offline-checks) available, run the isolated task fixtures.

```bash
bash scripts/test-local-tasks.sh
```

The suite also exercises the [SSH command protocol](docs/ssh-workspace.md#requests) through separate local processes. The sample export expected 12 records and received 9. Its status is **failed**. The task succeeds when the worker verifies that finding with one local dispatch and zero model calls. An ambiguous command or a substituted resource produces no dispatch. Use synthetic data only.

## Learning from a verified result

The [sample workspace](docs/ssh-workspace.md#learning-from-a-verified-outcome) can propose one improvement. A report with 9 of 12 expected records could show the gap directly as `missing_records: 3` in a local summary. The owner can compare the proposed output with the original, inspect the test results and approve or reject the change. Rollback restores the original summary. The worker never rewrites a receipt or repeats a task to learn from it.

## Development and operations

Use Rust 1.95 for the workspace, a compiler, SQLite development libraries, pkg-config and Python. Node.js is used by separate account fixtures. Provision dependencies before offline work. Keep the development checkout, release and owner stores separate.

```bash
cargo fetch --locked
python3 scripts/check-publication.py
cargo test --locked --offline --workspace --features atomos-core/atomic-admission
```

Run focused checks on the approved Linux development host. GitHub Actions is manual and reserved for [privileged deployment fixtures](docs/resource-budget.md#which-checks-run-when). See [operations and recovery](docs/linux-cli-deployment.md) before changing an installation.

Use a bounded, authorized summary when returning evidence to chat. Keep private paths, deployment inventory, raw records and credentials out of public artifacts. External actions require an approved scope. The separate [owner utility](docs/owner-auth.md) is outside the interactive workflow. Live qualification is paused. Preserve identity, used approvals and unresolved accounting.
