# AtomOS

**AtomOS helps you pick up a project in a new chat without replaying the conversation or repeating completed work.** It runs on Linux for one owner. Its goal is to keep decisions, unfinished work and evidence available after you disconnect, and to let approved routine checks continue while chat is closed.

ChatGPT or Codex handles conversation and planning. When you authorize access, a session can reach the host over SSH. AtomOS stores selected records locally and verifies the results of supported tasks. The host needs no resident model, web application or unattended access to a chat account.

[Current state](PROJECT_STATE.md) · [Architecture](docs/architecture.md) · [Roadmap](docs/agent-roadmap.md) · [Release criteria](docs/mvp-contract.md)

## What you can do today

| You want to… | Use | What comes back |
| --- | --- | --- |
| Resume a project | [`atomos-project`](docs/project-memory.md) | Selected decisions with reasons and sources, open work and a suggested next action. Works with the worker stopped. |
| Check a result after disconnecting | [`atomos-workspace`](docs/ssh-workspace.md) | The verified result for the original task key. The only registered check reads a fixed sample report. |

For example, you decide to stage an export before release and leave a restore check open. In a later authorized session, ask *Why did we choose staging, and what still needs attention?* The session can open the project, read the [handoff](docs/project-memory.md#session-handoff) and compare it with the full open list. A current handoff can omit work added later. Starting a chat alone retrieves nothing.

A work item records intent. Closing it records your decision. Neither operation runs a task. The separate worker saves a receipt for what it verified. A failed export can have a successful check if the worker correctly verified the shortfall.

## Try it offline

Use a prepared Linux checkout with Rust 1.95, a C compiler, pkg-config, SQLite development files with FTS5, Python 3 and locked dependencies already cached. Run as a regular user. These checks use temporary synthetic data.

```bash
cargo build --locked --offline --release -p atomos-tasks --features local-tools --bin atomos-project
ATOMOS_PROJECT_BIN="${CARGO_TARGET_DIR:-target}/release/atomos-project" python3 -I scripts/test-project.py
```

Try the [disposable project walkthrough](docs/project-memory.md#try-a-disposable-project) to save a decision and reopen it in another process. No service installation or credentials are needed.

For the worker, prepare the [frozen test references](docs/resource-budget.md#offline-checks) and run `bash scripts/test-local-tasks.sh`. The sample contains 9 of 12 expected records. The worker verifies that finding with one local read and zero model calls. It can also run the [reviewed procedure](docs/ssh-workspace.md#reusable-procedure) on an [opt-in schedule](docs/ssh-workspace.md#scheduled-checks), [prepare a question for review](docs/ssh-workspace.md#review-before-sharing) and [propose showing the missing count](docs/ssh-workspace.md#learning-from-a-verified-outcome). The owner decides whether to adopt the summary change. The original receipt stays intact.

## Development and operations

- [Engineering guide](AGENTS.md) and [offline checks](docs/resource-budget.md#which-checks-run-when) cover testing and publication. Run affected checks locally. GitHub Actions is reserved for manual privileged deployment checks.
- The [Linux operations guide](docs/linux-cli-deployment.md) covers supervision, backups and rollback. A merge leaves existing installations unchanged.
- [Security and authority](docs/threat-model.md) explains what may leave the host. A stored note or proposal grants no permission. Keep private records, credentials and deployment details out of public artifacts.
- The [maintenance CLI](docs/cli-session-contract.md), [offline reasoning fixtures](docs/inference-architecture.md) and [owner utility](docs/owner-auth.md) are separate from everyday project work. Live qualification is paused. Preserve account identity, consumed approvals and unresolved usage.
