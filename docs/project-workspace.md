# Project workspace

## Command-line programs

Use a fresh local project without a GitHub link. Describe the computation, what goes in and what should come out. For example, try “Build a command-line tool that takes a JSON list of readings. Return the largest drop between consecutive readings, or zero if there is no drop.”

1. Local work and clarification take priority. For a clear JSON utility, **Review program** can skip a separate planning call. An eligible plan with saved answers can also use this review. Use the latest message and keep live chat off.
2. Check that a Linux tool with one JSON input and one JSON output fits your goal. Review the exact text before approving one Codex request. Cancel if that scope is wrong. There is no file access, package installation, network access, hosting or publication for the proposed code.
3. After the request completes you can leave the page. Open the project again to see the local result. **Tested files** includes the README, source, launcher, examples and requirements. Keep the directory structure when downloading. Review the code and use the documented isolated Linux environment.
4. Check an input outside the examples. A passing result means the saved machine-readable checks and proposed examples passed. Review prose requirements separately. A stopped build never requests another response automatically.

If a check fails, the worker tries a narrow local repair without asking for another model response. A unique change must pass every check twice. **Review correction** appears only when a separate Codex request is eligible. The review includes the original request and previously generated code. It may include a failing generated example. Saved plan checks stay private. Cancel to leave the failure in place. A correction gets one run against the original checks plus any new examples. A second failure stops work. This corrects a first build.

### Change a completed program

1. With live chat off, send one change in the same local project. Choose **Revise program** to apply the latest message to the most recent tested version. The worker can continue with the browser closed.
2. A complete example such as `For 0, return false.` lets the worker check whether a simple comparison change is enough. For a change in plain language, such as adding an upper bound, **Review revision** shows exactly what a single Codex request would share. Cancel to keep the current files without sending.
3. Compare **Tested files** with **Previous files** after success. Try an input of your own. Existing examples are mandatory. If you need to reverse an earlier expected result, the worker stops and explains the conflict. A failed revision leaves the last checked result available.

