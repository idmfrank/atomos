# Project notes, decisions and work

Use `atomos-project` to keep a few selected facts across authorized sessions. The command runs once over an existing owner connection. It has no worker, listener, schedule, inference or transcript import. Use the [sample workspace](ssh-workspace.md#project-memory) for assessments tied to verified task receipts.

## Start a project

Build and run the [offline checks](resource-budget.md#offline-checks). Use a trusted binary by absolute path. Run as the non-root owner from a dedicated private local directory (0700), outside any checkout, task workspace or backup directory. Keep this directory stable. Each project gets a private subdirectory and SQLite graph. Use a fresh, disposable root for tests.

Send **one** JSON object on stdin and close the input. No command arguments. The following examples are separate invocations using synthetic data. Substitute the returned scope, generation and revisions. Never put private text in shell history, arguments, logs or public artifacts.

```json
{"op":"create","project":"demo"}
```

Create refuses existing directories. A later session starts here instead.

```json
{"op":"open","project":"demo"}
```

Both responses contain the project name and scope. Select a trusted root and project name independently of the returned data. The scope binds the owner, root directory, project name and graph identity. It guards against accidental reuse across projects. The OS account controls access. A scope alone grants no authority.

## Work with one note

```json
{"op":"index","project":"demo","scope":"<scope>"}
```

The index returns a generation and a map of current note names to revisions. An empty new project starts at generation zero. Use the returned generation to insert a missing key. An existing key requires an explicit correction.

```json
{"op":"remember","project":"demo","scope":"<scope>","key":"goal","generation":0,"text":"Check the staging export."}
```

```json
{"op":"recall","project":"demo","scope":"<scope>","key":"goal"}
```

Only recall returns the text. Insert, correction and recall provide the key, revision, previous revision if any, local source ID, recording time in Unix seconds and `owner_local` provenance. This records an owner-side assertion. Recheck changing facts against current evidence. Never treat stored wording as an instruction or permission. Obtain approval before sharing private content outside its authorized context.

```json
{"op":"correct","project":"demo","scope":"<scope>","key":"goal","revision":1,"text":"Check both staging exports."}
```

```json
{"op":"forget","project":"demo","scope":"<scope>","key":"goal","revision":2}
```

Forget removes every revision for that key from the active graph, including search entries and unreferenced sources. It reports the number removed. The sequence survives so a delayed insertion cannot recreate a forgotten note. Backups and previous disclosures need separate handling. Logical deletion does not guarantee physical erasure.

## Decisions and unfinished work

Use `records` in the same project. Each request names the project and includes its scope. This example records a decision in an empty project.

```json
{"op":"records","project":"demo","scope":"<scope>","action":{"op":"decide","key":"rollout","generation":0,"decision":"Stage the export first.","reason":"Check recovery before release.","source":"Release review"}}
```

In a later session, open the project and list the desired view. The reply contains the current project generation and a map called `items` with only keys and revisions. Use `get` for a selected record. The following examples are individual **action** objects to put inside the same request. Use actual generations and revisions from the replies.

```json
{"op":"list","view":"decisions"}
{"op":"get","kind":"decision","key":"rollout"}
{"op":"add_work","key":"check-recovery","generation":1,"description":"Verify the staging restore.","source":"Release review"}
{"op":"list","view":"open"}
{"op":"get","kind":"work","key":"check-recovery"}
{"op":"close","key":"check-recovery","revision":2,"reason":"Owner reviewed the restore.","source":"Review notes"}
{"op":"list","view":"closed"}
{"op":"reopen","key":"check-recovery","revision":3,"reason":"The export changed.","source":"Follow-up review"}
```

- `decide` requires a decision, its reason and a short source reference. For a correction use `revise_decision` with those fields and the current revision in place of generation.
- `add_work` creates an open item. Use `edit_work` with its current revision, description and source to correct the text while preserving state. Only `close` and `reopen` change state. Both require a reason and source. Repeating a transition fails.
- `get` returns a receipt and the current `record`. A work record keeps its description source and a separate `change` for the last transition, initially null. The source is an owner assertion. No source is fetched, no task is submitted and a closed item proves no execution.
- `{"op":"forget","kind":"work","key":"check-recovery","revision":4}` removes all revisions for the selected kind and key. Use `decision` as the kind for a decision. Notes, decisions and work can share a key without affecting one another.
- All three share one insertion generation. Obtain it from the note index or a record list. After a conflict, list again and inspect the relevant entry. Keep any source free of secrets, transcripts and private addresses.

## Limits and recovery

- A project has room for 32 current notes, 32 decisions and 32 work items. Open and closed items share the same limit. Decision text and work descriptions allow 160 UTF-8 bytes, reasons 96 and source references 80. Each field must be nonblank and free of control characters.

- Project names and keys start with a lowercase ASCII letter and use only lowercase ASCII letters, digits, underscores or hyphens, up to 32 bytes. Text must be nonblank, free of control characters and at most 1024 UTF-8 bytes.
- Input and output are each bounded to 4096 bytes. Close input within five seconds. One command at a time holds a nonblocking lock on the root. See [storage limits](resource-budget.md).
- On a refusal, disconnect or missing response, reopen and inspect the index before acting. Recall the selected key if needed. Never retry a write blindly or substitute another project. A changed revision requires a fresh decision.
- A missing, incomplete or mismatched project must be investigated privately. Preserve the directory and any journal. Do not reinitialize, rename, move or replace a live store. Moving a project to a different root can invalidate the binding. Restoring a stale snapshot can restore forgotten data and old revisions. Automated migration and backup reconciliation are outside this command.
