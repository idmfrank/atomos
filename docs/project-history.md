# One local conversation per project

A [verified Git project](git-projects.md) starts with an instance event at position 1. Every owner client uses that same sequence. Selecting a different branch, opening a second terminal or looking up an old entry leaves the sequence intact. There is no thread selector.

The basic history stores only messages you submit to it. A separate [offline replay upgrade](project-provider.md) adds labeled fixture events in disposable catalogs. Use synthetic data in a disposable catalog. The command never imports chats, sends messages to a provider, executes instructions, writes conversation content to Git or promotes it to curated memory. The [change feature](project-changes.md) can project separately approved engineering fields into the bound checkout. A correction or withdrawal invalidates the linked private draft. It does not erase files already disclosed. Only the separate [offline chat evaluation](offline-chat.md) exposes a narrow view of one disposable replay project over authenticated HTTPS.

## Start and reconnect

Follow the [catalog setup](git-projects.md) to initialize the directory and create a project. Keep the same directory and absolute `$bin`. Stop other clients, back up the catalog and review the [recovery rules](#recovery) before enabling history. Run each request separately. Replace PROJECT with the verified ID. The examples use fixed keys only for a fresh fixture.

```sh
printf '%s\n' '{"op":"enable_history"}' | "$bin"
printf '%s\n' '{"op":"conversation","id":"PROJECT","action":{"kind":"post","key":"0123456789abcdef0123456789abcdef","text":"Compare both proposals."}}' | "$bin"
printf '%s\n' '{"op":"conversation","id":"PROJECT","action":{"kind":"resume","reader":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"}}' | "$bin"
```

Each cursor also identifies the event. New events record Unix seconds in `recorded_s`. Creation times missing before upgrade remain null. Order by position even if the clock moves backward.

The reply to a post gives the project, committed cursor, original target and revision. If the reply is lost, look up the saved key in the original project. A committed receipt resolves the submission. If missing, check the project and retry only the identical request with its original key. A refusal or timeout leaves the outcome uncertain. Never generate a replacement key to resolve that uncertainty.

For each new edit or post, privately generate and save a fresh random 16-byte key encoded as 32 lowercase hexadecimal digits. Give each device a stable random reader ID of the same format. Keys and reader IDs are identifiers within a single owner's catalog. They grant no access. Every conversation operation rechecks the original project and repository binding.

## Actions

Send one JSON object through stdin to EOF. Use `{"op":"conversation","id":"PROJECT","action":{...}}`. The action has a `kind` and only the fields listed below. Use a JSON encoder for arbitrary text.

| Kind | Fields | Result |
| --- | --- | --- |
| `post` | `key`, `text` | Append an owner message at revision 1. |
| `lookup` | `key` | Return a receipt without text, or `missing` in this project. |
| `page` | Optional `before` or `after`, optional `query` | Latest by default. Search current text with a literal, case-sensitive substring. |
| `entry` | `cursor` | Retrieve one event. Follow an edit's target to read the current message. |
| `resume` | `reader` | Start at the earliest unread event or return the latest page if caught up. |
| `read` | `reader`, `through` | Advance through the last contiguous event seen. An older acknowledgement cannot move a reader back. |
| `correct` | `key`, `target`, `revision`, `text` | Replace current text if the original message still has the supplied revision. |
| `forget` | `key`, `target`, `revision` | Remove current text permanently from normal reads and search. |

Use the returned `project:position` cursors unchanged. Pages are chronological with an observed `head`. If `more` is true, continue backward with `before` the first returned cursor or forward with `after` the last, keeping the query. Use a plain page to return to the latest activity. A page reflects current revisions at read time. Rerun a search after edits. No read is acknowledged automatically. Unread counts include creation and revision events. A fresh reader starts before creation.

A catalog lock serializes writes. Commit order defines event order across clients. A delayed request always names its original project. The client must check that project before displaying a result. Clients cannot assign an actor, declare completion or claim verification.

Corrections and forgetting append events referencing the original position. Refresh that entry and invalidate cached text. Only the current body and its content digest are retained. Both are cleared together. A forgotten entry shows a marker and cannot be edited or resurrected by retry. Superseded keys still resolve to receipts but old payloads cannot be compared for replay. A conflicting reuse fails. Discard stale local copies, drafts and retry payloads separately.

See [limits and offline tests](resource-budget.md#conversation-checks). On `capacity`, intake stopped without committing that submission. Preserve the catalog. Do not discard receipts to free slots.

## Recovery

Enabling history explicitly upgrades the catalog from schema 0 to 1, preserving project IDs and creation events. It creates a private `history.guard` beside `projects.db`. Repeating enable on a healthy upgraded catalog is safe. Use only the new binary afterward. Keep the whole directory protected, including SQLite journals.

A project publication, message mutation or reader advance updates a matching random value in both databases in one [attached transaction](https://www.sqlite.org/lang_attach.html). A missing or mismatched guard blocks normal access. The guard cannot detect restoring both files to an earlier matching state, a complete downgrade or deliberate tampering. It does not track label changes or every provisioning checkpoint.

1. Stop clients and resolve pending SQLite recovery before copying. Preserve the complete catalog and its repositories under the [storage policy](storage-lifecycle.md). Retain independent, protected SHA-256 digests of the stopped files, the backup generation and a record of later changes including forgetting.
2. Before opening a restored catalog, verify the current approved generation and both digests independently. Reconcile later changes with the owner. Keep stale or uncertain copies offline. Never expose older text to recover a missing event. Expire obsolete backups under the owner's retention policy.
3. Preserve original directory and repository identities. Check current bindings, receipts, reader positions and forget markers before resuming. If enabling was interrupted or files disagree, preserve both files and journals for review. Never regenerate the guard or run an older binary to bypass refusal. Roll back to a verified pre-upgrade backup only if no later changes can be lost.

SQLite [secure deletion](https://www.sqlite.org/pragma.html#pragma_secure_delete) is enabled for message updates. Filesystem snapshots, old backups and independent clients can retain copies. The fixture covers a stopped file restore in place. Relocation, automated backup reconciliation, power loss and production recovery remain separate release checks.
