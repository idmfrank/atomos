# Project memory and session handoff

Use `atomos-project` to keep a few selected facts across authorized sessions. The command runs once over an existing owner connection. It has no worker, listener, schedule, inference or transcript import. Use the [sample workspace](ssh-workspace.md#project-memory) for assessments tied to verified task receipts. Only the optional [criterion command](criterion-evidence.md) contacts the separately configured local worker for proof.

For one enrolled project the optional [instance adapter](instance-interaction.md) signs the open-work index. It cannot attest the handoff or item descriptions. Keep checking selected records and current external evidence separately.

The proposed [continuous conversation](../openspec/changes/design-project-conversation/specs/project-conversation/spec.md) has a separate history store. An entry there would not itself create a curated fact or approve a task. The current command continues to store only selected records and has no automatic import or Git binding.

## Project intent and specifications

A note can describe a goal. A decision can explain a choice. A work item can track a follow-up. None is an approved specification or a worker receipt. Do not encode an entire specification into a note, infer permission from its text or copy a private project into the public OpenSpec tree. The optional [private draft command](project-specifications.md) uses a dedicated graph subject and requires a stable selection. [Specification decisions](conversation-review.md) stay separate from the project decision list. The ordinary handoff and signed open-work index omit drafts.

When resuming, state whether the session opened the project or is relying on [saved context](instance-interaction.md). For selected requirements, use the separate [specification handoff](specification-handoff.md). Recheck disclosure each time. Neither selection replaces a fresh open list.

## Try a disposable project

After the [project build](../README.md#try-it-offline), run this from the checkout on Linux. Each call starts a separate process. The temporary root is deleted when the example ends. The example uses only synthetic text and never contacts the worker.

```bash
ATOMOS_PROJECT_BIN="${CARGO_TARGET_DIR:-target}/release/atomos-project" python3 -I - <<'PY'
import json
import os
from pathlib import Path
import subprocess
import tempfile

binary = Path(os.environ["ATOMOS_PROJECT_BIN"]).resolve(strict=True)

def request(op, **fields):
    data = json.dumps(dict(project="demo", op=op, **fields))
    result = subprocess.run([binary], cwd=root, input=data, text=True,
                            capture_output=True, check=True, timeout=8)
    return json.loads(result.stdout)

def record(op, **fields):
    return request("records", scope=scope, action=dict(op=op, **fields))

with tempfile.TemporaryDirectory() as root:
    scope = request("create")["scope"]
    decision = record("decide", key="rollout", generation=0,
                      decision="Stage the export first.",
                      reason="Check recovery before release.", source="Review")
    work = record("add_work", key="restore", generation=decision["revision"],
                  description="Verify the staging restore.", source="Review")
    record("save_handoff", generation=work["revision"],
           selection=dict(decisions=[decision["revision"]],
                          work=[work["revision"]], next=work["revision"]))

    # Resume by project name. A new session does not need the old record IDs.
    scope = request("open")["scope"]
    brief = record("handoff")
    print(brief["status"], brief["decisions"][0]["record"]["reason"])
    print("Open work:", sorted(record("list", view="open")["items"]))
PY
```

Expect `current Check recovery before release.` and `Open work: ['restore']`. The example relies on a new empty project with a single writer. In an existing project, read the current generation and revisions before changing anything.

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

Both responses contain the project name and scope. Select a trusted root and project name independently of the returned data. The scope binds the owner, root directory, project name and graph identity. The root binding uses the directory’s device and inode, so recreating the same path can still break the binding. It guards against accidental reuse across projects. The OS account controls access. A scope alone grants no authority.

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

Use [work links](specification-work-links.md) to associate an open work revision with a specific draft. Editing, closing or forgetting work invalidates existing pairs. Reopening it leaves those pairs stale. Review the separate private index before deciding whether to remove or replace a relationship.

[Draft interchange](draft-interchange.md) can create a new revision after owner review. Import, archive and reactivation leave existing handoffs and work relationships on their original revisions. Recheck stale entries explicitly.

## Session handoff

Save one short briefing for the next authorized session. Select only relevant decisions and open work. No transcript, note text or task output is imported. A later session needs the trusted command, project name and owner access. Opening a conversation alone does not retrieve project data.

### Resume

Open the project and substitute its returned scope. Always compare the briefing with the authorized open list before reporting what remains. This read-only request works without the previous conversation or any record IDs.

```json
{"op":"records","project":"demo","scope":"<scope>","action":{"op":"handoff"}}
```

| Status | How to use the response |
| --- | --- |
| `unset` | No selection exists. List decisions and open work as needed. |
| `current` | The selected revisions still match. Read the decision reasons and open items. Match `next` to an open item's revision. A decisions-only selection has no next action. |
| `stale` | At least one selected revision is unavailable. The reply omits those entries, reports their count in `omitted` and withholds `next`. Review the current lists and select again. |

Each included item retains its key, revision, recording time, local source ID and owner-supplied record. `sources_verified` is false. Current means the saved revisions still exist. It says nothing about the age or accuracy of a source. Check relevant evidence independently. A new work item can be absent from a current briefing.

### Select or change the briefing

Use the `decisions` and `open` lists to identify current revisions. Inspect the selected records and their sources first. Use numbers from this project only. For example, if decision 1 and open work 2 are current at generation 2, send this request.

```json
{"op":"records","project":"demo","scope":"<scope>","action":{"op":"save_handoff","generation":2,"selection":{"decisions":[1],"work":[2],"next":2}}}
```

- Select one to six distinct current revisions in the desired order. Supply both arrays. Name exactly one selected work revision as `next` when work is included. Otherwise omit `next` or use null.
- The save receipt gives the selection revision. Replacing a selection also requires `revision` on the action, using the current selection revision from `handoff`. Use the latest project generation from a list. A stale or oversized save leaves the previous selection intact.
- To remove the selection and its history, send an action such as `{"op":"clear_handoff","revision":3}` with the current selection revision. Source records survive. To forget the actual content use the relevant record's `forget` action.
- Editing, closing, reopening or forgetting a selected record invalidates that entry. Reusing its key cannot restore it. New records never enter the briefing automatically. After a lost response, read the handoff before making another change.

The briefing is private owner data. A next action is a suggestion for discussion. It grants no authority to run a task, change status or share information.

For a [cross-session example](integrated-qualification.md), compare the selected briefing with a separately authorized open list. If an item appears only in the index, request its current details before describing it. An evidence link alone supplies no verified outcome.

## Limits and recovery

- A project has room for 32 current notes, 32 decisions and 32 work items. Open and closed items share the same limit. Decision text and work descriptions allow 160 UTF-8 bytes, reasons 96 and source references 80. Each field must be nonblank and free of control characters.
- Project names and keys start with a lowercase ASCII letter and use only lowercase ASCII letters, digits, underscores or hyphens, up to 32 bytes. Text must be nonblank, free of control characters and at most 1024 UTF-8 bytes.
- Input and output are each bounded to 4096 bytes. Close input within five seconds. One command at a time holds a nonblocking lock on the root. See [storage limits](resource-budget.md).
- On a refusal, disconnect or missing response, reopen and inspect the index or the relevant record list before acting. Recall the selected key if needed. Never retry a write blindly or substitute another project. A changed revision requires a fresh decision.
- A missing, incomplete or mismatched project must be investigated privately. Preserve the directory and any journal. Do not reinitialize, rename, move or replace a live store. Moving a project to a different root can invalidate the binding. Restoring a stale snapshot can restore forgotten data and old revisions. For an owner-approved stopped recovery see [logical restore](project-specifications.md#stopped-recovery). Automated migration and backup reconciliation remain outside this command.
