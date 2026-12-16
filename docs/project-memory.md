# Project notes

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

## Limits and recovery

- Project names and keys start with a lowercase ASCII letter and use only lowercase ASCII letters, digits, underscores or hyphens, up to 32 bytes. Text must be nonblank, free of control characters and at most 1024 UTF-8 bytes.
- Input and output are each bounded to 4096 bytes. Close input within five seconds. One command at a time holds a nonblocking lock on the root. See [storage limits](resource-budget.md).
- On a refusal, disconnect or missing response, reopen and inspect the index before acting. Recall the selected key if needed. Never retry a write blindly or substitute another project. A changed revision requires a fresh decision.
- A missing, incomplete or mismatched project must be investigated privately. Preserve the directory and any journal. Do not reinitialize, rename, move or replace a live store. Moving a project to a different root can invalidate the binding. Restoring a stale snapshot can restore forgotten data and old revisions. Automated migration and backup reconciliation are outside this command.
