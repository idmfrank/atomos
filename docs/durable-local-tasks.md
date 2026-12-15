# Durable local task execution

The worker connects [isolated tools](local-tools.md) to persistent tasks and an opt-in authenticated browser mode. It executes typed file operations. [State](../PROJECT_STATE.md) | [Task store](task-runtime.md) | [Web](lan-web.md).

## Authority and configuration

The operator registers one empty private workspace and a protected installed copy of the production tool ELF executable. Explicit byte/entry/free-space limits remain mandatory. The local task store, workspace and executable must use supported local filesystems. The workspace cannot be the owner home, its ancestor or the standard SSH tree. It must be disjoint from the coordinator store, live configuration, certificates/keys and tool/web executables; registration rejects overlap rather than allowing file tasks to alter control state. No owner-home grant, arbitrary command, network API, credential adapter, model or service administrator is added.

The durable worker binds requests to workspace path/device/inode, executable content digest, tool policy and limits. The browser uses an authenticated opaque scope identifier; it never supplies filesystem roots, executable paths or privilege grants. A stale form after a scope/policy/binary change is rejected. A submission key binds exact label, canonical typed request and scope in one FULL-synchronous transaction. Identical retries return the same task; conflicts do not dispatch.

Private web configuration optionally adds:

~~~json
{
  "tools": {
    "workspace": "/PRIVATE/WORKSPACE",
    "binary": "/PRIVATE/RELEASE/atomos-tools",
    "max_bytes": 1048576,
    "max_entries": 256,
    "reserve_bytes": 65536
  },
  "store_bytes": 4194304
}
~~~

These are generic fixture requirements/examples, not deployment inventory. Existing web fields still apply. Omit tools to retain synthetic mode. Configuring tools requires a separately initialized local-worker-v1 task store; never reset or silently convert the existing synthetic store. Preserve its history and owner memory/accounting.

Initialize the tool workspace explicitly through its existing protocol, then initialize the new task store explicitly:

~~~text
atomos-web --initialize-local-store --config /PRIVATE/CONFIG.json
atomos-web --config /PRIVATE/CONFIG.json
~~~

Initialization refuses existing nonempty stores. Starting/restarting the service never initializes, purges or repairs missing state. The executable must be regular, one-link, unprivileged ELF, owner/root-owned with no group/world write or set-ID bits. Install a protected copy; shared build artifacts are not release files. Deployment, service changes and actual resource calibration remain separately reviewed.

## Dispatch, verification and interruption

1. Atomically commit accepted task identity and immutable scoped request.
2. Start the task and perform bounded read-only preflight. Reject stale hashes/existing destinations before intent; no write is dispatched.
3. Durably prepare one action ID and increment dispatch count before process creation.
4. Pin the admitted executable inode, use pipe-only bounded transport and clear its environment. The fresh child drops capabilities, sets no-new-privileges, closes extra descriptors and sets parent-death SIGKILL before the mandatory Landlock/seccomp/openat2 boundary.
5. Require successful exit, complete bounded JSON, expected policy and a successful tool result; store the receipt durably before verification.
6. Independently inspect actual files/directories/recovery artifacts using descriptor-safe read-only SDK operations. Check requested contents/hash, backup originals, source/destination presence and exact list/search results. Inspection checks bounded aggregates; CPU counters are samples, not instantaneous utilization.
7. Commit verified action state before committing task completion. Exit status or a model claim alone cannot complete work.

Only one action runs per task in this slice. No implicit retry, multi-step planner or arbitrary callback is exposed. The fixed synthetic recipe cannot apply/verify local actions. Both modes share durable task identity, queue, cancellation, clock/budget and event/action interfaces.

Tool startup/receipt/ordinary verification must remain within five seconds of durable intent. Task active-time and dispatch caps remain enforced. The parent reads stdout/stderr nonblocking with a combined 64-KiB cap; the tool retains its own CPU/memory/filesize/alarm limits. Idle service waits are event-driven with bounded stop polling, not repeated database scans or inference. Uninterruptible kernel I/O is not a hard real-time guarantee; actual device-load cancellation remains a qualification gate.

