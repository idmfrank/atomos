# Local project work

**Project work** is an optional extension to the [signed-in workspace](project-workspace.md). The owner chooses the job once. A local worker handles its steps after the browser closes. Local jobs work with live chat off. A reviewed ChatGPT proposal requires an active session.

## Plan a task

Choose **Plan a task** in a work-enabled project. Describe one change and select **Save request and plan**. This saves the message in the project conversation. To use an existing message, choose **Plan from message** on your own entry. Planning works without a live chat session. It reads only the selected owner message and does not send it to a model.

### Plan a project through questions

1. Start with a short project goal such as "Build a reading tracker". The planner asks what starts the first behavior.
2. Enter "A reader finishes a book" and choose **Save answer and continue**. When asked what should happen, answer "Show the updated reading count". You can also give a complete scenario or one supported rule at the first question.
3. Check the requirement and the two unchecked tasks. **Save draft** keeps the plan for review. Use **Review files** to check the proposed OpenSpec files. Planning never queues or publishes the work.
4. For another behavior, select **Plan from message** on the original goal. Each scenario has its own draft. The planner does not infer a dependency graph or implement arbitrary applications.

Each accepted answer saves a new self-contained owner message with the relevant context. Reopen the latest note with **Plan from message** after a disconnect. Older notes can start separate alternatives. Correcting or forgetting an earlier note does not erase copies in later notes or drafts. Keep sensitive details out of answers. The project objective is local, but the reviewed behavior and tests can appear in the repository.

Use a short single line of plain English for each answer. The combined note must fit 512 ASCII bytes and generated draft fields must fit 160 characters. If a rule needs examples, enter pairs such as `2 -> 4, 3 -> 9`. A corrected set replaces the previous pairs in the new note. Review suggestions before accepting them. Only implementation can require Codex, under its separate authorization.

| Example request | What to expect |
| --- | --- |
| Double the input, then add one. | A local number rule with three suggested examples. |
| Trim whitespace, convert to lowercase and join the words with hyphens. | A local text rule. Review the treatment of spaces before saving. |
| When a report is ready, show the total. | An OpenSpec scenario and implementation and test tasks. No automated implementation for this scenario. |
| Square the input. Examples: 2 -> 4, 3 -> 9, -4 -> 16. | A proposed number rule that waits for separate Codex review if assigned. |
| Add 3. Examples: 1 -> 4, 2 -> 8. | A request to resolve the disagreement. No draft is saved. |

Use up to 512 ASCII bytes for planning. Combine up to four supported steps. Supply two to eight distinct input and result pairs after **Examples:** or check the suggestions for a local rule. Use a comma between pairs. For other behavior, describe one trigger and one outcome using “When …, …” or “… when …”. Keep each field short enough for the [draft limits](project-changes.md). If a phrase is unclear, **Refine request** saves a new message on submission. **Draft manually** keeps the selected message as its source.

