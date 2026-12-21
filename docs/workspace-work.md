# Local project work

**Project work** is an optional extension to the [signed-in workspace](project-workspace.md). The owner chooses the job once. A local worker handles its steps after the browser closes. Live chat can stay off.

## Inspect a project

1. Select the project, then choose **Project work**. Check the reference and commit. Only the original qualified project and projects created in this workspace are eligible.
2. Open a file for its committed text, outline, requirement and scenario counts, and unchecked task count. **Draft from file reference** starts an editable local note with the path, commit and counts. It does not copy the file body.
3. For a committed project, choose **Queue OpenSpec layout check**. Open the job from the conversation after reconnecting. The report counts baseline specs and compares eligible change paths against the four-part layout. It lists up to eight examples with missing proposals, designs, task lists or spec deltas. It excludes the archive. A project may intentionally omit a design. This check cannot establish semantic correctness, strict validation or implementation status.

## Assign a change

1. Use **New specification** to save a local source note, or **Draft spec** on your own saved message. A provider answer cannot serve as the source.
2. Fill in the capability key, local objective and constraint, requirement, condition and expected outcome. **Save draft** records the source revision and proposed fields. **View change** reopens the latest saved version. Unsaved edits are lost on close.
3. Choose **Review files**. Check the project, private fields, Git base, destination and complete proposal, design, task list and spec delta. Only the key, requirement and scenario appear in the generated files. Review those fields for private information.
4. **Approve and queue** records intent and requests publication of that specific addition. A recorded approval alone never starts execution. If interrupted, check **Latest** and the existing job first. An approved draft without a job can be queued from a current review. Resubmitting the same reviewed target returns its original task. After cancellation, revise the draft before assigning again.
5. Close the panel and use **Latest** then **View job** to read progress. **Cancel job** can stop outstanding work. Completed effects remain. **Verify files** compares the directory and exact contents again and shows the verified text. Treat a changed checkout, missing file or uncertain result as a reason to inspect the current state before proceeding.

Publication creates only a new local `openspec/changes/add-KEY/` directory for a new capability. Existing specifications are never overwritten. On a freshly provisioned project the special `unborn` base requires the initial main branch, absent index, packed refs and logs, and no refs. A new commit, existing target or changed draft invalidates the old review. The worker does not stage, commit, push, execute task text or mark implementation complete. A separate **Queue catalog check** verifies local catalog health. No operation starts a model session, sends files or accepts shell commands.

## Implement a rule

Use **New specification** and save a source note. Choose **Number rule example** or **Text rule example** on an empty draft, or fill in the fields yourself. The objective and constraint describe intent for the reviewer. The worker only compiles the requirement and tests the paired scenario. Check that this covers your actual intent.

| Field | Number example | Text example |
| --- | --- | --- |
| Key | `score` | `slug` |
| The project must… | `numbers multiply by 2 then add 1` | `text lowercase then hyphenate` |
| When… | `inputs 0, 3, -1` | `inputs Blue Sky, North` |
| Then… | `outputs 1, 7, -1` | `outputs blue-sky, north` |

1. Publish the reviewed specification as above. From **View change**, choose **Review implementation**. Check the project, revision, Git base, generated function and test cases.
2. Choose **Implement and test** once. You can cancel while queued. Once accepted you can close the browser. The worker needs no live chat, account unlock or further prompts.
3. Return to **Latest** and open **View job**. A passing job adds a new local directory named `rule_KEY` with hyphens converted to underscores. It contains `__init__.py` and `tests.py`. For the score example, `from rule_score import apply` gives a function for which `apply(42)` returns `85`. **Verify implementation** compares the current files with the saved result at the same Git base without executing them. The conversation retains the original result if the files later change.
4. A failed example leaves the destination untouched. Test numbers start at one, with your examples first. Review failures and create a corrected specification under a new key. A cancelled or finished assignment stays closed. An interruption requires inspection before further work.

### Supported rules

Start with `numbers` or `text`, followed by one to four steps separated by ` then `. Spelling and case matter. Numbers support `add N`, `subtract N`, `multiply by N`, `at least N`, `at most N` and `absolute value`. Use decimal integers with no leading zeros, N between −1,000 and 1,000 and examples between −1,000,000 and 1,000,000. Text supports `lowercase`, `uppercase`, `trim`, `collapse spaces`, `hyphenate` and `reverse`. Hyphenation joins words with one hyphen.

