# From saved tasks to a tested local program

## Workspace builds

Enable `conversation-build` explicitly on the trusted project catalog and worker, alongside the browser session feature on the web entry. Keep the catalog out of the account service. Permit only the fixed anchor and `--utility-control` on the private account bridge in addition to existing session controls. Keep private trial commands inaccessible there. Use the same reviewed binary for the worker and catalog. Run the worker without account credentials, network access or root privileges. Confirm the Linux guest controls work under the actual service restrictions before admitting a live task.

A single current, unedited message may skip planning if local routing has no match and the request explicitly describes a JSON tool and its output. The alternative is an eligible current saved plan with all decisions recorded. The matching heuristic can be wrong. The owner reviews the interface and exact disclosure before any send. This path excludes existing builds, linked repositories, joined fragments, supported local application plans and written deliverables.

The account sees the fixed program instructions, requirement text and any saved clarification pairs. It cannot select files, supply a test command or approve its own request. The worker checks any pre-existing task criteria of the form `Examples [[input,expected], ...]` first. Those criteria stay outside the implementation prompt. They can come from prior planning and are not necessarily independent of the provider. Duplicate or malformed structured cases block the offer. The worker also checks each proposed example. A prose check always needs separate review. A mismatch prevents committing that candidate. A restart can repeat local verification from the durable proposal. No automatic provider request follows.

Run `python3 -I -B scripts/executor/test_browser_utility.py` with the disposable environment below. This exercises the browser session protocol with a simulated SDK response, the isolated local client and the workspace worker with HTTPS stopped. It checks scope separation, stale work, denied imports, an incorrect implementation that passes its own examples, exact tested files, independent inputs and branch drift. The direct route uses a simulated catalog reply.

## Workspace repair

For a wrong JSON value, repeat the failed case and check that remaining inputs can run. The worker only edits simple comparisons in unquoted ASCII modules without comments or line continuations. It can toggle inclusion at a boundary or swap equality and inequality. For example, an implementation that counts zero as positive can fail at zero. A single edit that passes every case twice can produce a local branch. A runtime error, inconsistent expectations, unstable output or multiple passing edits stops the job.

If no supported edit succeeds, the catalog may offer one correction for the same job. It binds a new disclosure to the original task, proposal digest, failed index and current request. A correction must fit the original size limits. Review includes the prior generated source and either a generated example or a generic notice of a private failure. The worker never substitutes a new test set. It retains the original examples and any saved cases, adding distinct new examples. If an expectation changes, the job cannot commit. The new code is untrusted and runs under the same restrictions. Stop on a further failure, changed scope, invalid response, uncertain usage or a pause. No earlier job is reopened on upgrade.

Use the same disposable environment to run `python3 -I -B scripts/executor/test_program_repair.py` and `python3 -I -B scripts/executor/test_browser_utility.py`. Verify the release resolves the same account module as the reviewed source, including the program request header. A browser review requires the application, account and worker versions to agree.

## Workspace revisions

A new owner note can target the last committed workspace program. Keep the project local, unlinked and outside Trash. The revision key binds the active project, checkout, history position, feedback, parent task and commit, Trash generation and runner. Only an explicit assignment starts work. Original builds, including repaired and saved-plan programs, retain their own receipts.

The worker verifies the prior branch and file contents and replays its examples before trying a change. For a complete `For <JSON>, return <JSON>.` request it can test one new example and the same bounded local edits as a first repair. A matching result requires no new branch. A conflicting answer, ambiguous correction or unavailable check stops work. Other eligible requests can enter a separate one-use review. The standard instructions, change and previous generated source must fit in full. No saved examples are appended to the request.

A proposal must demonstrate changed behavior and pass all original and additional examples. Keep at most 32 cases. The worker updates the program, examples, requirements and generated README on a child branch. It checks the recorded ref and every file digest before download. Approval to revise never authorizes publication. A new message invalidates the previous offer. Uncertain usage stays closed.

In the disposable environment below run `python3 -I -B scripts/executor/test_program_revision.py`. Include independent inputs, the simulated account path, a second revision, an intervening note, conflicts, usage stops, failed checks and a missing branch. The tests stop HTTPS before running the worker. Check a worker restart separately before deployment.

## One request to one utility

The separate `conversation-build` feature supports a private, single-turn trial for a small Linux command-line application that reads one JSON value and returns one JSON result. The default browser and background services do not launch this trial.

1. Start with a fresh, unlinked local project. Save the request as an owner message. The local planner gets the first chance. A local match, a request needing local clarification, an older selection or an existing claim cannot trigger a send. When the owner has already saved a plan at the conversation head, the implementation can use its original requirement fragments and question/answer pairs. It validates each task and dependency, skips locally supported application plans and uses a separate implementation claim. This leaves the original planning receipt intact. The operator must select a suitable request. The router alone cannot determine whether its goals fit the runtime.
2. The [supervisor](../scripts/executor/owner_service.py) checks the selected project and task through the private catalog channel. An isolated deployment supplies the service identities, account binding, idle checks and maintenance window. Only an explicit owner decision may send the reviewed fixed format, original requirements and any saved clarification pairs. No history, files, examples, tools, paid fallback or automatic retries. Preserve all prior usage holds.
3. The account service validates the scope and saves its receipt. A single untrusted reply proposes a summary, Python entry point, optional helper and distinct input/output examples. The host validates the package and records activity. Unsupported or malformed replies stop. A paused or uncertain claim stays consumed.
4. After service teardown, pass only the project and task to the separate [checker](../crates/atomos-tasks/src/bin/atomos-projects/conversation.rs). The worker tests each example in a fresh restricted process and checks the result outside that process. All examples must pass before it can record a private branch with a README, source, launcher, examples and OpenSpec requirement. The working tree stays unchanged. No publishing, automatic acceptance or recovery loop.
5. From a trusted copy of that branch on a compatible isolated Linux test host, run `python3 -I -S -B program/run.py --test`. For independent testing, pipe one JSON value to the same command without `--test`. Keep acceptance cases outside the request and compare actual outputs yourself. No claim of independent correctness follows from model-proposed tests.

Use the environment described under [disposable check](#disposable-check), building the project binary with `--features conversation-build` instead. Run `python3 -I -B scripts/executor/test_conversation_build.py` with external networking denied. It uses a disposable account, real local App Server and simulated provider response. No credentials or live inference are needed.

## Saved plans with independent examples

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