See [program setup and limits](offline-program.md#workspace-builds). Complex interfaces, existing source trees and background servers need other workflows.

## Offline card collections

Start in a new project without a GitHub connection. Describe an offline browser collection with two to six named text fields. Write the list as “with title, shelf and notes fields”. Ask to add, edit, remove, search, filter by the second field and save locally. The title of the project names the app. A reviewed inbox request can serve as the message. Accepting that draft only adds it to the conversation.

**Build locally** shows up for a supported latest message. Check the proposed scope first. The match is a limited text pattern and can miss a requirement. If any feature is absent, clarify the request instead. The four tasks cover listing, editing, finding and retaining cards. The worker runs their shared checks even if you close the workspace. A new message before execution invalidates the assignment.

After the build, look for **Ready to test** and the short commit ID in the conversation.

1. Choose **Open app**. Try adding, editing, finding and removing sample cards. Expand **What to test** to compare the checks with your request. Close the preview to discard sample cards and leave the decision pending.
2. Choose **Tested files** to read or download the app, tests, both guides and four requirements. **Files** also opens this list on the latest page. **Browse default branch** shows a separate view which may still be empty.
3. Select **Download offline app** and open the HTML in a regular browser. Choose **Save to new file** and pick a new, empty JSON file in a private folder. Add two sample cards, edit one and remove the other. Wait for the verified save message. Close the tab and reopen the HTML. Choose **Open data file** and select that same JSON file. Confirm only the edited card remains. If direct saving is unavailable, choose **Download copy** after each change and reopen the latest copy. A download request alone cannot confirm the file was saved. The app supports up to 500 cards. Older builds or requests for browser storage use the browser profile instead.
4. Choose **Accept this build** or describe the problem and choose **Request changes**. A decision is final for that commit. It stays in the conversation. Feedback does not schedule a new build. Collection acceptance never publishes to GitHub.

If the workspace cannot verify the build, close the dialog and choose **Latest**. Check the task branch and saved checks before trying again.

### Repair a collection

For an unlinked collection, use **Request changes** on the exact version that failed. Describe the symptom and when it happened. A report already saved on that version works too. For older browser storage versions, **Repair and test** assigns one private revision at a time. Keep live chat off. You can close the workspace once it is queued. Changing the conversation before verification stops the repair.

The worker checks the original files, simulates a missing browser entry and tests a replacement that waits for a database transaction to finish before confirming the save. The original branch and review stay intact. **Tested files** now follows the new commit. Three checks stay complete. The storage check needs your browser result.

For a browser database revision, keep the old file and profile. Add two samples, edit one and remove the other. Wait for the save confirmation. Close the tab and reopen that exact file in the same profile. Only the edited card should remain. The private preview always forgets its samples.

If the browser database version still loses cards, report what you saw on that revision. The worker compares both reports and checks the previous branches. **Repair and test** can now offer a separate data file if your request permits one. After testing the missing-store scenario and checking the file version, it records its findings in the conversation. This simulation cannot determine what happened on your device.

Download the revision and follow the data file test above. **Read earlier browser cards** checks for accessible older cards under the original key. It opens a copy for you to inspect and save separately. It cannot recover inaccessible cards. A previous file and profile may still be needed.

For unrelated feedback, a file restriction or a failed file revision, **Prepare planning review** copies the report and short build identifier into a planning request. Review what will be shared before authorizing Codex. No files are attached. Planning cannot apply a patch. There is no automatic retry, external call or publication.

## Local project tasks

A saved maintenance plan can use the accepted browser application or the current repository commit. Choose **Review local build** on a new plan. For a waiting app design that belongs to a maintenance request, choose **Review local tasks**. Read the selected revision and operations. Choose **Run local tasks** for local checks. When a repository is linked and a guide is planned, choose **Run and publish README** or **Keep results local**. You can leave the browser while the worker runs.

Read the evidence under each task. The worker can inventory files, check literal filenames from your request, compare specification excerpts with entry source, inspect a browser save flow and prepare a root README. Unrecognized work stays blocked. An unavailable save flow is reported as unsupported. Possible storage code needs a browser test. A checked report does not establish that an item survived reopening.

Choose **Read README** and **Download README.md** to keep the private candidate. Existing tracked guide text stays at the beginning. The worker verifies the complete changed path list and reads back the document. Local verification leaves your working copy, branches and published files unchanged. A separate worker pass reviews the result automatically, including assignments left in review by an earlier release. No extra model use is authorized.

**Local request complete** confirms file checks. **README verified locally** means a private guide passed the supported checks. You can read or download a verified guide without another approval. The verifier checks literal file presence or a new guide with source citations, visible labels, specification excerpts, a test entry point and an isolated diff. An existing guide with prose, unfamiliar requirements or incomplete evidence stays in review. The worker does not run repository scripts or determine full application conformance from text.

**Unsupported · documented** means the request explicitly allowed an evidence-backed report as an alternative to observing a saved item after reopening. The task stays outside the passing count. The report records which steps could not run. A possible storage path needs an actual browser check. Neither an unsupported observation nor a model opinion establishes persistence.

To deliver an existing private guide, choose **Review delivery**, check the exact document and destination, then choose **Publish README**. The worker creates a branch and the publisher checks the remote file even after you close the browser. Choose **Latest** to check progress. After **GitHub delivery verified**, choose **View README on GitHub** to open the exact revision. The repository home page shows the default branch. On projects enrolled in [automatic merging](github-publication.md#automatic-merging), the review names that branch. Wait for **Default branch verified**. The README link then opens the revision checked there. If the merge needs attention, inspect the branch and repository rules before doing more work. [Delivery details and recovery](github-publication.md#verified-readme-delivery).

If verification stops, inspect the original evidence in the task panel. No new model call or retry is scheduled. [Inbox reconciliation](issue-inbox.md#when-an-issue-closes) is separate from the local result.

## Everyday workflow

Projects, task entries and conversation events show available dates and times in the browser’s time zone. Earlier records without a trustworthy date show an unavailable date or omit the timestamp. An enrolled [private issue inbox](issue-inbox.md) adds a separate review button and labels adopted messages with the configured sender.

Sign in with the owner account. Choose a project in the sidebar or use **New project** to create a local Git checkout and private bare origin. Only the original project and projects created here appear. The name is a display label. The browser cannot specify paths, bind an existing checkout or create a hosted repository.

**Working locally** means GitHub is optional. Continue planning, assigning supported work, testing and reviewing previews. Connect a repository when you want to publish. A pending link does not pause work. Linking cannot publish previous local decisions. Open the result branch for its [README and specification links](git-projects.md#project-documentation).

Each project has one saved conversation. **Earlier** reads older messages and **Latest** returns to the end without sending. After a successful switch or creation the browser remembers the project ID, including across sign-out. On refresh or sign-in it reopens that project if still listed. With no usable preference it opens the active project or, failing that, the original. Open tabs stay independent. Selecting a different project never transfers a live session. Clearing site data forgets this preference. Unsent composer drafts stay on this page. Finish or clear one before switching. Reloading or signing out clears it.

In a work-enabled project, read the status below the project name. Ask “What are your tasks?”, “What’s running?” or “What do you need from me?” for a fresh local check. Recognized questions and “I already told you” are temporary lookups and leave no new message. Other wording may be treated as a request. The count covers saved plan tasks in this project. Recent tasks and reminders use only the displayed page. The GitHub indicator shows configuration without checking remote availability.

**Ready for planning** shows the earlier requests available for a private Codex review. Check the quoted text. You do not have to repeat those requests. On a configured workspace, leave live chat off and choose **Review planning**. The first view is local. Check the selected words before unlocking the account. The [second decision](workspace-work.md#assisted-planning) covers one proposal. **Planning blocked** explains what prevents progress. **Waiting for you** includes a question you can answer in the conversation. **Manage projects** contains Trash and deletion.

**Tasks** opens on the right on wide screens. On smaller screens expand it above the conversation. Active and queued jobs appear first, followed by waiting work, planned steps and task history. Select a step to see its check and any earlier steps it depends on in the same plan. Use **Latest** to refresh. A whole build may cover multiple steps. Its commit and GitHub delivery have their own results. The list is read-only and the conversation remains the place to make decisions.

Choose **ChatGPT access → Start live chat** and review the session duration, prior usage and scope. A [saved vault](server-vault.md) is selected automatically when available. There is no message count to choose. Stop at any time. Access ends after four hours or earlier on a usage pause, uncertain delivery or full usage journal. The [journal](owner-auth.md#project-chat-session) records each attempt across sessions. Planning and build approvals still cover one request each. Confirm only if [the account conditions](owner-auth.md#project-chat-session) hold. In a work-enabled project, **Send** or Enter stays local even during a live session. Only **Ask ChatGPT instead → Send to ChatGPT** submits ordinary live chat. During a follow-up choose **New request** first to leave the question. In a chat-only installation the composer is labeled **Message ChatGPT** and Enter submits a live message. Shift+Enter adds a line. ChatGPT replies are unverified text. For ordinary chat only the current message and up to two recent completed live exchanges from the same project are shared, including earlier sessions. Local notes, files, simulations, the initial qualification message and other projects stay out. The local history can be longer than the context the model sees.

Switching projects leaves the previous session in place. Stop it before opening another. Closing a tab or signing out does not revoke an approved session. A claimed request can finish after Stop. Check Latest after a disconnect. Never retry uncertain sends. After an uncertain creation check the list first. Resubmitting the unchanged form in the same tab reuses its request key. If creation cannot be reconciled, inspect the private catalog before creating another project.

Start a [local conversation](workspace-work.md#plan-a-task) from the composer. Local questions and review appear alongside your messages. **Options → Continue here** resumes from one owner message. **Files** opens read-only inspection. **Details** on a prepared plan offers separate implementation and [provider review](workspace-work.md#review-a-chatgpt-proposal) options. A provider reply cannot approve work.

## Conversation attribution

Your messages use the configured Linux owner's AccountsService PNG when available, with a generic fallback. The signed-in workspace requests the icon from the same origin. The server uses the authenticated account and never accepts a file path. The instance uses a [private portrait](instance-avatars.md#workspace-icons) and the site's short host label. Local planning and clarification use the same identity. Codex uses its own optional icon. If an image is unavailable the label remains visible. ChatGPT and Codex have distinct marks and visible labels. A returned project proposal is labeled **Codex · unverified**. The separate **Codex · offline simulation** label identifies rehearsal data. The instance reports the test and commit result independently. These labels convey attribution, not evidence of successful execution.

[Implementation activity](workspace-work.md#implement-and-commit) appears in the project timeline with a task identifier. The saved prompt and reply are plain text. Intermediate credentials, session secrets, private service bindings and hidden model reasoning do not belong in chat.

## Delete and restore

In a work-enabled workspace, select the project, close live chat and finish or cancel outstanding jobs. Choose **Delete project**, type the exact name and choose **Move to Trash**. Cancel leaves everything in place. Keep one active project. You can move the original project to Trash without removing its account records. Resolve interrupted work or pending publication before moving a project.

**Trash** lists removed projects. Choose **Restore** beside the name to reopen the same repository and conversation. If the connection drops, reload and check the sidebar and Trash before acting again. A stale tab cannot repeat an earlier deletion after restoration. Already displayed text in another tab remains visible until refreshed.

Moving a project to Trash invalidates its GitHub link for publication. The previous publisher stays idle after restoration. Ask the operator to [reconnect it](github-publication.md#trash-and-restore) before assigning new work for publication. Earlier commits and published branches stay in place.

This is reversible removal from the browser workspace. It preserves Git files, saved messages, drafts, usage accounting and completed work on the server. It does not release a name, space or a catalog slot. There is no purge button. Treat Trash and backups as private data. Local maintenance commands retain their own access.

## Operator contract

This is an opt-in release candidate for an existing qualified catalog. Use disposable data for qualification. Keep [the single-project lab](offline-chat.md) separate. Stop previous senders and reconcile any outstanding deliveries. Back up the stopped catalog, witness, repositories and private account state together. Verify recovery in isolation. Never restore stale counters or account files over newer usage.

- Build the entry with `browser-session` and the project command with `chat-session`. Start the entry with `--workspace ORIGIN ADDRESS PREFIX OWNER IPC_DIRECTORY ANCHOR`. Use the original qualified project ID as ANCHOR.
- The restricted catalog bridge must run only `atomos-projects --workspace ANCHOR` in the protected catalog. The catalog process needs local Git and write access for new project directories. The web service needs neither catalog nor vault access. Keep the same private HTTPS, origin, sign-in and CSRF checks.
- Use the [owner service isolation](owner-auth.md#browser-session-service) with a separate private `workspace.sock` listener and `node browser-session.mjs ACCOUNT_DIR CATALOG_DIR ANCHOR --workspace`. Keep the matching project binary beside the service. Never expose its owner-only `--workspace-session ANCHOR PROJECT` command through the web bridge.
- Membership is recorded with the creation intent. Incomplete projects cannot open. The initial answered browser receipt remains the account trust anchor. The existing encrypted journal stays in place. The owner compares its record count to the sum of project send counters and refuses a mismatch. An ambiguous delivery blocks further sessions. Never mix senders or use a per-project journal.
- Workspace enrollment and context revocation use additive tables and triggers. After a second project uses the account, a legacy single-project sender cannot reconcile the global count. Roll back to login-only access if necessary, preserve all current stores and reconcile with the matching workspace build. Do not downgrade writers. Use matching entry, broker, worker and catalog binaries with Trash support before the first deletion. Older builds can expose removed entries again.

Installation, startup policy, real provider calls and repository execution require separate review. This mode does not grant GitHub access, read repository files into prompts, or execute instructions from ordinary replies.

## Workspace startup

Use the optional [systemd drop-in](../deploy/workspace-boot.conf) only with a reviewed private workspace entry and a service manager supporting direct restarts. The base unit must require and follow both restricted sockets, order itself after and conflict with the login-only listener, and name that listener as its failure handler. Keep the broker socket-activated. Keep the independent worker enabled. Never place account secrets in a unit.

1. Check a stopped recovery copy, idle delivery state, closed grants, trusted HTTPS, login-only recovery and both private sockets. Validate the combined unit with the host service manager. Preserve the previous executable, configuration and boot selection.
2. Install the drop-in under the workspace service, reload the manager and test a cold entry start with both sockets initially stopped. Verify the private listener, certificate, unauthenticated denial, project histories and worker. Switch boot enablement from login-only to the workspace. Only one listener should be enabled.
3. The entry waits for network readiness and retries failed starts every 20 seconds, allowing six starts in five minutes. Direct restarts defer login-only recovery until retries are exhausted. Check for a recovery page if the workspace fails. If necessary disable and stop the workspace, restore login-only startup and verify access. Preserve all current data and usage.
4. After an authorized reboot verify a new boot, both sockets, private HTTPS, worker and saved conversations before opening a provider session. Sign in again. Select a second project once, then reload. Confirm the correct history and no new send. A restart cannot unlock a vault or approve another message. Reconcile uncertain deliveries before continuing.
