# Local project work

The optional [workspace](project-workspace.md) keeps each project's work in one conversation. Start locally, review the outcome and let the worker complete accepted tasks while the browser is closed.

## Plan a task

Type one request in the project conversation. **Send** or Enter saves a request locally. Common [status questions](project-workspace.md#everyday-workflow) refresh the current view without posting. Use **Options** on an owner message to reach **Continue here**. Answer a follow-up in the same box with **Reply**. **New request** leaves a question without erasing the earlier conversation. During an approved session, **Send to ChatGPT** explicitly shares a chat message under the session terms. Local planning never spends a send.

### Plan a project through questions

1. Start with a short project goal such as "Build a reading tracker". The planner asks what starts the first behavior.
2. Reply “A reader finishes a book”. When asked what should happen, answer “Show the updated reading count”. You can also give a complete scenario or one supported rule at the first question.
3. Read the proposed behavior and tests. **Save plan** keeps them for review. Planning alone never queues work.
4. For another behavior, use **Continue here** on the original goal. A general feature remains a plan. The worker cannot implement arbitrary applications.

Each accepted answer saves a new self-contained owner message with the relevant context. A pending question on the latest local message returns after reload. Revisit any earlier owner note with **Continue here**. Older notes can start separate alternatives. Correcting or forgetting an earlier note does not erase copies in later notes or drafts. Keep sensitive details out of answers. The project objective is local, but the reviewed behavior and tests can appear in the repository.

Use a short single line of plain English for each answer. The combined note must fit 512 ASCII bytes and generated draft fields must fit 160 characters. If a rule needs examples, enter pairs such as `2 -> 4, 3 -> 9`. A corrected set replaces the previous pairs in the new note. Review suggestions before accepting them. Codex implementation keeps its separate authorization.

| Example request | What to expect |
| --- | --- |
| Double the input, then add one. | A local number rule with three suggested examples. |
| Trim whitespace, convert to lowercase and join the words with hyphens. | A local text rule. Review the treatment of spaces before saving. |
| When a report is ready, show the total. | A proposed behavior and two tasks for building and testing it. No automated implementation for this scenario. |
| Square the input. Examples: 2 -> 4, 3 -> 9, -4 -> 16. | A proposed number rule that waits for separate Codex review if assigned. |
| Add 3. Examples: 1 -> 4, 2 -> 8. | A request to resolve the disagreement. No draft is saved. |

Use up to 512 ASCII bytes for a local rule or scenario. Combine up to four supported steps. Supply two to eight distinct input and result pairs after **Examples:** or check the suggestions for a local rule. Use a comma between pairs. For other behavior, describe one trigger and one outcome using “When …, …” or “… when …”. Keep each field short enough for the [draft limits](project-changes.md). Use **Rephrase** on a proposed plan to put the request back in the composer. Sending a revision creates a new message.

**Save plan** stores the suggested fields and source revision. The workspace generates the proposal, design, task list and acceptance check behind the scenes. The plan can be reviewed without knowing file names or editing a template. A task list grants no execution authority.

## Clarify a saved plan

After a proposal is attached, open the project with live chat off. Codex supplies the suggested objective and assumptions. The instance asks one question at a time. Use **Reply** to keep an answer locally. Choose **New request** to switch topics, then **Continue here** on a message from that discussion to return. Refreshing never resends the request.

Review your decisions alongside the original suggestions, numbered tasks, checks and dependencies. Answers stay separate from assumptions. If the plan conflicts with your decisions, leave it unsaved. **Save tasks** records all tasks together, even for a proposal with no questions. A saved task is planned only. No files, assignments or remote branches are created. Changing or forgetting a linked message withdraws the derived plan and task list. Other owner messages remain in history.

### Build a local expense tracker

Use a work-enabled project with local commits enabled. Choose **Continue here** on a saved discussion if needed, then **Review local build**. Match the displayed scope to the five saved tasks and your decisions. The suggestion uses a limited vocabulary. The owner decides whether this specific implementation covers the request. Leave it unassigned if any detail differs.

**Build and test** assigns all five tasks once. Closing the browser is safe after acceptance. The conversation records the local checks and branch or a stop reason. Choose **Latest** after a lost reply. The planned rows remain the original specification. The assignment records the outcome for the whole set. A changed input, repository collision or failed suite stops the build. An uncertain branch needs inspection before further work.

The local implementation supports positive expenses in a single two-decimal currency, optional descriptions, starter and custom categories, calendar-month totals and storage in one browser profile. Its tests use synthetic entries and a simulated document. Read `expense-tracker/README.md` on the reported Git branch. No server starts. To evaluate the app separately, use a dedicated private HTTPS origin and sample data. Other apps on the same origin can access browser storage. Clearing site data removes expenses.

Only reviewed application files and a locally generated specification enter the branch. Chat text, answers and real records stay out. There is no automatic Codex call, download, GitHub delivery or deployment. An unsupported plan needs separate review.

### Written deliverables

Choose **Review local build** on a saved plan. A matching local application takes priority. For a recognized writing plan with up to five tasks, check **Written deliverables** and select **Queue documents** only if the entire list calls for prose. Queueing keeps the request local. Live chat can stay off.

Choose **Review documents** with live chat off. Inspect the preview, confirm included capacity, then choose **Check account and model**. This may renew access. Only **Accept limits and request documents** authorizes a single draft for the queued assignment. Select **Latest** after reconnecting to follow local work. If delivery is uncertain, check the existing receipt before taking any further action. Check the exact text before authorizing it. The payload contains actions, checks, prerequisite numbers and the paired questions and answers. The owner must separately accept the account limits. Declining leaves the job waiting. Uncertain delivery stops automatic processing.

After the draft arrives the worker runs with the browser closed. Each task has a numbered Markdown file under `brief/` and a specification under `brief/openspec/specs/`. A control guide may include a table of actions, inputs and behaviors. The worker checks structure, numbering and control rows. Read the actual content against each check for correctness and completeness. The branch stays local. A document describing a feature does not implement that feature.

### Collection delivery

For a [completed collection](project-workspace.md#offline-card-collections), the latest committed assignment supplies the review directly. No operator import is required. The server reconstructs the eight files and four checks and compares the branch and commit before returning preview data, listing files, reading one or recording a decision. An incompatible renderer or changed branch requires inspection. Preserve the original commit and matching renderer. Never silently regenerate or substitute files.

### Checked local previews

A private build runner can follow a committed writing assignment with a single-file prototype. It must independently review the source and tests, build offline, run the checks against the exact output and the numbered documents, and stop on any failure. Keep project-specific source and fixtures in the private project environment. Never run tests supplied by an untrusted checkout or a model with workspace credentials.

Use the reviewed operator helper in `scripts/executor/build_preview.py` from a non-root service with Internet sockets denied (`RestrictAddressFamilies=AF_UNIX`), disposable working storage, a file size limit and a time limit. Pass one to sixteen ordered byte fragments, a reviewed Node test suite and the numbered documents as bytes. Supply the independently reviewed HTML and test digests and expected per-task counts. The helper assembles the file, checks the pins before execution and tests a temporary copy. The last output line must be a JSON array of exactly those counts and the process must exit successfully. Never use the workspace account or secrets for these tests.

When a screenshot helps explain an interface, capture the application alone in an isolated profile with sample data. Review the image for sensitive content. Supply the PNG bytes as `screenshot` and the separately reviewed SHA-256 as `expected_screenshot` to the offline build helper. Omit both when no image is needed. These inputs do not capture the workspace or start a browser. The helper returns a screenshot object with `png_hex` and `sha256` for the private handoff. The new branch includes `preview.png` and a relative README image link. No other image path is accepted. Use a clean base without an existing README or preview image for this option.

The trusted runner calls "atomos-projects --checked-preview ANCHOR" in the workspace catalog and supplies a single JSON object on standard input. Use the project ID as "project", the saved plan position as "source", the writing job digest as "task" and its Git object ID as "commit". Include the tested UTF-8 strings "html" and "suite" and their lowercase SHA-256 values "tested_html" and "tested_suite". Provide "checks" in task order. Each object contains the one-based "ordinal", the digest of the exact numbered document as "document" and a positive count of passing checks as "passed". The runner vouches for these counts. Hashes identify files and cannot prove that tests ran.

The command rechecks the assignment, dependencies, base, writing branch and documents. It creates a sibling branch with the same brief plus index.html and tests.cjs, leaving the working tree alone. A single transaction records each result and the preview commit in the conversation. An identical handoff can recover after a lost reply. A different result for the same plan is refused. Check local refs and activity after interruption. The panel reports **Offline checks passed** separately from human acceptance. Treat both files as executable content. No browser or account channel can invoke this command.

### Private browser review

Choose **Latest**, then **Open app** in the conversation or **Preview app** in the project. **Tested files** offers the checked text files for inspection and download. Only the most recent checked plan is available. The workspace checks the assignment, current branch, document bytes, per-task evidence, HTML and test digests. A mismatch stops the review. The browser checks the reassembled bytes and passes just the HTML to an isolated frame. The workspace never serves project files at a public URL.

Use **What to test** to compare the app with each saved criterion. Close to leave the decision pending. **Accept this build** saves a local decision. If you see **Accept and publish**, check the GitHub destination before accepting. The [publisher](github-publication.md#accepted-applications) will share the checked HTML, tests, task briefs and specifications on a new branch. Either acceptance can include a private note. **Request changes** requires feedback. Keep feedback within 512 UTF-8 bytes. The decision and note are visible in project history and on **Reopen preview**. After a lost response choose **Latest**. An identical decision has no further effect and a conflicting decision for the same commit is refused. The original checks remain intact. Requesting changes sends nothing to GitHub. A revision requires a new request. No decision starts a provider session.

Only operator-reviewed, self-contained HTML with embedded scripts and styles is supported. Apps needing storage, server APIs, external assets, multiple files or print dialogs require separate testing. The browser cannot establish that a human has tested all criteria. A saved review records what the owner decided.

### Assisted application builds

For a saved task list, choose **Review local build**. If no local recipe matches, **Review assisted build** shows the saved actions and branch. Use this for ordered lists with text, whole numbers, durations, totals or warnings. It cannot add arbitrary features or change existing files. Leave incompatible work unassigned.

**Queue assisted build** records one waiting job. Closing the tab is safe. This action sends nothing. A trusted operator starts `owner_service.design_once` for that project using the private project task service. An empty queue needs no account access. Review the exact requirements, dependencies, questions and answers before allowing a single design request. The original plan, chat history and repository stay local except for the displayed excerpts. A live chat session cannot authorize this operation.

The worker checks the proposed fields, calculations and examples and builds the app on a new local branch. Check the conversation for the outcome. If interrupted, inspect the recorded status and branch before taking further action. Never replay an uncertain send. A successful build still needs acceptance against each saved check in `app/openspec/specs/`. No automatic deployment or push follows.

Serve only `app/` on a separate private origin for acceptance. Run `node tests.js` in that directory. Enter durations as minutes and two-digit seconds. Save by name before switching documents. Reusing a name replaces that document in the same browser profile. Clearing site data removes saved documents. Check printed output in print preview.

### Private intake

Use the private catalog operator channel with an idle workspace. Independently match the saved answer to its project, original request and consumed task claim. Never take a receipt or a claim from web input. Send the same project, source cursor and original revision as the rehearsal preview to the catalog with **--import-plan** and the workspace anchor. Add an **import** object containing the preview binding, the independently expected task digest as **expected_task**, and the closed **receipt** with its source, outcome, simulation and verification flags, input and output counts and structured plan. Recheck the exact preview before importing. A duplicate import is refused. After an interruption read the conversation before taking any other action. A structural check alone cannot authenticate a provider.

## Assisted planning

A short goal such as “Build a reading tracker” gets a local question. A request for a tracker with recording, categories, monthly reports, local storage and tests needs a broader plan. Leave live chat off and send it normally. The conversation keeps the full request and shows when it needs Codex. With browser planning enabled, choose **Review planning**. Inspect the exact prompt locally. Cancel to leave it private. To continue, check included capacity and the account settings, use the [saved server credential](server-vault.md) if configured or enter the vault passphrase only in its password field, and choose **Check account and model**. This permits authentication and discovery. Review the prior holds and maximum usage before choosing **Accept limits and request plan**. That decision permits one proposal. Close the review and use **Latest** to check the saved result. If delivery is uncertain, inspect the receipt without resending.

As an alternative, a site operator can start a private planner for one project. It automatically picks up the latest eligible request, including one already waiting. It stops after one selection or 15 minutes of waiting. No model runs while idle.

The planner reads the latest page of the selected project. It skips recognized status questions, an intact status exchange and local catalog checks. It stops at unrelated activity, a decision, an edit or a withdrawal. Local questions and drafts return to the conversation. If the newest pending request needs assistance, an earlier pending request separated by checks can join it. The review includes at most two requests in order. Adjacent new requests remain independent. Check the scope before approving, especially if you changed topics. A partial page may omit earlier work. Decline an incomplete or unrelated selection.

The owner reviews the exact outgoing text and included usage terms through the private account service. Declining leaves the request local. A live answer that passes validation appears in the conversation for review. A usage pause, invalid plan or uncertain result stops the attempt. Check the saved status before doing anything further. Reopening the conversation cannot send the request again. The router uses wording and length as clues and can miss unusual phrasing.

In a disposable project the private rehearsal can present a **Codex · simulated plan**. Read the objective, assumptions, decisions and proposed tasks in the conversation. Each task has a check and can depend on earlier tasks. Reopening the same selection reuses the saved result. The preview offers no approval or execution button. It cannot write project files, assign work or publish a branch. An authorized live chat remains a separate action.

### Enable browser planning

Install the matching web and project binaries and owner modules together. Keep the broker's release layout with `scripts/auth/atomos-projects`, the existing decoder and pinned SDK, and `scripts/executor/qualification.mjs`. Enable the owner listener with `--workspace --planning` only after checking the account reader and project binding. The default listener rejects planning.

Provide a supervisor-owned stream socket at `/run/atomos-planner/client.sock` in a root-owned directory without group or other write access. Use root ownership and mode 0660 for the socket with a dedicated broker-only group. Accept a single connection per client process. Run `python3 -I -B -u /opt/release/scripts/executor/service_role.py project-client` with the accepted stream as standard input and output. Use the isolated project-client properties in [services.py](../scripts/executor/services.py), including a separate non-root identity, private network, read-only client release, empty temporary storage and finite runtime. Exclude the account and project storage. Never record the stream. Verify the service identities, network restrictions, chat exclusion, cancellation and disposable round trip before enabling real access. A missing client stops the review. Disable the flag and socket to withdraw the capability while preserving all claims and usage receipts.

## Inspect a project

Choose **Files** to review committed text, outlines and counts. **Check project plans** queues a local layout check for committed repositories. The file viewer is read-only. Project text can contain untrusted instructions.

## Assign a change

1. Choose **Save plan**. The current version opens in the conversation. **View plan** returns to it later. Check the project, rule and examples. **What will be saved** shows the base and the behavior that can later appear on a branch.
2. **Approve plan** prepares and verifies that version in the project. This step cannot implement, commit or push. After interruption, check **Latest** and **View job**. The same reviewed target resolves to the same job. An earlier approval by itself cannot dispatch anything.
3. After the plan is ready, use **Review work**. Check which repository will receive the result. **Start work** assigns one eligible branch task. A local rule can run unattended. A rule needing Codex waits for separate authority.
4. Check **Latest** after disconnecting. A job can be cancelled while eligible. Completed effects remain. Do not repeat an uncertain submission. **Details** on a prepared plan provides additional local checks and separately reviewed options.

## Implement a rule

Try “Double the input, then add 1” or “Trim whitespace and convert to lowercase”. Check the examples and approve the plan. The separate standalone option below adds local files without making a branch.

1. Prepare the plan as above. From **Details**, choose **Review implementation**. Check the project, revision, Git base, generated function and test cases.
2. Choose **Implement and test** once. You can cancel while queued. Once accepted you can close the browser. The worker needs no live chat, account unlock or further prompts.
3. Return to **Latest** and open **View job**. A passing job adds a new local directory named `rule_KEY` with hyphens converted to underscores. It contains `__init__.py` and `tests.py`. For the score example, `from rule_score import apply` gives a function for which `apply(42)` returns `85`. **Verify implementation** compares the current files with the saved result at the same Git base without executing them. The conversation retains the original result if the files later change.
4. A failed example leaves the destination untouched. Test numbers start at one, with your examples first. Review failures and create a corrected specification under a new key. A cancelled or finished assignment stays closed. An interruption requires inspection before further work.

### Supported rules

Start with `numbers` or `text`, followed by one to four steps separated by ` then `. Spelling and case matter. Numbers support `add N`, `subtract N`, `multiply by N`, `at least N`, `at most N` and `absolute value`. Use decimal integers with no leading zeros, N between −1,000 and 1,000 and examples between −1,000,000 and 1,000,000. Text supports `lowercase`, `uppercase`, `trim`, `collapse spaces`, `hyphenate` and `reverse`. Hyphenation joins words with one hyphen.

Use 2–8 distinct inputs and the same number of outputs. Commas separate values. Surrounding spaces are trimmed. Use nonempty values up to 64 characters within the existing 160-character field and plain ASCII draft limits. The worker adds five boundary cases and checks their expected results using Rust. Private examples become part of the local test file. Use synthetic values.

The **Implement and test** action adds a standalone function only. It cannot integrate that function into existing code, infer a rule from arbitrary prose, run checkout tools, change specification checkboxes, stage, commit or push files. Unsupported drafts can still be published as specifications.

## Implement and commit

On an enabled installation, open a published change, select **Review work** and choose **Start work** once. The assignment covers one local result branch. A linked project also displays its assigned GitHub repository before assignment. Review the disclosure scope in [GitHub publication](github-publication.md). Close the browser whenever you like. Use **Latest** to check the saved activity after reconnecting.

1. The worker checks the project binding, source, approved revision, publication, Git base and Trash revision. It can reuse the exact verified package for this change if it is still untracked. Otherwise it tries the [supported rules](#supported-rules). Neither path starts Codex.
2. If a valid example set needs a different expression, the job waits. The [project supervisor](offline-executor.md#one-project-task) can review that exact waiting task. Only the separate owner procedure can authorize one external request. Without it, the job stays local. A disposable rehearsal uses a simulated answer. The worker parses the expression and generates the source. No message supplies paths, shell commands or replacement tests.
3. The worker runs the generated package against the approved cases and any deterministic boundary cases. It checks the assignment again and builds a commit with a separate Git index. A failed case leaves the current branch and the assignment branch unchanged.
4. Inspect the local branch named `atomos-<task digest>`. Its changes contain the four approved OpenSpec files, the generated package with tests and a [README](git-projects.md#project-documentation) when absent from the base. The parent is the assigned commit, or there is no parent for the first change on an unborn main branch. The active branch, staged work and working files stay unchanged. Only a linked project can queue a verified result for the separate GitHub publisher.

The activity log records the assignment, tool status when applicable, exact application prompt, accepted provider text, usage when reported, generated function, cases, result and commit ID. Inspect an uncertain result by its branch name before taking further action. On restart the same assignment reconstructs the same commit and accepts only that object. It never force-updates a branch. Duplicate assignments return the saved task. Changing the base or approved files requires a fresh review.

### Enable local commits

After the operator activation below, run the matching project command in the private catalog with `--commit-control <workspace-anchor>` and a single JSON input `{"kind":"enable"}`. Use a stopped backup and matching readers before activation. Only use the private control channel from a trusted operator process. Keep the separate simulation driver away from real catalogs. No control action is accepted as a chat message. The existing workspace worker drains local jobs. A waiting job requires a separately configured adapter. A paused or uncertain request cannot be replayed from this screen. Keep project history and its guard together when restoring.

## Review a ChatGPT proposal

Use this option when a small function is easier to describe than to write as a sequence of steps. The local rule compiler remains available with no provider access.

1. Try “Square the input. Examples: 2 -> 4, 3 -> 9, -4 -> 16.” Save and approve the plan. Follow the [example limits](#supported-rules). Include all essential behavior in the requirement and examples. The objective, constraint and source note stay local.
2. Choose **Details → Review ChatGPT proposal**. Inspect the exact prompt, project, revision, Git base, new directory and local tests. Preview is local. If necessary, close the panel, [start live chat](project-workspace.md#everyday-workflow) and reopen the review.
3. Choose **Send, test and apply** once. This authorizes one OpenAI request and automatic local installation on passing tests. The request contains the displayed instructions, requirement and paired scenario. It omits files, prior conversation and other project fields. Choose synthetic examples for qualification. Session limits and unresolved usage holds still apply.
4. Close the tab if desired. The project timeline saves the request and unverified reply separately from the job. Return to **Latest → View job** for the result. On success use **Verify implementation** to read both files against the saved evidence. For this example, `from rule_square import apply` exposes the function. Review it before use.

The model supplies a brief explanation and one expression in a JSON object. Only the expression can affect generated code. The worker accepts arithmetic on `value`, bounded integers, positive literal divisors, `abs`, `min` and `max`, or up to six approved ASCII text transformations. See the exact grammar in the preview. A proposal cannot choose file names, tests, imports, commands, credentials or tools. An unsupported reply is rejected without execution. An ordinary chat reply cannot start work.

The worker derives cases before the request. Recognized local rules include five extra boundary checks. Other descriptions rely on the approved examples alone. A passing job establishes those results only. These creation actions require a new directory. They leave Git staging and history unchanged. The two paths share a destination, so choose one per capability.

**Stop live chat** can prevent dispatch or invalidate an outstanding proposal before its answer is saved. It cannot retract a sent message. After handoff, use **Cancel job** while queued. A failed delivery, stopped session or rejected proposal never triggers an automatic retry. A repeated assignment identifies the original job. Check saved activity after any interruption and publish a new change for a revised attempt.

## Update an existing function

1. Describe a new rule and approve its plan. Specify the full desired behavior and examples for the additional cases. Use the same input type as the installed function. An approval to publish a specification alone never authorizes editing source.
2. Open **Details → Update existing function**. Select the existing package in this project. Each choice shows the number of previously passing cases. Only packages with a completed implementation receipt are eligible.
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