Use 2–8 distinct inputs and the same number of outputs. Commas separate values. Surrounding spaces are trimmed. Use nonempty values up to 64 characters within the existing 160-character field and plain ASCII draft limits. The worker adds five boundary cases and checks their expected results using Rust. Private examples become part of the local test file. Use synthetic values.

The worker adds a standalone function only. It cannot integrate that function into existing code, infer a rule from arbitrary prose, run checkout tools, change specification checkboxes, stage, commit or push files. Unsupported drafts can still be published as specifications.

### Implementation recovery

The worker runs the generated bytes through a trusted system Python 3 interpreter with isolated imports, bytecode writes disabled and a two-second deadline. Preserve the installed interpreter and standard library in the worker's private environment. No packages are required. A successful test run precedes a durable staging receipt and a no-replace directory rename. A restart checks the same staging identity and files before finishing. An interruption without trustworthy evidence leaves an uncertain outcome. Preserve the catalog, guard, checkout and any private `.rule-*` stage together for reconciliation. Never automatically remove or promote a leftover directory. Do not downgrade while implementation jobs exist.

## Inspection limits

The [inspector](../crates/atomos-tasks/src/bin/atomos-projects/inspect.rs) lists up to 4,096 tree entries within 512 KiB, in pages of 48 eligible paths. Select only regular Git blobs with allowed text extensions and simple paths up to 240 bytes. Hidden paths, common secret names, links and submodules are excluded. Size and content checks occur on open. Files must be UTF-8 text up to 16 KiB. The outline shows up to 20 headings and declarations. Counts use line prefixes. Filename screening is incomplete. Protect browser access accordingly.

Git operations use fixed local commands, a cleared environment, disabled transports and hooks, bounded output and a two-second deadline per child. No checkout programs or local project configuration tools run. Use a conventional trusted repository with no concurrent untrusted writers. See [Git constraints](git-projects.md) and [authority](threat-model.md#project-workspace-isolation).

## Operator activation

This is a separate release decision. Do not point development fixtures at the installed catalog.

1. Run the [offline checks](resource-budget.md#workspace-work-checks). Build `atomos-entry` with `browser-session` and `atomos-projects` with `workspace-work`. Verify the same project binary is used by the private bridge, session broker and worker. Preserve the existing authenticated entry and account isolation.
2. Rehearse on a disposable catalog first. Stop grants, resolve pending deliveries and stop all writers. Back up and test recovery of the stopped catalog, guard, repositories and encrypted account together. Start from a qualified workspace with replay enabled and an answered initial browser receipt.
3. As the catalog owner, run the matching project binary in the protected catalog with each of the following JSON requests separately on standard input. Substitute the original project ID locally. Stop on any mismatch.

```jsonl
{"op":"enable_changes"}
{"op":"enable_execution"}
{"op":"enable_workspace_work","id":"ANCHOR"}
```

4. The first two operations extend schema 2 through 4 to 6. The last pins the workspace and installs its job index. Verify the three states `changes_enabled`, `execution_enabled` and `workspace_work_enabled`. Installing a binary alone enables no new work. Never run an older writer on an upgraded catalog.
5. Supervise one `atomos-projects --workspace-worker ANCHOR` in the protected catalog, independently of the web service. Use the unprivileged catalog identity, private file creation permissions, no network, no credentials and write access only to the catalog and its repositories. Give it local Git, trusted system Python 3 for rule tests and read access to its trusted runtime. Keep general workers and schedulers off this catalog. The worker checks only tagged assignments, releases the lock between steps and sleeps one second after each batch of up to 32. Supervise failures with bounded restarts. Stop with SIGTERM.
6. Retain the [restricted bridge](project-workspace.md#operator-contract). Test a synthetic assignment through HTTPS with live chat off. Verify worker recovery, conversation continuity, explicit cancellation and unchanged login protection before normal use.

For recovery, stop assignment intake and writers. Keep all current data. Use login-only access if the new release is unavailable. Reconcile queued jobs, local files, decisions and account usage before any restore. Never merge backup and current stores ad hoc. Follow [publication recovery](project-changes.md#conflicts-and-recovery) and [assignment recovery](project-execution.md#recovery).