Check both proposed tasks. **Save draft** stores the structured fields and source revision. **Edit draft** lets you adjust the suggestion first. The review renders the task list again from the saved fields. After an edit, the assignment review determines which worker can handle the new rule. A draft or task checkbox never authorizes execution. Use **Review files** and **Approve and queue** for the local OpenSpec files. Once verified, use **View change** and [Implement and commit](#implement-and-commit) for eligible work. Check the repository destination. A linked project can publish the verified branch automatically.

## Inspect a project

1. Select the project, then choose **Project work**. Check the reference and commit. Only the original qualified project and projects created in this workspace are eligible.
2. Open a file for its committed text, outline, requirement and scenario counts, and unchecked task count. **Draft from file reference** starts an editable local note with the path, commit and counts. It does not copy the file body.
3. For a committed project, choose **Queue OpenSpec layout check**. Open the job from the conversation after reconnecting. The report counts baseline specs and compares eligible change paths against the four-part layout. It lists up to eight examples with missing proposals, designs, task lists or spec deltas. It excludes the archive. A project may intentionally omit a design. This check cannot establish semantic correctness, strict validation or implementation status.

## Assign a change

1. Use **New specification** to save a local source note, or **Plan from message** on your own saved message. A provider answer cannot serve as the source.
2. Fill in the capability key, local objective and constraint, requirement, condition and expected outcome. **Save draft** records the source revision and proposed fields. **View change** reopens the latest saved version. Unsaved edits are lost on close.
3. Choose **Review files**. Check the project, private fields, Git base, destination and complete proposal, design, task list and spec delta. Only the key, requirement and scenario appear in the generated files. Review those fields for private information.
4. **Approve and queue** records intent and requests publication of that specific addition. A recorded approval alone never starts execution. If interrupted, check **Latest** and the existing job first. An approved draft without a job can be queued from a current review. Resubmitting the same reviewed target returns its original task. After cancellation, revise the draft before assigning again.
5. Close the panel and use **Latest** then **View job** to read progress. **Cancel job** can stop outstanding work. Completed effects remain. **Verify files** compares the directory and exact contents again and shows the verified text. Treat a changed checkout, missing file or uncertain result as a reason to inspect the current state before proceeding.

Publication creates only a new local `openspec/changes/add-KEY/` directory for a new capability. Existing specifications are never overwritten. On a freshly provisioned project the special `unborn` base requires the initial main branch, absent index, packed refs and logs, and no other refs except local task branches in the reserved namespace. A new commit, existing target or changed draft invalidates the old review. Spec publication alone does not stage, commit, push, execute task text or mark implementation complete. A separate **Queue catalog check** verifies local catalog health. No operation starts a model session, sends files or accepts shell commands.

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

The **Implement and test** action adds a standalone function only. It cannot integrate that function into existing code, infer a rule from arbitrary prose, run checkout tools, change specification checkboxes, stage, commit or push files. Unsupported drafts can still be published as specifications.

## Implement and commit

On an enabled installation, open a published change, select **Implement and commit** and choose **Assign task** once. The assignment covers one local result branch. A linked project also displays its assigned GitHub repository before assignment. Review the disclosure scope in [GitHub publication](github-publication.md). Close the browser whenever you like. Use **Latest** to check the saved activity after reconnecting.

1. The worker checks the project binding, source, approved revision, publication, Git base and Trash revision. It can reuse the exact verified package for this change if it is still untracked. Otherwise it tries the [supported rules](#supported-rules). Neither path starts Codex.
2. If a valid example set needs a different expression, the job waits. The [project supervisor](offline-executor.md#one-project-task) can review that exact waiting task. Only the separate owner procedure can authorize one external request. Without it, the job stays local. A disposable rehearsal uses a simulated answer. The worker parses the expression and generates the source. No message supplies paths, shell commands or replacement tests.
3. The worker runs the generated package against the approved cases and any deterministic boundary cases. It checks the assignment again and builds a commit with a separate Git index. A failed case leaves the current branch and the assignment branch unchanged.
4. Inspect the local branch named `atomos-<task digest>`. Its changes contain the four approved OpenSpec files and the generated package with its tests. The parent is the assigned commit, or there is no parent for the first change on an unborn main branch. The active branch, staged work and working files stay unchanged. Only a linked project can queue a verified result for the separate GitHub publisher.

The activity log records the assignment, tool status when applicable, exact application prompt, accepted provider text, usage when reported, generated function, cases, result and commit ID. Inspect an uncertain result by its branch name before taking further action. On restart the same assignment reconstructs the same commit and accepts only that object. It never force-updates a branch. Duplicate assignments return the saved task. Changing the base or approved files requires a fresh review.

### Enable local commits

After the operator activation below, run the matching project command in the private catalog with `--commit-control <workspace-anchor>` and a single JSON input `{"kind":"enable"}`. Use a stopped backup and matching readers before activation. Only use the private control channel from a trusted operator process. Keep the separate simulation driver away from real catalogs. No control action is accepted as a chat message. The existing workspace worker drains local jobs. A waiting job requires a separately configured adapter. A paused or uncertain request cannot be replayed from this screen. Keep project history and its guard together when restoring.

## Review a ChatGPT proposal

Use this option when a small function is easier to describe than to write as a sequence of steps. The local rule compiler remains available with no provider access.

1. Publish a new capability such as `square` with requirement `numbers square the input`, When `inputs 2, 3, -4` and Then `outputs 4, 9, 16`. Follow the [example limits](#supported-rules). Include all essential behavior in the requirement and examples. The objective, constraint and source note stay local.
2. Choose **View change → Review ChatGPT proposal**. Inspect the exact prompt, project, revision, Git base, new directory and local tests. Preview is local. If necessary, close the panel, [start live chat](project-workspace.md#everyday-workflow) and reopen the review.
3. Choose **Send, test and apply** once. This authorizes one OpenAI request and automatic local installation on passing tests. The request contains the displayed instructions, requirement and paired scenario. It omits files, prior conversation and other project fields. Choose synthetic examples for qualification. Session limits and unresolved usage holds still apply.
4. Close the tab if desired. The project timeline saves the request and unverified reply separately from the job. Return to **Latest → View job** for the result. On success use **Verify implementation** to read both files against the saved evidence. For this example, `from rule_square import apply` exposes the function. Review it before use.

The model supplies a brief explanation and one expression in a JSON object. Only the expression can affect generated code. The worker accepts arithmetic on `value`, bounded integers, positive literal divisors, `abs`, `min` and `max`, or up to six approved ASCII text transformations. See the exact grammar in the preview. A proposal cannot choose file names, tests, imports, commands, credentials or tools. An unsupported reply is rejected without execution. An ordinary chat reply cannot start work.

The worker derives cases before the request. Recognized local rules include five extra boundary checks. Other descriptions rely on the approved examples alone. A passing job establishes those results only. These creation actions require a new directory. They leave Git staging and history unchanged. The two paths share a destination, so choose one per capability.

**Stop live chat** can prevent dispatch or invalidate an outstanding proposal before its answer is saved. It cannot retract a sent message. After handoff, use **Cancel job** while queued. A failed delivery, stopped session or rejected proposal never triggers an automatic retry. A repeated assignment identifies the original job. Check saved activity after any interruption and publish a new change for a revised attempt.

## Update an existing function

1. Save and publish a new OpenSpec change with a fresh capability key. Specify the full desired behavior and examples for the additional cases. Use the same input type as the installed function. An approval to publish a specification alone never authorizes editing source.
2. Open **View change → Update existing function**. Select the existing package in this project. Each choice shows the number of previously passing cases. Only packages with a completed implementation receipt are eligible.
3. Choose **Preview local edit** for a supported local rule or **Preview ChatGPT edit** for a provider proposal. Check the current source, Git base, replacement or exact prompt, and combined test file. The provider sees only the new requirement and examples with fixed instructions. It cannot see the old file or earlier cases unless you repeat their contents in the new fields.
4. Choose **Test and update** or, in an active session, **Send, test and update**. The second action uses one live message. Both paths work independently of the browser once accepted. A queued job can be cancelled before dispatch. Reconnect through **Latest → View job** without submitting again.
5. On success, choose **Verify implementation** to compare both installed files with the latest receipt. A failure identifies the first failing case in the combined list, counting from one. Previous cases come first, then new examples and applicable boundary checks. The worker discards the in-memory candidate on failure and checks that the original package still matches. The checkout never contains a candidate that failed tests.

For example, a function that rounds up nonnegative item counts to boxes of twelve can gain a rule for negative counts. Describe both the original packing behavior and the new zero result for negative counts. Supply examples such as `inputs -13, -1, 0, 120` and `outputs 0, 0, 0, 10`. All previous cases must still pass. A change that intentionally breaks earlier expectations requires a new capability.

### Edit boundary and recovery

The worker updates only the two private files `__init__.py` and `tests.py` in an existing managed package. Keep the original owner, directory mode 0700 and regular file mode 0600. Extra files, links, mismatched bytes, a changed base or staged changes to the package block the edit. A tracked package must have both ordinary files in the Git tree and matching index. The worker never stages or commits changes. Keep other writers out during execution.

Use a local filesystem supporting atomic directory exchange. A successful test precedes a durable checkpoint and one exchange of the complete package. Recovery checks directory identities and file digests before finishing an exchange or recognizing the installed result. It removes only the two verified displaced files and their private staging directory. If interrupted, preserve the catalog, guard, checkout and any `.edit-*` directory together. Inspect the saved job before intervening. An interrupted job is not proof of rollback. Never restore an older catalog over later work.

### Implementation recovery

The worker runs the generated bytes through a trusted system Python 3 interpreter with isolated imports, bytecode writes disabled and a two-second deadline. Preserve the installed interpreter and standard library in the worker's private environment. No packages are required. A successful test run precedes a durable staging receipt and a no-replace directory rename. A restart checks the same staging identity and files before finishing. An interruption without trustworthy evidence leaves an uncertain outcome. Preserve the catalog, guard, checkout and any private `.rule-*` stage together for reconciliation. Never automatically remove or promote a leftover directory. Do not downgrade while implementation jobs exist.

## Inspection limits

The [inspector](../crates/atomos-tasks/src/bin/atomos-projects/inspect.rs) lists up to 4,096 tree entries within 512 KiB, in pages of 48 eligible paths. Select only regular Git blobs with allowed text extensions and simple paths up to 240 bytes. Hidden paths, common secret names, links and submodules are excluded. Size and content checks occur on open. Files must be UTF-8 text up to 16 KiB. The outline shows up to 20 headings and declarations. Counts use line prefixes. Filename screening is incomplete. Protect browser access accordingly.

Git operations use fixed local commands, a cleared environment, disabled transports and hooks, bounded output and a two-second deadline per child. No checkout programs or local project configuration tools run. Use a conventional trusted repository with no concurrent untrusted writers. See [Git constraints](git-projects.md) and [authority](threat-model.md#project-workspace-isolation).

## Operator activation

This is a separate release decision. Do not point development fixtures at the installed catalog.

1. Run the [offline checks](resource-budget.md#workspace-work-checks). Build `atomos-entry` with `browser-session` and `atomos-projects` with `workspace-work`. Verify the same project binary is used by the private bridge, session broker and worker. Preserve the existing authenticated entry and account isolation.
2. Rehearse on a disposable catalog first. Stop grants, resolve pending deliveries and stop all writers. Back up and test recovery of the stopped catalog, guard, repositories and encrypted account together. Start from a qualified workspace with replay enabled and an answered initial browser receipt.
For an existing work-enabled catalog, update the entry, all project binaries and the private broker including `chat-grant.mjs` together. Verify the protected release files and existing workspace scope. Skip schema enrollment in steps 3 and 4. A mixed installation may block a send. Never downgrade across new jobs or reuse an older context reader with proposal history.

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