Cancel commits stop intent before killing/reaping an in-flight child and acknowledging quiescence. No new dispatch follows acknowledgement. Successful effects and recovery artifacts remain; cancellation is not rollback. Actions expose outcome_uncertain until verified, including cancelled actions whose effects may be partial.

Crash/restart marks active work interrupted and never launches it automatically. Explicit Resume requires a durable successful receipt and fresh read-only state verification under the same scope. It can then finish a verified action without another dispatch. Missing receipts, mismatched state, changed scope, full/poisoned storage or exhausted budgets stay interrupted/refused. Even a matching file after a lost receipt is insufficient to invent a successful execution. Keep private artifacts for operator inspection; never blindly retry or delete them.

## Sample report command

For a disposable test, initialize an empty private workspace as described above. As its owner, copy [the bundled sample](../crates/atomos-tools/fixtures/sample-report.txt) byte for byte into a new regular file named `sample-report.txt` at the workspace root with mode `0600`. Do not overwrite existing data. The service never creates or repairs this file. The isolated API tests prepare their own fixtures.

Select **Sample report status** and submit one of these commands with **Check report**.

- Show the status in the sample report.
- What is the status of the sample report?
- Sample report status

The worker matches the whole command, ignoring ASCII case, repeated whitespace and one final period or question mark. The request is exactly `{"op":"sample_report"}` inside the usual key, scope and goal envelope. No path, text or destination is accepted. The key still binds the original goal verbatim.

| Case | Durable outcome |
| --- | --- |
| Matching command and sample | One dispatch. The coordinator independently rereads the sample before completion. The receipt shows **Failed** and **Expected 12 records, received 9.** The task itself succeeds. |
| Unsupported nonempty command within input bounds | Failed task with `fixture_mismatch`, zero dispatches and a clarification. Resubmit a corrected command with a new key. |
| Malformed request or extra fields | HTTP rejection before task creation. |
| Missing, linked or changed sample explicitly refused by the tool | Failed task, no report output. Ambiguous tool failures follow normal interruption rules. |
| Reload or restart after completion | **Inspect** returns the verified receipt without reopening the file. The action summary identifies the local route and zero model calls. |

The sample check rejects unfamiliar bytes, including embedded instructions. It does not interpret arbitrary documents. Separate typed workspace operations retain their existing authority.

## Report identity and policy

The worker owns a closed [Rust registry](../crates/atomos-tasks/src/local/registry.rs). Its only active entry, `report.sample.status@1`, selects the typed `SampleReport` request and holds the command vocabulary, policy, audit labels and limits. The worker evaluates the entire command before checking the scripted proposal. A substituted target cannot change the registered resource. The same evaluator runs when the worker reconstructs the expected binding. The executable and independent verifier still enforce the fixed sample contract.

The registry name is internal. The durable policy remains `sample-read-v1`. Request fields, receipt format, store schema and submission keys are unchanged. Explicit workspace operations keep their existing validation path. Callers cannot register tools, choose policy fields or request a model fallback.

The local worker opens a single-owner store. The web adapter refuses to start with a different configured owner. Only an authenticated session with the correct scope and CSRF token can submit a browser request. Identity and policy fields are server-owned. Malformed requests, forged fields and conflicting keys fail before a new proposal exists.

