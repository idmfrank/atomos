# Sample workspace over SSH

Use a trusted Linux account and one private project directory. The [command](../crates/atomos-tasks/src/bin/atomos-workspace.rs) supports the [fixed sample report](durable-local-tasks.md#sample-report-command), one explicit project assessment and one reviewed summary improvement. It never accepts paths, goals, arbitrary commands, owner fields or tool selections. A private Unix socket connects short-lived clients to an independent worker. The command adds no network listener or model.

Use the separate [project command](project-memory.md) for general project notes, decisions and open work. A workspace assessment always refers to a verified sample report. Its scope and storage cannot substitute for a named project.

## Prepare an isolated trial

Run `bash scripts/test-local-tasks.sh` for disposable process checks. For a manual trial, use a reviewed checkout with locked dependencies. Build the two binaries on Linux.

```sh
cargo build --locked --offline -p atomos-tools --bin atomos-tools -p atomos-tasks --features local-tools --bin atomos-workspace
```

1. Copy both binaries side by side into a protected release directory outside the project. Preserve execute permission and use regular, single-link files. Cargo outputs may be hard-linked. Set private permissions and use the absolute path of the copied command.
2. As the intended non-root user, enter a new empty local directory with mode `0700`. Use that same working directory for every operation. Run `atomos-workspace --init-sample` once. It initializes only a new sample with a 4 MiB task database cap and a 1 MiB, 16-entry file workspace with a 1 MiB reserve. It also creates a separate private graph in `memory`. An existing workspace without a graph keeps task access. Memory operations fail closed there. Never reinitialize a populated workspace. Leave a failed initialization for inspection. Never point this command at an owner store.
3. Run `atomos-workspace --serve` under a separate supervisor with that working directory. Give it an independent lifetime, private umask and bounded restart policy. It holds the store lease and creates `worker.sock` with mode `0600`. A stale socket may remain after stop. A successful `--scope` query signals readiness. Use a bounded startup wait.
4. From an authorized SSH session, run `atomos-workspace --scope` in the project. Save the returned scope privately. Generate 16 random bytes as 32 lowercase hexadecimal characters for each new submission. Save the scope and key together **before** sending, outside the tool workspace. Reuse that private record across sessions. Treat a scope change as a reason to stop and review.

The supervisor owns the work. An interactive shell or a user manager that terminates on last logout cannot guarantee availability. Test last logout and reboot separately before claiming unattended operation. Do not change SSH policy or enable persistent services during a trial.

## Requests

Use a fixed trusted command and directory on the remote side. Pass one JSON object to `atomos-workspace --request` on stdin, then close stdin. Example with placeholders for the stored scope and key follows.

```json
{"op":"submit","scope":"<project scope>","key":"<32 lowercase hex digits>"}
```

| Operation | Behavior |
| --- | --- |
| `submit` | Submit the fixed read. An identical key retrieves the existing task. |
| `run` | Submit the [reviewed procedure](#reusable-procedure) with its required selector. |
| `status` | Retrieve the saved task summary. A missing key returns `{"state":"missing"}`. |
| `result` | Return status plus the two allowed report fields only after verified completion. |
| `report_proof` | Recheck a completed direct or procedure sample by original scope and key for [criterion evidence](criterion-evidence.md). Return private versioned proof metadata, counts and failure flag. No new dispatch or raw receipt. |
| `cancel` | Request cancellation by key. Already completed effects and uncertainty are preserved. |

After a disconnect, send only `op` (`status` or `result`), `scope` and `key`. No lookup creates a task. If the command exits unsuccessfully, check readiness and query the original key. Do not invent a replacement key or automatically replay a submission. An interrupted task needs separate reconciliation. This command has no resume operation.

A completed sample result can look like this.

```json
{"id":1,"state":"completed","dispatches":1,"model_calls":0,"route":"local","report":{"status":"Failed","evidence":"Expected 12 records, received 9."}}
```

The export failed. The task completed because it verified that finding. The result never exposes the key, goal, storage path, raw receipt or arbitrary text.

## Reusable procedure

Use a fresh key for each intentional check. The only reviewed selector takes the exact name and report strings below and integer version 1.

```json
{"op":"run","scope":"<project scope>","key":"<32 lowercase hex digits>","procedure":{"name":"check_sample_report","version":1,"report":"sample_report"}}
```

The worker checks the owner and bound project, the pinned tool and the current read policy. It allows one dispatch, a five-second tool deadline and zero model calls. The worker independently verifies the fixed report. A missing or invalid sample cannot produce a new verified finding.

A procedure task includes the same `procedure` object in each summary. Keep that object out of `status`, `result` and `cancel` requests. Repeating the identical `run` returns the original task across restart. The saved finding remains historical even if the source disappears. Switching between `submit` and `run` with the same key is a conflict.

No request can supply a new definition, command, path, policy or budget. An explicit `remember` can use a verified procedure result. Running the procedure never writes an assessment or reads one to decide what to do.

## Scheduled checks

Scheduling starts off. An authorized owner can set one finite series for the reviewed procedure in this project. Use `schedule_status` first. Choose generation 1 for a fresh project or the latest generation plus one after a series stops. Save the entire request privately before submitting it.

This example requests two daily checks. Replace the example `first_at` value with a future Unix timestamp in whole seconds no more than 30 days ahead. Choose an interval of 60–86,400 seconds and a total of 1–24 runs. Each occurrence keeps the same one-read, five-second and zero-model limits.

```json
{"op":"schedule","scope":"<scope>","schedule":{"generation":1,"procedure":{"name":"check_sample_report","version":1,"report":"sample_report"},"first_at":1800000000,"interval_seconds":86400,"runs":2}}
```

| Request | Effect |
| --- | --- |
| `{"op":"schedule_status","scope":"<scope>"}` | Return the latest series or `off`. Add `"generation":1` to inspect a specific saved series. |
| `{"op":"scheduled_result","scope":"<scope>","generation":1,"occurrence":1}` | Look up an accepted task and its verified result. Positions start at 1. A missing result never triggers work. |
| `{"op":"cancel_schedule","scope":"<scope>","generation":1}` | Stop future admissions for the latest series. Already accepted work has its own cancellation control. |
| `{"op":"cancel_occurrence","scope":"<scope>","generation":1,"occurrence":1}` | Request cancellation of that accepted task. Completed effects remain. Cancelling an unfinished task stops further occurrences for review. |

After a lost reply, inspect status. Repeating the identical latest schedule returns its saved state, even after cancellation or completion. Changed parameters, a stale generation or replacing an active series are refused. `accepted` counts admitted tasks. Check each result for completion. `next_at` is the next due time in Unix seconds, or null when no further admission is planned.

The worker anchors its clock to system time at startup and uses elapsed time between restarts. It admits at most one check in the first 30 seconds of its due window. A busy worker, missed window, insufficient storage headroom, changed authority, cancellation of an occurrence, interruption or failed verification stops the series with `needs_review` and a reason. No catch-up burst or automated retry follows. Inspect the affected occurrence before authorizing another generation. No chat or external service receives a notification.

Keep the supervisor available across logout. If it stops, the worker cannot run during downtime. On restart it reconciles the saved series against the same limits. See [recovery](task-runtime.md#scheduled-sample-recovery).

## Project memory

A new sample project starts empty. Use the same stdin command with exactly the fields shown below. Supply the private project scope from `--scope` and the existing submission key from the saved task record. The example numbers assume a new graph. Use the actual values returned for your project.

| Request | Effect |
| --- | --- |
| `{"op":"recall","scope":"<scope>"}` | Return one assessment and its source, or `{"state":"empty","generation":0}` on a fresh graph. No submission key is needed. |
| `{"op":"remember","scope":"<scope>","key":"<key>","generation":0}` | Save the verified failed export using the current empty generation. No second tool read. |
| `{"op":"correct","scope":"<scope>","revision":1,"assessment":"resolved"}` | Update the assessment using its current revision. Allowed values are `failed`, `under_review` and `resolved`. |
| `{"op":"forget","scope":"<scope>","revision":2}` | Delete the property history, its search entries and unshared sources. Return the new empty generation. |

Use `recall` after a lost reply. Reusing a stale generation or revision fails. No automatic restore follows deletion. Saving the same receipt again requires a deliberate request using the new generation.

A verified fact starts with `basis=verified_report`. A correction sets `basis=owner_correction` and keeps the original report status and task reference. The source includes the graph source ID for this revision, task ID, task completion time and the time the worker checked the saved evidence for memory. Both source timestamps use Unix milliseconds. The graph records each revision in Unix seconds. The times describe historical evidence. They do not establish current file contents.

Recall rechecks the saved binding, verified action and receipt without dispatching a task. Missing or changed evidence blocks recall and correction. Forgetting is still available with the current revision. It leaves task records and usage accounting untouched. Deletion is logical and does not erase unmanaged copies or backups.

## Learning from a verified outcome

One fixed improvement, `missing_records_v1`, can make a verified shortfall explicit in a local procedure summary. For the sample, the original status and evidence stay intact and the proposed summary adds `"missing_records":3`. This describes the numerical gap. It does not identify lost records or explain the cause.

Use the owner command with the same private scope. It accepts a closed set of actions. No action here runs a task, changes the procedure, sends a message or trains a model. Start with an existing verified, completed `check_sample_report` version 1 run. Direct submissions, mock proposals, owner assessments and project work items cannot qualify it.

```json
{"op":"learning","scope":"<scope>","action":{"op":"review"}}
```

Replace the `action` object for each subsequent request. The example generation and revisions illustrate an empty graph. Use the actual values from the replies.

| Action | Effect |
| --- | --- |
| `{"op":"propose","key":"<existing procedure key>","generation":0}` | Recheck the receipt and run the comparison. Save one pending proposal. Show the baseline and candidate. |
| `{"op":"review"}` | Return the empty generation or the saved state and revision. A valid proposal shows its rule, source task, times, example, comparison and effect. Only a pending proposal has a review digest. |
| `{"op":"approve","revision":1,"review_digest":"<review digest>"}` | Only on an explicit owner decision, activate the exact reviewed revision after rechecking proof and comparison. |
| `{"op":"reject","revision":1}` | Decline a pending proposal. The baseline remains in effect. |
| `{"op":"summary","key":"<existing procedure key>"}` | Show the verified procedure report. Only an active, revalidated improvement adds the count. Both the original and selected task must still qualify. |
| `{"op":"rollback","revision":2}` | Deactivate an active improvement. Subsequent summaries use the baseline. |
| `{"op":"forget","revision":3}` | Remove the proposal and its history, including search entries and unreferenced sources. The original receipt and any separate assessment survive. |

Read `review` after a lost reply. A blocked review returns only a revision and state. Check the underlying receipt and current installation privately. A changed rule, policy, scope or damaged proof cannot activate an improvement. Rollback of a readable active record and revision-checked forgetting remain possible without valid proof. Rejection and rollback are terminal for that proposal. Forget it and use the current empty generation for a deliberate new attempt. No automatic retry follows.

The review digest binds the specific proposal, review and revision. It cannot authenticate a person. The OS owner controls access. Never treat a digest, a passing score or a request to review as permission to approve. The ordinary `result`, disclosure previews, owner corrections and all execution paths remain unchanged.

### Comparison

The [implementation and fixtures](../crates/atomos-tasks/src/bin/atomos-workspace/learning.rs) compare exact output on twelve fixed synthetic cases separate from the motivating receipt. Four require a new field for a positive shortfall. Eight require unchanged output, including malformed numbers, an out-of-range count, a different status and counts without a shortfall. All original fields must be preserved. The proposed rule must match every expected report and improve on the baseline. This checks a new output requirement. It does not measure classification accuracy, general reasoning or the quality of the original verification.

A single saved proposal shares the sample graph generation with the assessment. The worker stores the task reference and proof binding, verification times, scope, implementation digest and review state. It reconstructs the example on review. No report body, key, free-form instruction or executable code is saved in the proposal. Logical deletion does not erase independent backups.

## Review before sharing

Use your own authorized terminal to select one item. Pass one JSON object to `atomos-workspace --request` as above. Keep the request private. The command returns a draft to its caller. If an assistant runs the command and reads the reply, that already shares the draft with the assistant.

| Request | Source |
| --- | --- |
| `{"op":"preview_result","scope":"<scope>","key":"<key>"}` | A verified direct or on-demand procedure report. |
| `{"op":"preview_occurrence","scope":"<scope>","generation":1,"occurrence":1}` | One verified scheduled report. Use the saved series number and position. |
| `{"op":"preview_exception","scope":"<scope>","generation":1}` | A recorded stop reason for a series in `needs_review`. |

A report preview looks like this.

```json
{
  "state": "review_required",
  "preview": {
    "finding": "The verified sample export failed. It contained 9 of 12 expected records.",
    "uncertainty": "The saved report does not establish the cause or the current state.",
    "question": "What evidence would help explain the three missing records?"
  },
  "sent": false,
  "model_calls": 0
}
```

Read the draft first. Copy only the text you choose into chat or discard it. No send or approval command exists. A preview does not run a task, change a schedule, save a draft or ask a model anything.

Only `preview_result` accepts `"include_assessment":true`. This optional lookup adds `owner_assessment` only for a current correction tied to the same verified task. An unrelated or forgotten correction is omitted. A missing graph or invalid matching record blocks the optional lookup. The default skips memory entirely.

A schedule exception describes why the series stopped. It cannot establish whether the export succeeded. Missing proof, a stale project or changed authorization can block a preview. Inspect the original record privately. Never resubmit work to obtain a draft.

## Trust and limits

The directory must belong to the non-root OS user with matching real and effective IDs. Store identity includes that user and the project directory device and inode. Both ends check the kernel peer UID. Scope covers that identity and the worker binding, including the tool digest, limits and file workspace. Moving or restoring a directory can invalidate identity. Preserve the original until recovery is reviewed. Same-user processes and root remain trusted. A key alone cannot grant access.

Requests and replies are limited to 1 KiB each. The client waits up to five seconds for stdin and twelve seconds for the socket reply. The supervisor accepts one connection at a time with a one-second input deadline. The [worker](durable-local-tasks.md) independently enforces bounded admission, intent, task timing, verification and cancellation. Treat transport failure as an uncertain outcome.

## Acceptance scenarios

[Process tests](../scripts/test-workspace.py) exercise the following cases on disposable data.

| When | Expected evidence |
| --- | --- |
| The sender closes before reading the acknowledgement | A fresh client retrieves one completed task with exactly one dispatch. |
| The source disappears after verification and the supervisor restarts | The same key returns the saved evidence without a new source read. |
| A caller supplies another scope, forged fields, invalid framing or an extra action | No new task is created. The original result stays private. |
| A scheduled check comes due with no connected client | The worker admits one task. A restart and duplicate schedule preserve its verified result. |
| A series is cancelled before its first run | Restart and a delayed duplicate leave the series cancelled. A stale cancellation cannot stop a newer generation. |
| The owner reviews a proposed count after restart | Only explicit approval can activate it. A changed receipt blocks use. Rollback or forgetting restores the baseline. |
| A procedure is requested twice across restart | The same task and verified result return with one total dispatch and zero model calls. |
| A version, report, authority field or submission route changes | Reject without a new dispatch. |
| A new procedure run follows an owner correction | The result reflects the sample. The assessment stays unchanged. |
| Another session recalls a saved assessment | The source task and verification time survive restart. A correction leaves the receipt intact. |
| A caller presents a stale edit, foreign project, invalid source or stored instruction | Reject the request without executing any new work. |
| The owner forgets the current revision | Search, source and revision rows disappear. The original task remains retrievable and an old save cannot restore the fact. |
| An owner previews a saved report after restart | Only the fixed finding, uncertainty and question appear by default. No new dispatch occurs. |
| The owner requests a matching correction | The separate assessment preserves the original finding. Forgetting removes it from future previews. |
| A schedule stops without a verified result | The exception can describe the stop. A result preview is refused. |
| A caller supplies a stale scope, invalid proof, arbitrary text or a send instruction | Refuse without forwarding anything. |
| A worker is killed during execution | Recovery shows interruption. An identical submission cannot restart it. Cancellation returns no success evidence. |

Identity comparison also has a synthetic UID test. Deployment qualification still needs independent checks of account isolation, service lifetime and recovery. Keep the project directory, submitted identifiers and measurements private.
