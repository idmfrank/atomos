# Optional private issue inbox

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

## Review and reply

Open **Inbox** to review up to four waiting requests. Compare the name or destination and the saved text. Choose **Ask for more detail** with replies enabled. The adapter sends a fixed question with a one-use reference on that issue. Copy the JSON in the comment and change only the answer. A reply must come from the original enrolled author on that issue. Keep the answer to 240 bytes. The revised draft returns to review. If replies are off, edit the original issue to add details instead.

**Create project and add request** creates a local project. **Add to conversation** routes a task request to an existing project. Both save a planning message. Use the normal planning and assignment workflow to create executable work. A name collision requires a changed request. Resolve a moved project by dismissing the stale request and opening a new issue. After acceptance or dismissal, use a fresh issue for additional requests. Review is bound to the last imported revision. Edits made between polls can be missed. If a save is interrupted, reload and use **Resume** on the existing receipt.

## Operator setup

1. Register a separate private GitHub App with Issues read/write, implicit metadata read and no webhooks. Install only on the dedicated repository. Use a different application for project publication. Confirm owner, application, installation, bot, repository and submitter numeric IDs. Use a single enrolled author for a named sender.
2. Give the dedicated non-login service identity the private socket and its own state directory only. Install root-owned copies of the workspace-work project binary, `issue_intake.py`, `issue_adapter.py` and the signing helper module `github_publish.py` in the directory specified by the [service](../scripts/executor/atomos-inbox.service.in). No publication key, vault or checkout belongs there.
3. Supply a systemd encrypted credential named `registration` containing JSON fields `app_id`, `slug` and `key` (PEM). Protect both encrypted registration and policy under the privileged configuration directory. The policy uses `repository` (owner/name), integer `repo`, `owner`, `installation`, `app_id`, `bot`, a numeric `submitters` array and boolean `replies`. Start with replies disabled. The registration is decrypted for the service lifetime. Protect the host and retain a separate recovery procedure.
4. Review all four unit templates in `scripts/executor`. Substitute the local catalog identity, catalog directory, workspace anchor, repository ID and slug, and a simple one-word sender alias. Use trusted literal values without systemd specifiers. The socket activates a network-isolated handler as the catalog owner. The adapter cannot choose a catalog command or request project contents. The initial check pins the inbox to the catalog. Changing this binding requires a reviewed migration.
5. Test the catalog on a disposable workspace. Start the socket and test one service invocation before enabling the timer. Separately authorize any fixed responses. Inspect the timer and last service result with `systemctl status atomos-inbox.timer atomos-inbox.service`. Reopen the workspace after a poll. An idle successful poll can leave the service inactive. Verify each request type and a clarification on a private test issue before relying on delivery.

## Recovery

Stop and disable the timer, stop the service and disable the socket before replacing credentials. Revoke the old key or installation at GitHub. Recheck the selected private repository and numeric identities before restarting. Retain the protected catalog, receipts and adapter state as a consistent backup. A changed scope or suspended app stops delivery. Local projects remain usable.

The adapter sends only fixed statuses or a question, reference and receipt marker. It checks the latest pending state before attempting one post. If confirmation is lost it looks for the exact bot comment on that issue. An unresolved post, a closed issue or a marker outside the first 30 comments can hold the outbound queue. Inspect the issue and local receipts privately. Do not clear state to force another post. Retain any unknown outcome for operator review. No general message relay, task execution, model call, publication, automatic purge or automatic repository migration is enabled by intake.