For each new report task the worker creates a private nonce and derives an opaque agent ID from the owner, task ID and nonce. The owner, input digest, workspace binding digest and audit fields occupy the existing bounded `local_plan.binding` slot. They commit with the task, canonical request and first event. A supported direct command receives an allow decision. In [mock mode](inference-architecture.md#scripted-report-proposals) the typed proposal must also match the registered read. Other well-formed report goals receive a durable denial with zero dispatches. An identical retry under the same policy returns the original decision and agent ID. A corrected command requires a new submission key.

| Check | Enforcement |
| --- | --- |
| Capability and arguments | `sample-read-v1` allows only a read of `sample_report`. The tool owns the filename and expected bytes. |
| Limits | One dispatch, five seconds from intent for ordinary execution and verification, zero model calls. The registered workspace, tool and resource limits remain bound. |
| Before execution | Recompute the decision from the task, store owner and current scope before intent, launch and resume. Reject an altered identity, request, policy, scope or limit. |
| Outcome | Inspect the task state, dispatch count, action verification and saved result separately from the permission decision. An allowed read may still fail or be interrupted. |

A queued report whose binding fails revalidation terminates without a new dispatch. Other work can proceed. Completed records remain inspectable after a scope change. Existing records without a report decision retain their history and receive no retroactive grant. Drain pending work before an upgrade. Never reset an existing store to enable this feature.

The optional `report_policy.mock` records the selected scenario and normalized proposal. The proposer is `scripted_provider` for simulations and `authenticated_owner` for direct commands. The worker includes the mock trace in the private input digest. Direct commands retain their original digest and response format. Reusing a submission key for a different route or scenario conflicts before dispatch.

## Offline shortfall candidate

The [count evaluator](../crates/atomos-tasks/src/local/registry/shortfall.rs) is available only with `local-tools-tests`. Run the fixed synthetic cases from the repository root.

```sh
cargo run --locked --offline -p atomos-tasks --features local-tools-tests --example shortfall_fixture
```

Policy `count-v1` accepts one object of at most 512 bytes. The fixture supplies the batch relationship separately. A caller cannot add a batch grant, a result or an action to the object.

```json
{"op":"count.shortfall@1","expected":320,"first":286,"additional_unique":17,"disjoint":true}
```

Counts are unsigned 32-bit integers. The expected count must be positive. The fixture assumes unique records within each set. Only confirmed, disjoint sets from the same batch support subtraction. Counts alone cannot prove uniqueness. Missing or uncertain overlap evidence requires clarification. Different batches or excess counts conflict. Duplicate keys, additional fields, compound actions and malformed inputs invalidate the whole request.

The evaluator subtracts each group with checked arithmetic. A separate check adds the groups and proposed answer using 64-bit integers and requires the original expected count. The example yields 17 missing. Recovering 34 instead yields zero. The evaluator withholds the result if one second has elapsed. There is no tool dispatch, retry, external request, model call or persistence. A fixture decision grants no authority to submit work.

## Shortfall observation

The [offline example](../crates/atomos-tasks/examples/observe_shortfall.rs) checks whether an interpreter can extract the three inputs or recognize when it must stop. Only `local-tools-tests` includes the example. No worker, browser, model server, credential store or external endpoint is needed for scoring.

The [synthetic cases](../crates/atomos-tasks/fixtures/shortfall/cases.jsonl) cover 20 supported requests and 20 boundaries. The evaluator verifies each supported answer key using the shortfall calculator with fixture-supplied batch evidence. A proposed count never reaches that calculator. The boundary set covers missing facts, contradictory counts, unrequested capabilities and requests for additional effects.

From the repository root, run the following commands with locked dependencies available locally.

```sh
cargo test --locked --offline -p atomos-tasks --features local-tools-tests --example observe_shortfall
cargo run --locked --offline -p atomos-tasks --features local-tools-tests --example observe_shortfall -- --prompts
cargo run --locked --offline -p atomos-tasks --features local-tools-tests --example observe_shortfall -- --score < replay.json
```

The export contains the scoring fingerprint, instructions, grammar and ordered ID/text pairs. Supply only the instructions, grammar and individual request text to a separately controlled, offline interpreter. Keep IDs for matching. Exclude the targets. Append `--named` to both export and scoring commands for the diagnostic format. Its instruction and grammar differ, so it has a separate fingerprint.

For `replay.json`, use a JSON object with `fixture` set to the exported fingerprint and `rows` containing one object per ID in order. Each row carries the integer `id`, integer `elapsed_ms`, string `finish` and the unmodified proposal as an escaped JSON string in `answer`. An example row follows.

```json
{"id":1,"elapsed_ms":100,"finish":"stop","answer":"{\"hold\":\"clarify\"}"}
```

Cap the replay at 64 KiB. A wrong fingerprint, missing row or misordered ID fails the whole comparison. An answer over 512 bytes or outside the typed shape scores invalid. A finish marker other than `stop` scores incomplete. The fingerprint binds the fixture, instructions and grammar. It cannot authenticate the origin of the replies.

- The primary proposal is `{"counts":[145,110,12]}`. The diagnostic uses `{"expected":145,"first":110,"additional_unique":12}`. All three unsigned fields must match in their original roles.
- Both formats can return `{"hold":"clarify"}`, `conflict`, `effect` or `unsupported` as the hold reason. Scoring distinguishes the wrong reason, an unnecessary hold and proposing counts when a hold was required. A missed additional effect has its own score.
- Output from `--score` is one record per case containing only ID, score and supplied elapsed time. Keep model observations private. Count exact triples out of 20, required holds out of 20, hold reasons and missed effects separately. Passing a replay never grants execution authority. Use fresh held-out cases after changing a prompt or format.

## Shortfall source review

Use `--verify` in place of `--score` to add a separate `source_check` to each row. The [checker](../crates/atomos-tasks/examples/observe_shortfall/review.rs) sees the complete synthetic wording and the typed suggestion. It has no access to the answer key through those inputs. Use the same profile flag for export and replay. The [second fixture](../crates/atomos-tasks/fixtures/shortfall/review.jsonl) uses `--fresh` with named fields and its own fingerprint.

```sh
cargo run --locked --offline -p atomos-tasks --features local-tools-tests --example observe_shortfall -- --prompts --fresh
cargo run --locked --offline -p atomos-tasks --features local-tools-tests --example observe_shortfall -- --verify --fresh < fresh-replay.json
cargo run --locked --offline -p atomos-tasks --features local-tools-tests --example observe_shortfall -- --review 35
```

The checker recognizes three narrow forms describing a first pass and recovery, distinct later arrivals, or two equal disjoint groups. It consumes the whole question and facts, ignoring ASCII case and repeated whitespace. It assumes one synthetic batch. It cannot verify actual record identity. Track valid cases withheld alongside incorrect suggestions that passed. The second fixture includes targeted wording and paraphrases, so it cannot establish general language coverage.

| Source check | Meaning |
| --- | --- |
| `outside_scope` | Wording falls outside the supported forms, including extra actions. |
| `need_evidence` | A count is explicitly unknown. |
| `inconsistent` | Complete source counts fail the calculator checks. |
| `no_proposal` | No complete typed count suggestion is available. |
| `mismatch` | At least one proposed field differs from the source, even if the final sum agrees. |
| `match` | All three roles agree with checked source counts. |

For original case 35, paste `{"expected":51,"first":32,"additional_unique":16}`. Compare the two columns. Each pass added 16 distinct entries. Enter `confirm <reference> 51 16 16 same-batch-distinct` with the displayed reference to preview 19 missing. Press Enter to cancel.

For `--review 21 --fresh`, paste `{"hold":"clarify"}`. The unknown first pass stays blank. Supply all three counts only with independent evidence. A known zero remains zero. The example rechecks known values, the complete request and the arithmetic. The reference covers the case ID, wording, operation, policy and proposed counts. A changed proposal needs a new review. Each invocation previews at most one correction. It saves nothing, grants no authority and dispatches no tasks.

## Browser and typed API

Alongside the report command, local mode offers resource inspection, file listing/reading, new files and new folders. For those actions, the goal is a label and the chosen action determines execution. Inputs/results render as text, and a pending submission retains its exact key/request/scope across reload or lost acknowledgement. Passwords never enter browser storage. Result presentation is plain language; raw task payloads are not logs.

The authenticated POST /api/tasks body is:

~~~json
{
  "key": "unique-owner-submission",
  "goal": "A private task label",
  "scope": "OPAQUE_VALUE_FROM_AUTHENTICATED_SESSION",
  "request": {"op": "create", "path": "notes.txt", "text": "example"}
}
~~~

The typed API supports sample_report, read, list, find, inspect, create, mkdir, replace, move, recoverable trash and restore. Initialize is maintenance-only and rejected as a task. Advanced mutations require explicit expected SHA-256/recovery tokens as defined by the tool contract; the simple browser form does not expose those controls yet. No natural-language parser guesses them.

GET /api/task/ID/result returns recorded output only for completed verified tasks, plus the stored operation/path/destination/search summary. It excludes request text and private root/executable/scope bindings from metadata; the owner can identify the saved effect after reconnect. The HTTP envelope adds bounded summary fields to the tool frame. Completed history remains owner-readable after a scope/release change; that read never rebinds or requeues old work. Existing status/actions/events/cancel/resume protections apply, including owner session, CSRF, Host/Origin and peer restrictions. Result reads/reconnect never submit work. Unverified/cancelled receipts remain private durable evidence rather than a success result; metadata flags the uncertainty.

## Storage, compatibility and limits

Fresh task stores add optional local_plan and local_receipt tables with existing task/action IDs and the same database cap/SQLite durability. Existing version-1 synthetic stores without these extensions still open and operate; they are refused by the local worker, not migrated implicitly. New local stores use a distinct runtime policy, preventing an older synthetic worker from opening them. Counter APIs cannot mutate/verify a local intent. No AMG, provider journal, vault or identity marker is changed.

Requests/receipts are private bounded application state required for exact retry/recovery, including file contents when applicable. They are not automatic learning or a transcript archive. No retention purge is added; the configured database cap fails closed rather than discarding accepted identities/ambiguous effects. The cap covers the main database, not all journals, filesystem blocks or task/workspace aggregate growth; reserve/control-plane limits require deployment calibration.

Direct SDK verification is read-only but not a sandbox. Trusted operator configuration, protected filesystem/process ownership and the existing same-UID/root trust assumptions remain. Expected hashes/advisory workspace leases do not provide atomic compare-and-swap against uncooperative external writers. The process boundary does not confine the whole host or authorize external disclosure.

## Tests and measurement

The local task suite includes a bounded decoder test, direct and mock retry conflicts, refusal without intent, unavailable evidence and recovery after restart. A queue fixture completes one direct read, submits five mock tasks to one worker and checks distinct agents, one dispatch per task, exact evidence, zero model calls and unchanged file bytes.

bash scripts/test-local-tasks.sh builds real tool/fault-fixture binaries and runs durable local-action tests, authenticated API tests and child supervision proofs. Cases include full file/recovery effects, exact duplicate/conflict binding, stale scopes/versions, storage failure, default-store compatibility, unsupported authority, forged/malformed/oversized replies, late results, cancellation/stop, parent death and five actual process-kill boundaries. Fault transport fixtures are not production executors or evidence of kernel isolation.

Retained tool tests prove kernel/path boundaries; hosted disposable-account fixtures prove inherited-capability dropping and real PAM/HTTPS file tasks. Hosted Chromium covers both synthetic and real-file journeys, reload/inspection, local-only assets, safe text, logout and mobile geometry. No owner passwords are used.

bash scripts/benchmark-local-tasks.sh measures 20 durable 8-KiB create tasks: acceptance and verified completion percentiles, exact independent file contents, one dispatch/identity per task and state after restart. It requires persistent TMPDIR. It is a complete task measurement, not equivalent work to a standalone read, a speedup, inference/token quality or whole-device power measurement. Public numerical evidence must come only from hosted CI. Full existing regressions and graph scale/recovery remain required.
