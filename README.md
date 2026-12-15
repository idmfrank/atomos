# AtomOS

AtomOS is a persistent execution and memory platform for one Linux owner. ChatGPT or Codex handles the conversation and open-ended reasoning. An authorized session can use SSH when it needs the host. AtomOS keeps task state, checks work and stores selected knowledge locally. **The design requires no model on the host, dedicated web application or unattended provider access.**

[Roadmap](docs/agent-roadmap.md) · [Current state](PROJECT_STATE.md) · [Architecture](docs/architecture.md) · [Acceptance](docs/mvp-contract.md) · [Security](docs/threat-model.md)

## How work continues

The goal is to ask for a report check here, close the session and return later for the verified result. A new authorized session should be able to look up the same task, including any unresolved effects, without resubmitting it. If judgment is needed, the worker should leave a question for the next interaction. An ordinary SSH command can end on disconnect. Only work durably accepted by a supervised worker can offer continuity.

**Today**, an authorized assistant can operate existing tools over SSH. The integrated [workspace interface](docs/agent-roadmap.md#immediate-next-step) is next. No automatic connection to a chat, background reasoning, or unrestricted command API is included.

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

The sample export expected 12 records and received 9. Its status is **failed**. The task succeeds when the worker verifies that finding with one local dispatch and zero model calls. An ambiguous command or a substituted resource produces no dispatch. Use synthetic data only.

## Development and operations

Use Rust 1.95 for the workspace, a compiler, SQLite development libraries, pkg-config and Python. Node.js is used by separate account fixtures. Provision dependencies before offline work. Keep the development checkout, release and owner stores separate.

```bash
cargo fetch --locked
python3 scripts/check-publication.py
cargo test --locked --offline --workspace --features atomos-core/atomic-admission
```

Run focused checks on the approved Linux development host. GitHub Actions is manual and reserved for [privileged deployment fixtures](docs/resource-budget.md#which-checks-run-when). See [operations and recovery](docs/linux-cli-deployment.md) before changing an installation.

Use a bounded, authorized summary when returning evidence to chat. Keep private paths, deployment inventory, raw records and credentials out of public artifacts. External actions require an approved scope. The separate [owner utility](docs/owner-auth.md) is outside the interactive workflow. Live qualification is paused. Preserve identity, used approvals and unresolved accounting.
