# From saved tasks to a tested local program

This is a development experiment for non-interactive Python utilities. It answers one question. Can the existing worker test a source proposal against checks that were saved before generation, reject a wrong answer and create a branch only after a passing repair?

## What runs

1. A disposable owner conversation goes through the workspace planning and clarification fixtures. Each task has an action, prerequisites and a check in the form `Examples [[input,expected], ...]`. For example, `Examples [[[2,8],6],[[],0]]` describes two cases. Across the plan there must be 2 to 12 distinct inputs and at least one example per task. Ambiguous or missing examples stop before generation. Ordinary prose still needs a way to derive and confirm these checks.
2. The private development command prepares an implementation prompt for that saved plan. The review uses the current conversation revision. The stable job identity binds the catalog, project, saved plan, decisions, checkout base and Trash generation. A new activity event invalidates an outstanding review without invalidating a queued job.
3. A [disposable controller](../scripts/executor/offline_program.py) asks the isolated Codex App Server to process one simulated reply over loopback. The fixture supplies the proposed program. There is no actual generation, account, billing, execution permission from a model or prompt sent outside the fixture. The catalog accepts exactly two strings for main and helper. No paths, shell commands or test replacements are accepted as control fields.
4. With the web process stopped, the [Rust worker](../crates/atomos-tasks/src/bin/atomos-projects/program.rs) runs a fresh restricted interpreter for each example. The interpreter receives source and one input. Rust retains the expected JSON and compares the result. The candidate can see example requirements in the prompt, so examples alone cannot detect overfitting.
5. A mismatch leaves the branch absent. A fresh review can include the failed task number and candidate for one repair if the prompt fits. Run every example again. A second mismatch ends the job. A timeout, isolation error or unusable result blocks it. Read existing state after interruption. Never infer permission to repeat a live call.
6. A passing job records the pre-commit state before writing a separate local branch through the existing Git mechanism. It includes the source pair, saved examples grouped by task, OpenSpec scenarios and a root README unless the base already supplies one. Activity reports passing counts in task order. A completed job cannot request another turn. The checkout stays untouched. There is no deployment, publication, UI acceptance or claim of general correctness.

## Disposable check

Use the [workspace work prerequisites](resource-budget.md#workspace-work-checks), pinned OpenSpec, the reviewed local App Server binary and the [offline execution environment](offline-executor.md#isolation-and-limits). Run as an unprivileged user with external networking denied and loopback available. Use only disposable stores. Keep the usual release build separate.

```sh
cargo test --offline --locked -p atomos-tasks --features offline-program --bin atomos-projects
cargo build --offline --locked --release -p atomos-tasks --features offline-program --bin atomos-projects
export ATOMOS_PROJECTS_BIN="$(realpath "${CARGO_TARGET_DIR:-target}/release/atomos-projects")"
python3 -I -B scripts/executor/test_program.py
```

Set `ATOMOS_ENTRY_TEST` and `ATOMOS_CODEX_TEST` as for the design fixtures. The [test](../scripts/executor/test_program.py) checks grouping with a failed sort, a successful repair, two wrong attempts, stale scope, unsupported checks, a separate sequence calculation and a blocked network operation. It validates the generated specifications, exact source, single commit and completed job readback.

## Limits and next decision

The request frame is 8 KiB, the simulated prompt at most 2,048 bytes per turn and the serialized source pair at most 3,400 bytes. Each guest has a 4 KiB input frame and at most 1 KiB output. The suite has a four-second deadline. The interpreter uses the [offline runner controls](../scripts/executor/isolation.py), a reduced Python namespace and read access to the standard library. The worker currently holds the catalog lock during the suite. Move execution into a separately supervised service with a durable claim and recheck before adding a live source channel. Protect receipts, test forced restarts and cancellation, and independently review the isolation boundary first.
