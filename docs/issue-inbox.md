# Optional private issue inbox

In a [GitHub-first workspace](github-first-repositories.md), the owner must confirm the private repository destination for new project drafts. Resume the draft after verified creation to attach the original message. The inbox app receives no provisioning permission.

For a project enrolled in [automatic merging](github-publication.md#automatic-merging), publishing a task branch is an intermediate step. A delivery needed for issue completion must reach a verified default branch. A conflict, rejected update or missing confirmation keeps the issue open. Existing lookups, dismissals, local checks and enrollment cutoffs retain their separate rules.

An operator can enroll one dedicated private GitHub repository. With no enrollment the workspace has no inbox button and needs no GitHub access. The sender label and portrait identify the configured channel. They cannot distinguish people or assistants using the same account. The numeric GitHub author stays on the draft.

## Send a request

Open a new issue. Its title is for readers. Put exactly one JSON object in the body, without a code fence. For example, to propose a project use

```json
{"version":1,"kind":"create_project","name":"Library","intent":"Track loans","constraints":["Keep data local"],"tasks":["Record a loan"],"checks":["Returns clear the loan"]}
```

For an existing project, select it in the workspace, open **Inbox**, copy the project ID and replace the example ID below.

```json
{"version":1,"kind":"create_task","project_id":"11111111111111111111111111111111","intent":"Show overdue loans","constraints":[],"tasks":[],"checks":["A returned loan is absent"]}
```

Use plain text. Include at least one check. Keep each entry within 240 UTF-8 bytes, the project name within 64 bytes and the whole issue body within 8192 bytes. Limit lists to 8 constraints, 12 tasks and 8 checks. Unsupported bodies, pull requests, unrelated comments and unrecognized senders are skipped. A closed issue stops new imports. Closing it does not remove a local draft. Review or dismiss that separately.

## Choose a project remotely

**Privacy.** Every reader of the private issue repository can see disclosed project names and stable IDs, including projects without a GitHub link. Disabling lookup leaves earlier comments in place. Keep this capability off unless all readers may see those fields.

For a remote assistant, use this procedure when the owner asks to add a task.

1. Keep the original intent, constraints, tasks and checks unchanged at the requester. If there is already one verified active ID for the intended destination, submit the normal task directly.
2. If the destination is unclear, open a fresh issue in the enrolled private repository with exactly this body. Keep the task pending. Do not put its text into the lookup.

~~~json
{"version":1,"kind":"list_projects"}
~~~

3. Wait for the enrolled bot on that issue. Verify the authenticated repository, issue, author and response correlation. Present the names as plain data. Distinguish duplicates with IDs. Ask the owner to select even if there is only one match. With zero results, a missing page, stale selection or an uncertain response, keep the task pending. Never guess a project, run name text or silently create a project.
4. After confirmation, open a **new issue** with the existing `create_task` body, adding only the selected canonical `project_id`. Confirm the task is pending local review. Do not edit the lookup issue into a task. If the user changes their mind, discard the requester-side pending task.

A sample response for repository ID 12, issue ID 17, number 3 and author ID 8, using the exact one-line query above without a trailing newline, follows.

~~~json
{"issue":17,"kind":"project_list","number":3,"pages":[[{"id":"11111111111111111111111111111111","name":"Library"}]],"receipt":"adc849d31ed6f9be836f838a0201929d7a956b840394c1a2928f975cafbfbcb0","revision":"a67c085a1db8f40a3bbda386fe8026b936dbb440ea437b4e97e26ce8696184de","total":1,"version":1}
~~~

The task example above is the follow-up for this selection. Each response is one fenced JSON comment, at most 16,384 ASCII bytes. All pages travel together, sorted by lowercase 32-digit hexadecimal ID. Pages contain eight entries except the last. The empty shape is `"total":0,"pages":[[]]`. The 32-project limit matches the catalog. Overflow or invalid data stops delivery. Names are 1 to 64 UTF-8 bytes. No descriptions, files, project paths, linked repository names, access details or task contents are returned.

The revision is SHA-256 of the raw UTF-8 query. The receipt is SHA-256 of `list-projects-v1:<repo ID>:<issue ID>:<number>:<author ID>:<revision>`. These values identify the request. Verify the actual bot identity independently. Use [issue_discovery.py](../scripts/executor/issue_discovery.py) with authenticated GitHub facts. `PendingTask.prepare` freezes the four original fields, or returns the normal envelope immediately for a trusted `verified_id`. If the result is a pending task, send only its `lookup` property. Keep the pending value private in the requesting assistant's conversation. Use `read_choices` and `select(..., confirmed_id=...)` after reading the bot comment. Only the requester submits the fresh issue. This library has no transport or model access.

## Review and reply

Open **Inbox** to review up to four waiting requests. Compare the name or destination and the saved text. Choose **Ask for more detail** with replies enabled. The adapter sends a fixed question with a one-use reference on that issue. Copy the JSON in the comment and change only the answer. A reply must come from the original enrolled author on that issue. Keep the answer to 240 bytes. The revised draft returns to review. If replies are off, edit the original issue to add details instead.

**Create project and add request** creates a local project. **Add to conversation** routes a task request to an existing project. Both save a planning message. Use the normal planning and assignment workflow to create executable work. A name collision requires a changed request. Resolve a moved project by dismissing the stale request and opening a new issue. After acceptance or dismissal, use a fresh issue for additional requests. Review is bound to the last imported revision. Edits made between polls can be missed. If a save is interrupted, reload and use **Resume** on the existing receipt.

## Restricted project selection

For a limited picker, use `--issue-inbox-selected <anchor> <repository-number> <owner/repository> <alias> <absolute-selection-file>` in the existing private catalog service instead of `--issue-inbox-discovery` and its arguments. Require the [reviewed selection format](renewable-discovery.md#select-projects-privately) and an explicit operator decision for this separate channel. Retain the adapter enrollment, fresh issue cutoff, repository and author checks. Do not leave an unrestricted discovery listener alongside it.

Only selected active IDs appear in the list, in inbox ID order. New targeted drafts must also match. An expired or stale list blocks both. The policy does not withdraw old comments or pending drafts, restrict new-project proposals or revoke previously authorized notifications. Review these separately. A failed lookup never falls back to the unrestricted catalog.

## When an issue closes

A [verified maintenance result](project-workspace.md#local-project-tasks) can qualify for an enrolled request. A draft, an unsupported observation alone or an earlier application acceptance cannot complete a later task. A README requires [verified GitHub delivery](github-publication.md#verified-readme-delivery), even if the local evidence is complete. Projects without a destination can continue working locally. Earlier issues remain outside automatic closure. Check the remote file and close those issues separately.

A project lookup and its follow-up task are separate issues. After **Add to conversation**, the task panel shows the request as **Ready to plan** with the issue number and creation time. Saving a plan or starting a supported build for that exact message replaces the request with its normal work entries. Reading or saving the request never starts work.

Automatic closing is optional. A fresh request must have a confirmed reply from the enrolled bot. The adapter checks the same issue and latest reply again before changing its state.

| Request | Eligible outcome |
| --- | --- |
| Project lookup | The bot delivered the complete list, including an empty result. Read its reply even if the lookup has already closed. |
| Project or task adopted into a conversation | The original message led to a checked collection or application preview that the owner accepted. If acceptance queued a release, GitHub delivery must also be verified. |
| Verified local work | The reader rechecks the exact adopted message, assignment and pinned evidence. File presence checks can finish locally. A guide additionally requires a matching active binding, task commit and remote file receipt. A documented unsupported result qualifies only when the original check expressly accepts that evidence. |
| Owner dismissed the draft | The bot confirmed the dismissal. The issue closes as **not planned**. |

Receipt, clarification, planning, an unreviewed build and an unrelated success in the same project leave work open. Requests without linked verification, including unreviewed documentation and command-line programs, need manual verification and closure. Use the actual result to decide. A bot comment or a claim in the conversation cannot certify a build.

## Operator setup

1. Register a separate private GitHub App with Issues read/write, implicit metadata read and no webhooks. Install only on the dedicated repository. Use a different application for project publication. Confirm owner, application, installation, bot, repository and submitter numeric IDs. Use a single enrolled author for a named sender.
2. Give the dedicated non-login service identity the private socket and its own state directory only. Install root-owned copies of the workspace-work project binary, `issue_intake.py`, `issue_adapter.py`, `issue_completion.py`, `issue_discovery.py` and the signing helper module `github_publish.py` in the directory specified by the [service](../scripts/executor/atomos-inbox.service.in). No publication key, vault or checkout belongs there.
3. Supply a systemd encrypted credential named `registration` containing JSON fields `app_id`, `slug` and `key` (PEM). Protect both encrypted registration and policy under the privileged configuration directory. The policy uses `repository` (owner/name), integer `repo`, `owner`, `installation`, `app_id`, `bot`, a numeric `submitters` array and boolean `replies`. Start with replies disabled. The registration is decrypted for the service lifetime. Protect the host and retain a separate recovery procedure.
4. Review all four unit templates in `scripts/executor`. Substitute the local catalog identity, catalog directory, workspace anchor, repository ID and slug, and a simple one-word sender alias. Use trusted literal values without systemd specifiers. The socket activates a network-isolated handler as the catalog owner. The adapter cannot choose a catalog command or request project contents. The initial check pins the inbox to the catalog. Changing this binding requires a reviewed migration.
5. Test the catalog on a disposable workspace. Start the socket and test one service invocation before enabling the timer. Separately authorize any fixed responses. Inspect the timer and last service result with `systemctl status atomos-inbox.timer atomos-inbox.service`. Reopen the workspace after a poll. An idle successful poll can leave the service inactive. Verify each request type and a clarification on a private test issue before relying on delivery.

### Enable discovery separately

Existing configurations need no migration. The original handler denies lookups. Stage matching reviewed catalog and adapter files first. Run the [discovery tests](resource-budget.md#optional-issue-intake) before serving a real catalog. A separate private test installation is optional. An existing private inbox can host a controlled test with its current Issues-only app. Never widen the installation for testing.

For a shared inbox trial, keep real discovery disabled. Obtain owner approval for the test issue and one fictional response.

1. Rehearse the complete flow with external networking blocked. Capture only the verified synthetic project list from a disposable workspace. Check the selection and follow-up task in that workspace.
2. Pin a new lookup by repository, author, issue ID, number, body and revision. Pause routine polling for the switch and wait for any running poll to finish. Run the trial with separate receipts, no access to the real catalog, socket or queue, and the existing protected app credentials. Use only the pinned issue and the synthetic result. Do not process or reply to unrelated requests. Check the latest issue number before enrollment.
3. Verify the usual installation, bot, privacy and scope checks. Confirm one exact comment after reopening the receipt journal. Stop on any ambiguity and keep the journal. Do not retry a send or post a test task to the real inbox.
4. After a successful trial, include the trial issue in the enrollment cutoff below. Verify the real catalog privately through the restricted socket before resuming normal polling. A trial alone does not grant disclosure permission.

With polling and socket activation stopped, use the following two switches together.

- In the catalog service template replace the argument `--issue-inbox` with `--issue-inbox-discovery`. Keep the existing fixed anchor, numeric repository ID, slug and alias. The new socket operation accepts only `kind=list_projects` and that exact anchor, numeric repo and repository slug.
- Keep the private policy's `replies` boolean true and add a `discovery` object. Use the real anchor and set `after_issue` to the highest existing issue or pull request number at enrollment, including closed items. Use 0 only in a new empty repository. This prevents delayed disclosures for historical requests. For example, a policy fragment is `"discovery":{"anchor":"11111111111111111111111111111111","after_issue":27}`.

Reload the service definitions and restart the private socket and timer. Confirm a fresh lookup, confirmation and normal task review. Test with replies off and with the original handler to verify denial. To revoke, stop polling, remove the policy object, restore the original handler and restart as above. Recheck existing comments privately. No new web endpoint, GitHub permissions, inference credential or publication grant is needed.

### Enable automatic closing separately

Stop the timer and allow any active poll to finish. Back up the catalog, adapter journal, installation policy and programs together. Install matching workspace, catalog and adapter versions. Rehearse the [offline checks](resource-budget.md#optional-issue-intake) before changing the private policy.

Keep replies on. Add a policy entry like `"close_completed":{"after_issue":27}`, replacing 27 with the highest issue or pull request number at enrollment, including closed items. Use zero only in a new empty inbox. Resume the timer. Existing replies are not backfilled. To disable closing, stop polling, remove the entry and restart polling. Retain the journal across switches. This policy does not enable project discovery.

On an idle poll, the adapter considers one request in rotation. It checks the scope, issue ID and number, author, body, revisions of any answers, and the exact bot comment. It holds changes for review, including later activity on the issue or more than 30 comments. A close is claimed locally before one GitHub update and checked by readback. If interrupted, the adapter may read the outcome again. It never repeats an uncertain update or closes a manually reopened issue again. Inspect held cases privately. Preserve the journal and manually reconcile the issue with the project outcome.

## Recovery

Stop and disable the timer, stop the service and disable the socket before replacing credentials. Revoke the old key or installation at GitHub. Recheck the selected private repository and numeric identities before restarting. Retain the protected catalog, receipts and adapter state as a consistent backup. A changed scope or suspended app stops delivery. Local projects remain usable.

For discovery the private poll journal holds one `discovery:<issue ID>` row with the number, scope digest, receipt and status. The adapter stores a response digest and marks the attempt before posting. A restart checks the first 30 comments for an exact match from the verified bot. A missing, edited or unconfirmed result stays held for operator review. Inspect the journal and original private issue together. Keep attempted, sent and held records intact. Never reset an attempt to force another post. The operator must review retention at 2,048 discovery receipts. No project names are cached in that journal.

Ordinary intake sends fixed statuses or a question, reference and receipt marker. It checks the latest pending state before attempting one post. If confirmation is lost it looks for the exact bot comment on that issue. An unresolved post, a closed issue or a marker outside the first 30 comments can hold the outbound queue. Inspect the issue and local receipts privately. Do not clear state to force another post. Retain any unknown outcome for operator review. No general message relay, task execution, model call, publication, automatic purge or automatic repository migration is enabled by intake.
