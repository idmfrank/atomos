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
5. Supervise one `atomos-projects --workspace-worker ANCHOR` in the protected catalog, independently of the web service. Use the unprivileged catalog identity, private file creation permissions, no network, no credentials and write access only to the catalog and its repositories. Give it local Git and read access to its trusted runtime. Keep general workers and schedulers off this catalog. The worker checks only tagged assignments, releases the lock between steps and sleeps one second after each batch of up to 32. Supervise failures with bounded restarts. Stop with SIGTERM.
6. Retain the [restricted bridge](project-workspace.md#operator-contract). Test a synthetic assignment through HTTPS with live chat off. Verify worker recovery, conversation continuity, explicit cancellation and unchanged login protection before normal use.

For recovery, stop assignment intake and writers. Keep all current data. Use login-only access if the new release is unavailable. Reconcile queued jobs, local files, decisions and account usage before any restore. Never merge backup and current stores ad hoc. Follow [publication recovery](project-changes.md#conflicts-and-recovery) and [assignment recovery](project-execution.md#recovery).
