# Resource requirements and validation

The [intake exercise](project-intake.md) uses the same test environment as renewable discovery. The writer accepts one 16 KiB frame, one operation and a receipt up to 1 KiB per connection. Keep at most two concurrent writers. Admission shares the catalog lock, history capacity and bounded queue.

[Progress reads](renewable-discovery.md#read-project-progress) use up to 16 existing queue pages of 16 rows and a 128 KiB local projection within the five-second probe deadline. The external response includes up to 16 titles of 240 bytes each plus counts. Oversized queues fail as a whole. The probe never caches a partial list.

The opt-in workspace reader examines at most 256 registered children plus the anchor and returns up to 33 projects in an 8 KiB reader frame. It fails instead of truncating. Fixed readers retain the eight-item and 4 KiB limits. No polling worker or membership cache is added.

[Renewal tests](renewable-discovery.md) use disposable OAuthLib state and the local proxy. No token cache or scheduler runs in the resource. The selected reader limits its policy to 2 KiB and eight entries. Test it with `python3 -I -B scripts/test-renewable-discovery.py` in the same isolated environment as the OAuth fixture.

The [OAuth discovery fixture](oauth-discovery.md#offline-acceptance) runs separately. The optional HTTP adapter limits headers and bodies to 16 KiB each and Authorization to 8 KiB. Allow four simultaneous private connections, one request each, a seven-second probe deadline and a twelve-second service limit. Use the existing private reader and a separate test policy.

The optional [discovery probe](private-execution.md) serializes calls, limits each input to 16 KiB and checks at most eight selections per call. Its local response cap is 4 KiB with a five-second socket read deadline. The existing catalog lock and validation limits still apply. Run the disposable protocol test separately and distinguish direct tests from an official local proxy run.

Continuity retains one Git reference per verified tip and bounded metadata per assignment. Merge envelopes are limited to 4 KiB of UTF-8 within a 28 KiB publication frame. The worker reuses local trees and blobs. No periodic fetch or model call is added.

Exercise [publisher scenarios](../scripts/executor/test_github_publish.py) and [maintenance scenarios](../scripts/executor/test_local_tasks.py) with real disposable Git remotes. The optional merge uses a separate publisher tick under the existing limits. The fresh verification store fetches only the selected default ref with depth three. Test drift, rejection, uncertain writes, exact prior merges, restart and inbox blocking. Confirm both catalog builds, workspace presentation and strict specifications.

The [delivery tests](../scripts/executor/test_local_tasks.py) exercise the two catalog builds, real disposable Git branches, expired permissions, branch drift, conflicting refs, interrupted readback and simulated inbox closure. Each delivery adds one root file of at most 12 KiB. Allow space for two short-lived shallow Git repositories during publication. No provider budget is needed.

## Local plan checks

Exercise both catalog builds with the worker and inbox tests. Reopen a disposable copy with an assigned result, compare its original evidence, verify the task counts and private output, then restart and check for duplicate activity. Confirm a required restart, a possible save path, changed files and a mixed request cannot be completed from an unsupported observation. Verify the inbox cutoff separately with simulated API responses.

Use the [workspace prerequisites](#workspace-work-checks) and run `python3 -I -B scripts/executor/test_local_tasks.py` plus `node scripts/test-workspace-ui.mjs` offline. Point `ATOMOS_PREVIOUS_PROJECTS` at the reviewed catalog binary that predates local maintenance tasks to test a waiting design on a disposable copy. Verify the original message, plan, bindings, task history and delivery state independently.

One run covers up to twelve steps. The source inventory permits 1,024 entries within 128 KiB, one 64 KiB browser entry point, up to eight 8 KiB specification files and an existing 8 KiB guide. Each guide result is bounded to 12 KiB and fetched separately from the conversation. Git may retain unreferenced objects. The durable result is the catalog copy. Reserve space for both.

## Offline collections

With the workspace test binaries configured, run `python3 -I -B scripts/executor/test_collection.py`, `node scripts/test-collection-ui.mjs`, `node scripts/test-collection-files.mjs` and `node scripts/test-workspace-ui.mjs`. The worker uses the installed Node runtime for one fixed suite per initial assignment and two sequential suites per revision (original failure simulation and replacement checks) with a three-second timeout, one second to terminate and a 24 MiB old-space setting. The service memory and task limits still apply. Confirm the worker can start Node inside those limits. The page keeps at most 500 cards with two to six fields. The standalone app bounds each file at 20,000,000 bytes before decoding. During saves it may hold several copies. The file test uses temporary disk storage, a simulated picker and a fresh Node process. Repeat with the real browser before accepting. Workspace reads use at most 24,000 bytes per chunk and 65,536 bytes per text file. Collection verification reads eight fixed files per version for up to three versions. No background preview process or additional model call is required.

## Optional issue intake

Automatic closing uses one additional journal row per eligible issue, capped at 4,096. Each idle poll checks one candidate, at most two local evidence reads, a refreshed installation, up to 30 comments and one issue. Permit one state update followed by readback. Keep the existing timeout, backoff and response size limits. Run `python3 -I -B scripts/executor/test_issue_completion.py` with simulated GitHub and the catalog checks below.

A scheduled invocation reads one page of up to five issues and one page of up to five comments, rotates full pages and attempts at most one reply. An opted-in discovery can use that slot for one bounded comment after refreshing scope. The adapter journals up to 2,048 discovery receipts and sends a maximum of four pages together. Run `python3 -I -B scripts/executor/test_issue_discovery.py` and `python3 -I -B scripts/executor/test_inbox_discovery.py` with the same disposable environment. Individual API responses are capped at 512 KiB. The example timer waits at least three minutes between completions. The catalog stops at 2,048 draft revisions. Check disk usage and receipts before reaching this limit. Run `python3 -I -B scripts/executor/test_issue_adapter.py` and `python3 -I -B scripts/executor/test_issue_intake.py` offline. With the workspace test environment, also run `python3 -I -B scripts/executor/test_inbox_catalog.py` and `node scripts/test-workspace-ui.mjs`.

## Conversation builds

The optional [workspace route](offline-program.md#workspace-builds) retains the one-turn disclosure limits. A repeatable mismatch permits one additional four-second local diagnosis window covering at most four comparison edits and verification. Only a separately reviewed correction can add another provider call and up to eight more examples under a fresh four-second test deadline. No recursive repair. Add at most eight saved input/output checks to the three to eight proposed examples under the same shared four-second guest deadline. Test the workspace UI, browser session, project worker, program fixtures and private bridge with provider egress denied. Recheck the actual worker limits and compare latency before enabling service access.

The opt-in [utility trial](offline-program.md#one-request-to-one-utility) permits at most one reviewed provider turn per selected message and none for a local match. The prompt is limited to 2,048 bytes and the answer envelope to 4,096 bytes. Each of 3 to 8 JSON cases starts a fresh guest within a shared four-second suite deadline. Isolate the host checker from the provider services and bound the entire job. A local frame limit does not cap provider generation.

## Offline program and intake checks

A [revision](offline-program.md#workspace-revisions) rechecks a single parent package, retains up to 32 examples and uses the existing four-second suite deadlines. Keep the program request within 2,048 bytes including instructions and source. The worker refuses oversized reviews and stops after one settled candidate. Run the revision suite under the same limits as the initial program tests.

Use the [program test procedure](offline-program.md#disposable-check) for the development-only feature. Bound inputs, child output, execution time, attempts and files. Recheck ordinary workspace tests with the feature disabled before deployment. Run `python3 -I -B scripts/executor/test_issue_intake.py` with networking denied. It needs no account, project store or GitHub installation.

Use the target Linux environment. Determine filesystem, usable/free space and operational headroom privately before quotas/model selection; public docs must not identify deployment hardware or capacity. [State](../PROJECT_STATE.md) | [Roadmap](agent-roadmap.md).

## Offline execution check

Run the [local Codex check](offline-executor.md#run-locally) for broker or execution-boundary changes. Keep a private connection trace and check failure paths as well as success. Also run the disposable [account history test and system-service rehearsal](offline-executor.md#isolated-services-and-account-preview) for service changes. Separate process tests, service validation and owner verification in the evidence. This check has no hosted workflow, live request or persistent service.

For the [one-turn qualification](offline-executor.md#one-turn-qualification), run the pinned SDK, verifier and disposable history together. Test one client turn, changed prompts, denied approvals, usage limits, replay protection and a subsequent simulated browser message. Use the focused account and session regressions. Do not make a provider call for validation. The [owner rehearsal](offline-executor.md#owner-supervisor) adds a private pipe test, an explicit decline and a loopback network denial check. The owner and single-turn units each have a 768 MiB ceiling and a 330-second lifetime. The supervisor allows 310 seconds for the service flow, including a 120-second send decision. A time limit never restarts an attempt.

## MVP defaults and gates

[The MVP contract](mvp-contract.md#initial-bounds-and-service-behavior) defines initial task/action/input/output/queue bounds, mandatory storage caps and resource calibration before activation. These are proposed defaults, not measurements or deployed limits. Test task quality with 20 frozen assisted trials (at least 18 correct, zero unsafe/false completion), cancellation over 30 load trials, and a 24-hour device soak. Existing fixtures cover only subsets of A01–A13.

## Workspace admission

Use the [existing task bounds](mvp-contract.md#initial-bounds-and-service-behavior) as initial proposed ceilings across foreground and scheduled work combined. These are engineering targets to validate on disposable data. They are neither measurements nor limits on the lifetime of a project.

| Resource | Initial rule | Boundary check |
| --- | --- | --- |
| Work | One active execution slot and at most 16 pending tasks, including approval, usage and pressure waits. A wait releases the slot. | Fill the queue, refuse the next submission visibly and preserve inspection and cancellation. Reserve return-to-wait capacity before dispatch. |
| Scheduling | One admission per occurrence key. Retain the existing sample limits for sample jobs. Coalesce duplicate triggers and record missed windows. | Disconnect, roll the clock back and restart with duplicate deliveries. Check no backlog burst. |
| Conversation | At most 8 KiB UTF-8 per owner submission. Read at most 50 events or 64 KiB of encoded payload per page, whichever comes first. Use bounded references for larger detail. | A single large result must still advance the cursor. Test exact boundaries, multibyte input, reconnection and history larger than one model window. |
| Storage | Require explicit positive caps for history, graph and indexes, queue and audit, retained evidence, backups and temporary staging. Include database journals in headroom. | Reserve space for completion, cancellation, recovery and SSH before admission. Refuse new work before exhausting that reserve. Never silently evict acknowledged events or unresolved accounting. |
| Provider | One outstanding attempt per shared allowance in the initial design. Apply the stricter relevant account, application and owner limits. No automatic paid fallback. | Block new calls on unknown bounds or unreconciled sends. Keep approved local work available. A reset hint cannot unblock inference. |
| Service | Set CPU, memory and filesystem reserves from measured idle, loaded and recovery runs. Keep the worker and browser processes separately supervised. | Verify control access under pressure and with the browser stopped. During a 24-hour soak record queue peaks, drops, waits, restarts, storage growth, idle model calls and errors. |

Pause active-time accounting during durable waits. Preserve elapsed execution, dispatch counts and usage across a restart. Check grant expiry against trusted time even while waiting. Revalidate before dispatch. Reject input without a bounded recovery path. Resource pressure and unavailable capacity are operational states, never reasons to prompt for broader permissions.

## Measure

Idle/active service RSS, startup, CPU/wakeups, workspace query, reconnect and cancel latency, executor/isolation overhead, durable tasks and recovery. Report model task success/errors, first/completion latency, peak RAM and assets separately from commands/retrieval. Reserve SSH/recovery resources.

Learning: throughput/drop counts, queue bounds, consolidation CPU/I/O, evidence rotation, graph/index growth and derived deletion under disk pressure. Set retention from actual growth and reserve; no indefinite transcript archive.

Compare equivalent inputs/state/policy/durability with independent expected facts, revisions, ranking/context bytes, output and charge totals. Record commit, host/compiler/filesystem, counts/errors and p50/p95/p99. Tmpfs is not device durability; preserve fsync and report incomplete samples. Bytes are not tokens, retrieval is not general intelligence, RSS is not whole-device memory/power.

## Offline chat checks

Use the [entry](#https-entry-checks), [Git](#git-project-checks) and [replay](#project-provider-checks) prerequisites plus Node.js for the UI test. Run in a private development checkout with a private, executable temporary directory. Allow only loopback for the HTTPS fixture. Use the locked dependencies already available locally.

```sh
cargo build --locked --offline -p atomos-tasks --features offline-chat --bin atomos-projects
cargo build --locked --offline -p atomos-entry --features offline-chat
export ATOMOS_PROJECTS_BIN="$(realpath "${CARGO_TARGET_DIR:-target}/debug/atomos-projects")"
ATOMOS_ENTRY_TEST=$(cargo test --locked --offline -p atomos-entry --lib --features offline-chat --no-run --message-format=json |
  python3 -I -c 'import json,sys; exe,=[r["executable"] for r in map(json.loads,sys.stdin) if r.get("executable")]; print(exe)')
export ATOMOS_ENTRY_TEST
python3 -I scripts/test-offline-chat.py
node scripts/test-chat-ui.mjs
```

The [TLS fixture](../scripts/test-offline-chat.py) starts the ignored test peer explicitly. Compare the same local history, attribution, reply and fixture usage after reconnect and restart. Break the binding and interrupt the reply transaction. Check duplicate refusal and the retained hold. The [script check](../scripts/test-chat-ui.mjs) uses a minimal DOM and mocked requests. Real browser rendering, installed PAM and live SDK dispatch need separate evidence.

The [chat evaluation](offline-chat.md) accepts at most 4 KiB of JSON, 2 KiB of message text, a single sibling command per request and 64 KiB of reply data. Page limits, replay admission and the five-second entry deadline still apply. There is no automatic retry. Test owner-only mode separately.

## SDK chat checks

Use the [offline chat prerequisites](#offline-chat-checks), the pinned SDK from the offline provider checks and a private temporary directory with a short path for Unix sockets. Keep external networking blocked. After setting the two test executable paths above, build the SDK-enabled catalog in the same target directory and run the [integration suite](../scripts/test-sdk-chat.py).

```sh
cargo build --locked --offline -p atomos-tasks --features sdk-chat --bin atomos-projects
python3 -I scripts/test-sdk-chat.py -v
node scripts/test-chat-ui.mjs
```

Verify both existing routes, exact message selection, reuse across turns, the simulated hold, malformed usage, loss of the SDK and interrupted catalog writes. Check atomic admission, single-worker exclusion, catalog reads during socket I/O, disconnect and recovery after a claim. Measure the idle Rust worker separately from the on-demand SDK. One unsent position shares the replay catalog limit. The worker sleeps between database notifications and the browser allows five follow-up reads per refresh. Separately exercise [socket activation](offline-chat.md#sdk-worker) with an isolated supervisor. Check that page reads do not start the runtime, the idle process exits and the next eligible turn starts a fresh instance. Measure startup and warm response times separately. Record process RSS and whole-service peak memory separately and keep deployment results private.

## HTTPS entry checks

Run on Linux with the locked dependencies, Rust 1.95, OpenSSL CLI and both loopback families available. The [fixture](../crates/atomos-entry/src/tests.rs) creates disposable certificates in memory. It substitutes an ephemeral loopback socket only in tests. It exercises a verified TLS exchange, an occupied socket, mismatched names and keys, invalid trust and validity times, IPv4 and IPv6 denial, plaintext, excess input and idle timeout. A test injects address unavailability at the bind boundary. Port 443 is enforced in policy and never claimed by tests. These checks provide no evidence about a deployment's DNS, firewall, operating system login, privileged binding or reboot behavior.

```sh
cargo fmt -p atomos-entry -- --check
cargo test --locked --offline -p atomos-entry --all-features
cargo clippy --locked --offline -p atomos-entry --all-features --all-targets -- -D warnings
node --check crates/atomos-entry/src/owner.js
```

One listener requests a backlog of eight. One accepted connection has five seconds total for TLS, request and response. Headers use a 4 KiB buffer with at most 32 fields. Login accepts up to 512 bytes. The separate offline chat mode also accepts a bounded JSON body. At most one helper runs per entry. A four-second helper alarm supplements the overall connection deadline. The entry admits five login attempts per rolling minute for its configured scope. One in-memory session expires after 30 minutes idle or eight hours total. Readiness still returns six bytes. The [owner page](linux-cli-deployment.md#owner-page-trial) serves only four compiled assets, one per connection. No directory or file name comes from a client. No persistent connection, application queue or automatic retry is supported. TLS and kernel buffers are additional. Recheck the workspace commands below when changing shared dependencies.

The Rust tests use a synthetic password verifier. They cover fresh TLS connections, rotation, logout, expiry, throttling, malformed and foreign requests, project isolation and loss of session state. Separately run `python3 -I crates/atomos-entry/pam/test.py` as an unprivileged user with a C compiler, Linux-PAM development headers and library supporting `pam_start_confdir`, and a private executable temporary directory. It builds the helper and exercises the shared verification code with a test driver, temporary policy and synthetic module. It makes no system policy changes and never runs the production helper. These checks do not establish real login or worker recovery.

## Service isolation checks

Run `python3 -I scripts/test-entry-isolation.py` from the reviewed checkout as a non-root user with a running systemd user manager, Python 3, OpenSSL, loopback access and the offline build prerequisites below. Use a trusted private local `TMPDIR` short enough for the sample Unix socket. The script builds the locked workspace command and tool plus the entry test binary. The ignored Rust peer is started explicitly by this script. It has no production launcher.

The [rehearsal](linux-cli-deployment.md#disposable-service-rehearsal) limits each trial unit to two starts in 120 seconds, 45 seconds per start and a three-second stop timeout. The peer serves at most 48 connections for up to 40 seconds. Units use random names, a private working directory per role, a clean command environment and no elevated privileges. The worker can create Unix sockets only. The test entry permits Unix and IPv4 sockets and listens only on loopback. The script waits for unit collection before removing its temporary tree. Inspect incomplete runs privately before retiring leftovers.

The optional `--observe-logout` mode needs a separately supervised controller, a logind session list with JSON output and a dedicated test login. Capture output privately. On the disconnect signal, end only that test login before the scheduled time. A login present at completion, missing success records or a stopped controller are insufficient evidence. Check the controller exit, cleanup and original worker identity separately after reconnect. The ordinary run never ends an OS session.

This check covers independent lifetimes and recovery of completed effects. It does not establish filesystem isolation between same-user processes, recovery from an in-flight side effect, cross-version data rollback or availability across reboot.

## Git project checks

Use an unprivileged Linux account, locked dependencies and `/usr/bin/git`. Use a private local temporary directory outside repositories with a simple ASCII path and filesystem support for creation timestamps. The [fixture](../scripts/test-git-projects.py) exercises real local repositories and interrupts SQLite writes with disposable triggers. It tests incomplete publication and loss of an origin checkpoint. It does not simulate power loss or authenticate a hosted repository.

```sh
cargo build --locked --offline -p atomos-tasks --features git-projects --bin atomos-projects
ATOMOS_PROJECTS_BIN="${CARGO_TARGET_DIR:-target}/debug/atomos-projects" python3 -I scripts/test-git-projects.py
```

The [catalog](git-projects.md) limits ordinary Git requests to 4 KiB and replies to 8 KiB. Conversation, change, assignment and replay bounds are specified below. All requests have a five-second stdin deadline. Labels use 1–64 UTF-8 bytes. Each Git child has a two-second wait budget. The catalog has 32 slots including pending intents and a 4 MiB SQLite page limit. Require at least 16 MiB free before initialization and admission of new writes. Allow additional space for journals, repositories and backups. Enforce independent quotas and verify stopped recovery before storing real work. Run existing project tests separately to protect the unbound path.

## Conversation checks

Build the same binary with the [Git test prerequisites](#git-project-checks). Run the [history fixture](../scripts/test-project-history.py) with disposable projects.

```sh
ATOMOS_PROJECTS_BIN="${CARGO_TARGET_DIR:-target}/debug/atomos-projects" python3 -I scripts/test-project-history.py
```

- Conversation input and output each have a 64 KiB limit. A page holds up to 50 events, with 1 KiB reserved for framing. Text is limited to 8 KiB of UTF-8 and a query to 256 bytes. The command waits up to three seconds for the catalog lock. Eight reader positions can be saved per project.
- The catalog shares 2 MiB of active message bodies and a 2,048-event intake threshold across projects. Edits and forget markers count. New messages and corrections stop at the threshold. Forgetting remains possible subject to physical limits. The separate guard uses at most 64 KiB. Low disk space or a failed transaction requires investigation and receipt lookup. See [recovery](project-history.md#recovery).
- Compare 1, 64 and 256 fixed 8 KiB messages. Keep the emitted full text size, encoded page size, stopped database bytes and elapsed page time private. Each timing is a single observation including process startup and binding verification. The test retrieves a message beyond the latest page, forces storage failure and checks refusal at the body limit. Provider token counts, usable context window and inference latency remain unknown.

## Offline checks

Work directly in a separate checkout on the approved Linux development host. Use reviewed code, temporary synthetic stores, no owner credentials and no live inference. Do not register the host as a GitHub runner. Select the commands relevant to the change. Provision locked dependencies before testing.

Use Rust 1.95 for the whole workspace. Run commands from the repository root. If setting `CARGO_TARGET_DIR`, use one private absolute directory for the build and all checks that consume it. The scripts use `target` by default. Use Python 3, a C compiler, pkg-config and SQLite with FTS5. Additional fixtures need Node.js, OpenSSL, GNU time or strace as indicated below.

Some offline comparisons read Git history. In a shallow checkout, provision the relevant objects before disconnecting. Verify each required object with `git cat-file -e`. Never substitute the current implementation for a missing reference.

| Check | Required Git object |
| --- | --- |
| `scripts/test-local-tasks.sh` | `36a863a2e3dbd621ee0d6791fd6b230c1934f37f:crates/atomos-tasks/src/schema.sql` |
| `scripts/test-session.sh` | `1b07356a6ceaaaa724e3ce3329500d206cb88cf9^{commit}` |
| `scripts/benchmark-outcomes.sh` | `c563599f2e2c8b5abb7e03c75bb85e67e831e75d^{commit}` |

The admission, outcome and session comparisons accept 1 to 1000 samples via `ADMISSION_SAMPLES`, `OUTCOME_SAMPLES` and `SESSION_SAMPLES` respectively. A small run checks the harness. Use the documented full workloads for performance or release claims.

Before publishing, run `python3 scripts/check-publication.py`. To include proposed metadata, set `GITHUB_EVENT_PATH` for that command to a private JSON file outside the repository with `pull_request.title`, `pull_request.body` and `head_commit.message` nested as in a GitHub event. Review the diff, commit and PR text manually as well. There is no automatic publication scan on GitHub.

```bash
cargo check --locked --offline --workspace --all-features --all-targets
cargo test --locked --offline --workspace --features atomos-core/atomic-admission
cargo test --locked --offline -p atomos-tasks --all-targets
bash scripts/test-task-service.sh
bash scripts/test-tools.sh
bash scripts/test-local-tasks.sh
cargo build --locked --offline --release -p atomos-tasks --features local-tools --bin atomos-project
ATOMOS_PROJECT_BIN="${CARGO_TARGET_DIR:-target}/release/atomos-project" python3 -I scripts/test-project.py
cargo test --locked --offline -p atomos-tasks --features local-tools-tests --example observe_shortfall
bash scripts/benchmark-local-tasks.sh
bash scripts/benchmark-tools.sh
bash scripts/benchmark-tasks.sh
bash scripts/test.sh
bash scripts/test-responses.sh
cargo test --locked --offline -p atomos-provider
bash scripts/test-auth.sh
bash scripts/test-atomic-admission.sh
bash scripts/benchmark-outcomes.sh
bash scripts/test-session.sh
bash scripts/benchmark-session.sh
bash scripts/benchmark.sh
cargo +1.75.0 check --locked --offline -p atomos-core --features atomic-admission
cargo +1.75.0 test --locked --offline -p atomos-core --features atomic-admission --all-targets
cargo +1.77.0 check --locked --offline -p atomos-tasks
cargo +1.77.0 test --locked --offline -p atomos-tasks --all-targets
AMG_SAMPLES=100 AMG_RECOVERY=1 bash scripts/benchmark-amg.sh 1000 10000 100000
```

The all-feature check compiles optional commands together. The local task suite also builds the synthetic supervisor with local tools enabled. Runtime authority stays separate.

The provider suite uses Rust 1.95 and the OpenSSL CLI for ephemeral TLS fixtures. The existing workspace checks include it. The focused suite requires no accounts, machine certificates or listening ports. Durability benchmarks need private TMPDIR on the intended persistent filesystem and strace for syscalls. Tests may obtain frozen reference source temporarily from Git history; it is not archived in the branch. Core Rust 1.75 checks do not establish whole-workspace compiler compatibility. The task library requires Rust 1.77 for existing rusqlite syntax. Run these compatibility checks locally with the specified toolchains. The authentication suite has a two-minute local timeout for its encrypted fixtures. Treat a timeout as incomplete evidence.

### Which checks run when

| Change or deployment | Where to check |
| --- | --- |
| Documentation or workflow edits | Review text, links, workflow syntax and trigger conditions locally. |
| Routine code change | Run affected suites locally. Run workspace tests for cross-crate changes. |
| Provider or account utility only | Test the affected paths locally with synthetic fixtures. |
| Release candidate | Verify applicable regression, compiler, recovery and benchmark results on the reviewed tree. Reuse matching results. Run additional deployment fixtures only as specified below. |
| Graph scale or recovery | Run the local AMG benchmark with the relevant sizes and recovery enabled. Keep device results private. |
| Tool deployment affecting isolation, mounts or privileges | Run the manual privileged fixtures on a disposable runner. |

No workflow runs on push, PR or merge. When isolation is required, select **Actions → Deployment checks → Run workflow** on the reviewed ref. Verify its resolved commit before promotion. The workflow never deploys software. Keep privileged fixtures off the development and deployment host. Never set `GITHUB_ACTIONS` locally to bypass those boundaries.

Record the source commit and tree, checks, results, pending work and applicable run links privately. Keep the installed service separate from the checkout. Verify startup, protection, recovery and rollback as applicable to the release.

Run the affected fixture during development. For offline accounting, `cargo test --locked --offline -p atomos-tasks --test attempts` covers limits, failed writes, cancellation and process death. The parent test runs the subprocess-only helper at each durable boundary. The suite already runs under workspace tests. Before release, require successful qualification on the reviewed revision and the applicable scale and recovery evidence. Verify the promoted source tree matches the tested tree. Requalify after relevant changes. Keep private measurements separate from hosted fixture results. [Task measurements](task-runtime.md#validation-and-measurement) cover synthetic persistence and library cancellation acknowledgement.

The [standalone project command](project-memory.md) limits a dedicated root to 32 entries and each project to 32 current notes, 32 decisions and 32 work items including closed items. Each assertion is bounded to 1024 bytes. [Record fields](project-memory.md#limits-and-recovery) have tighter limits. Listing checks at most 32 current records and returns only keys, revisions and generation. A [session handoff](project-memory.md#session-handoff) covers at most six records. Saving checks the encoded 4096-byte response limit, reserving space for the revision and newline. Reduce the selection if it does not fit. Revisions share the graph's 128 MiB main file limit per project. A 16 MiB free space check before creation and text writes is a minimum admission check. Reserve additional space for journals, backups and recovery. Use filesystem quotas where aggregate limits are required.

The [project graph](amg-architecture.md#project-assessment) uses the existing 128 MiB main database limit. Reserve separate journal and filesystem headroom. It holds one current assessment and one [summary proposal](ssh-workspace.md#learning-from-a-verified-outcome). The optional comparison uses twelve fixed in-process cases under the existing 1 KiB request and reply limits. It adds no background work, dispatch or provider request. Revisions consume space until the owner forgets the fact. The sample exposes no bulk export or background indexing job.

[Owner review](ssh-workspace.md#review-before-sharing) uses the existing request channel. The compact JSON reply is limited to 512 bytes. Only an explicit assessment request reads the graph. No draft store, extra task, provider request or background process is required.

The optional scheduler uses the existing worker loop and a bounded series. While idle it checks a clock deadline without scanning schedules on every wake. Before admitting a due run it requires an idle queue, at least 16 unused database pages and the workspace reserve plus 1 MiB free on both the task and file filesystems. These checks cannot guarantee future space. A full store can still require operator recovery. Retained generations and tasks share the database cap.

The [sample workspace](ssh-workspace.md) adds one local client per request, one bounded socket exchange and no new network listener. The local task suite checks separate clients and a restarted supervisor with disposable data. A procedure reuses the existing queue and verification path. An identical request after restart must add zero dispatches and zero model calls. Measure client and worker time separately before making latency claims.

The local task suite exercises one direct read followed by five mock submissions with one active worker. The test records acceptance and observed completion time, including queue and polling delay. Five observations are a functional check. For release measurements, use repeated trials. Record errors, p50/p95, CPU, peak RSS, persistence overhead, idle application memory and OS memory separately. Require zero idle provider traffic and attribution for every decision. Measure the share of routine commands served locally against a fixed corpus.

Run [scratch lifecycle checks](storage-lifecycle.md#working-development-helper) after changing development workspace management. A count of zero under one scratch root cannot certify all host storage.

## Draft and recovery checks

Freeze separate `atomos-project` executables built with `local-tools` and `project-specs` from the reviewed baseline before changing the checkout. Set `ATOMOS_DRAFT_REFERENCE` to a reviewed draft build that supports specification handoff. Set `ATOMOS_PROJECT_REFERENCE` to the ordinary build without the feature. Use verified absolute executable paths outside the active release output. Use an isolated private development root and the [pinned developer setup](specifications.md#development-setup).

```sh
cargo build --release --locked --offline -p atomos-tools --bin atomos-tools -p atomos-tasks --features project-specs,instance-read --bin atomos-project --bin atomos-workspace
export ATOMOS_WORKSPACE_BIN_DIR="${CARGO_TARGET_DIR:-target}/release"
export ATOMOS_PROJECT_BIN="${CARGO_TARGET_DIR:-target}/release/atomos-project"
export ATOMOS_PROJECT_REFERENCE ATOMOS_DRAFT_REFERENCE
python3 -I scripts/test-project-specs.py -v
python3 -I scripts/test-criterion-evidence.py -v
python3 -I scripts/test-interchange.py -v
python3 -I scripts/test-project-journey.py -v
python3 -I scripts/test-project.py
python3 -I scripts/test-instance.py
AMG_SAMPLES=100 AMG_RECOVERY=1 bash scripts/benchmark-amg.sh 1000 10000 100000
```

The [integrated trial](integrated-qualification.md#reproduce-the-controlled-trial) runs on Linux with the combined build. Keep its JSON private. Each read path gets one warm-up and 30 checked samples. Report median and nearest-rank p95 and p99 separately for direct and locally signed open reads, selected briefing and fresh full and restricted clients. Fresh timings include Python startup and local subprocesses. SSH latency, chat time and owner effort are separate. The response size is compact JSON bytes for the result alone. Measure actual tokens separately only with a matching tokenizer.

Record database file sizes, logical backup bytes and the single restore duration. File sizes exclude sidecars and filesystem overhead. The restarted worker's high-water RSS and largest waited-for child's peak RSS are process measurements. Do not add them or extrapolate a device budget. No long-running service is added by the test.

The selected command permits 32 current drafts per project, one 1024-byte assertion per revision and a 4096-byte frame. Lists validate all current values while returning keys and revisions only. [Conversation proposals](conversation-review.md) accept three supplied questions and can add seven prompts. Decisions allow a 160-byte reason and use one separate assertion per decision, at most one current decision per draft revision. Historical records share the graph quota. The [recovery path](project-specifications.md#stopped-recovery) uses the existing graph limits, including a 256 MiB logical export ceiling. Budget separately for the backup, staged database, journal and recovery reserve. Measure on the intended filesystem before adoption.

## Instance read checks

Use disposable projects and private test identities. No real account, listener or installed service is needed.

```sh
cargo build --release --locked --offline -p atomos-tasks --features instance-read --bin atomos-project
export ATOMOS_PROJECT_BIN="${CARGO_TARGET_DIR:-target}/release/atomos-project"
python3 -I scripts/test-instance.py -v
python3 -I scripts/test-project.py
bash -n scripts/read-instance.sh
```

The [fixture](../scripts/test-instance.py) uses a closed SSH proxy for connection loss and a local peer in a disposable adapter copy for exit handling. Separately check a fresh exchange over an authorized SSH channel with a temporary association before deployment. Require an independently provisioned end-to-end client check before promotion. A passing offline test does not qualify the installation.

One operation uses two short-lived Rust processes plus the SSH adapter. Frames are bounded to 4096 bytes, with a five-second verifier deadline, a five-second channel timeout and a one-second kill grace. Compare a release open index with the same project and revisions through a local signed exchange. Measure warm samples separately from transport and report errors, median, p95 and projection sizes privately. Do not infer network latency or model savings from a local fixture.

A [specification handoff](specification-handoff.md) saves up to four draft and four open work revisions, six total. It checks the full summary against the frame before writing. Disclosure admits at most 64 distinct revision numbers per read. Keep the trusted client's private indexes out of the conversation. To measure a new session, time complete command invocations after warm-up against an unchanged disposable project. Include pending and reviewed drafts and open work. Check expected output, database bytes, error count, response size and median and tail latency. Report token counts only with a named tokenizer.

[Work links](specification-work-links.md) use one graph assertion per pair, bounded to 32 current and stale relationships combined. The private index fits one 4096-byte reply. Check exact output and unchanged database bytes for both one pair and a full index. Use the same warm-up and timing procedure as for the handoff.

[Evidence](criterion-evidence.md) uses at most 32 links per project including stale entries. Each record fits 1024 bytes. A link or recheck sends one local proof request with a nonblocking connect and write, a three-second response deadline and a 1024-byte reply limit. No retry, external call or new task occurs. Measure repeated complete rechecks after warm-up on an isolated worker. Require identical outcomes, unchanged project bytes and no added dispatches.

[Interchange](draft-interchange.md) limits Markdown to 2048 bytes inside the existing 4096-byte request. The base can be at most 32 predecessor steps back. Active and archived drafts share the existing quota. Test cold source changes, unsupported edits and stale generations. Measure repeated previews against both the current and oldest allowed base, checking expected projections and unchanged database bytes. Run graph recovery and scale checks after changes to historical reads.

## Specification experiment

Follow the [pinned setup](specifications.md#development-setup) before offline work. Check `cargo fmt --check -p atomos-spec` and `cargo clippy --locked --offline -p atomos-spec --all-targets -- -D warnings`. Run the [fixture commands](specifications.md#offline-draft-experiment) and strict baseline validation. Recheck project recovery with the release project command and the affected workspace suites. OpenSpec remains a development dependency. The opt-in read uses Rust attribution helpers and the optional draft command uses Rust field validation. No hosted workflow is required.

Use a private persistent temporary directory. Record the exact tree, build profile and filesystem. With the same single reading-group fixture, measure the release preview against expected bytes, upstream strict validation against the expected item count, and upstream `show --json` against the expected requirement. These do different work. Measure separate processes with one warm-up and at least 15 timed samples each. Record median, p95, errors and peak process RSS including launcher costs. Measure the release example, dependency tree and generated instructions separately. Trace network activity separately from timing. Keep paths, raw JSON and device results private.

The preview accepts 4096 input bytes and caps the canonical record at 1024 bytes. Use an offline tokenizer with a named encoding to count the actual serialized display hint, structured draft and Markdown independently. Test a short name and a high-variation 32-character name. Target fewer than 100 tokens for the optional hint. Report encoding-specific results and input sizes separately. These samples exclude message framing, client instructions, responses and model reasoning. Do not claim provider savings, full-context limits or service latency from these measurements.

## Worker/service scope

The service test reports 30 synthetic process cancellation samples, verifies terminal state before acknowledgement and checks cooperative stop within the retained deadline. It also covers unread-output backpressure, ordinary file redirection and forced restart. Exact private-environment numbers are not public evidence. Hosted CI results, source and sample counts belong in current state/PR metadata. Actual device-load cancellation, total system resource caps and soak remain later acceptance gates.

## Bounded tool candidate

[Tool bounds](local-tools.md#bounds-and-recovery) include explicit workspace byte/entry/reserve limits, 8-KiB text, 64-KiB frames, process CPU/address-space/descriptors and bounded runtime. Free-space prechecks are not reservations and logical bytes omit filesystem overhead. The fixture read comparison freezes 30 identical reads through SDK and isolated process, checking bytes/hash/final state. Report hosted errors/counts and percentiles separately; no inference, token, power or whole-device optimization claim. Mediated administration and device-load acceptance remain pending.

## Durable local task pipeline

[Local-task bounds and measurements](durable-local-tasks.md#tests-and-measurement) measure 20 independently checked 8-KiB creates, durable acceptance/verified-completion percentiles and saved identity after restart. The child retains its sandbox/resource limits; parent pipe buffering is combined 64 KiB and the deadline starts at durable intent. Idle database scans are avoided. Do not compare this complete pipeline as equivalent work to a standalone read or claim a device/power/token improvement. Numeric public evidence is hosted-only; actual device-load/soak remain pending.

## Browser prototype

Use [the preview instructions](../prototype/README.md) and run `node --test prototype/model.test.js` locally. No dependencies or hosted jobs are needed. The page uses local static files only. Messages are bounded individually to 1,000 characters in the composer. Project count and conversation length are uncapped in this disposable demo. It redraws the selected history on interaction. Keep trials short and reset the tab between runs. Production paging, storage budgets and long-history performance still need qualification.

## Project schedule checks

Use the [private catalog prerequisites](#git-project-checks) and disposable data. Run the timing cases on a host with a stable clock. The fixtures never set the system clock.

```sh
cargo build --locked --offline -p atomos-tasks --features project-execution,provider-replay --bin atomos-projects
cargo test --locked --offline -p atomos-tasks --features project-execution,provider-replay --bin atomos-projects
export ATOMOS_PROJECTS_BIN="$(realpath "${CARGO_TARGET_DIR:-target}/debug/atomos-projects")"
python3 -I scripts/test-project-schedules.py -v
```

The [fixture](../scripts/test-project-schedules.py) shares the execution limits below. Allow for a real missed window. A maximum of 128 retained series shares catalog space with the history, guard and assignments. The optional foreground worker sleeps between bounded batches. Measure idle load separately before deployment.

- Add a real recurrence check with `python3 -I scripts/test-project-schedules.py --two-windows`. It waits for two distinct due times and stops its worker.
- With a disposable user service manager available, run `python3 -I scripts/test-project-schedules.py --supervised`. This creates a transient unit, forces process exits before and after the scheduled check, inspects saved evidence before reconnect and stops the unit. It installs nothing. This does not exercise last logout, interface restart or boot.

## Project execution checks

Use the [private catalog test prerequisites](#git-project-checks) and disposable Linux directories. The execution feature includes project changes. Include replay for the combined change and provider regressions.

```sh
cargo build --locked --offline -p atomos-tasks --features project-execution,provider-replay --bin atomos-projects
export ATOMOS_PROJECTS_BIN="$(realpath "${CARGO_TARGET_DIR:-target}/debug/atomos-projects")"
python3 -I scripts/test-project-execution.py -v
python3 -I scripts/test-project-changes.py
python3 -I scripts/test-project-replay.py
```

The [worker fixture](../scripts/test-project-execution.py) uses a detached process, separate clients, temporary repositories and SQLite failures. It tests one simulated outside destination with no transport. Keep the existing [release gates](workspace-release.md#release-checks) for deployment, hardware and recovery.

- One catalog lease per step, 32 steps per run, 16 active or waiting assignments and 128 retained assignments across projects. Completed and interrupted records remain for review. New work stops at capacity. No automatic eviction. Only the optional supervisor polls.
- Assignment input is limited to 4 KiB. Status uses the conversation response bound. Tasks share the catalog, journal, free-space and change staging limits. Allow separate room for completion and recovery. Each synthetic outside request has one use, zero retries and a 15-minute decision window.
- A successful host check establishes the SQLite and storage checks at that instant only. Test sustained headroom, power loss, trusted time and independent supervision before deployment.

## Project change checks

Use the [Git test prerequisites](#git-project-checks), [pinned OpenSpec setup](specifications.md#development-setup) and a disposable catalog. The change feature works on its own. Build with replay too for the provider attribution check.

```sh
cargo build --locked --offline -p atomos-tasks --features project-changes,provider-replay --bin atomos-projects
export ATOMOS_PROJECTS_BIN="$(realpath "${CARGO_TARGET_DIR:-target}/debug/atomos-projects")"
python3 -I scripts/test-project-changes.py -v
```

The [fixture](../scripts/test-project-changes.py) validates a generated proposal in a temporary checkout with the pinned launcher, then checks recovery, conflicts and separation from execution. No project-supplied scripts run. The [change command](project-changes.md) shares the conversation frame and catalog limits. Canonical drafts use at most 1,024 bytes. New saves stop once the project has 128 change events. Decisions and recovery can still append events subject to available storage. Reserve space for the private stage and preserve pending directories. Full media failure and power loss remain separate release checks.

## Project provider checks

Use the [Git project prerequisites](#git-project-checks) and disposable stores on the development host. This feature also enables the local catalog and reuses the existing stream decoder.

```sh
cargo build --locked --offline -p atomos-tasks --features provider-replay --bin atomos-projects
export ATOMOS_PROJECTS_BIN="$(realpath "${CARGO_TARGET_DIR:-target}/debug/atomos-projects")"
python3 -I scripts/test-project-replay.py
python3 -I scripts/test-project-history.py
python3 -I scripts/test-git-projects.py
```

[Replay](project-provider.md) shares the 64 KiB conversation frame limits. Only one current owner revision of up to 2,048 UTF-8 bytes enters a preview. The fixture accepts up to 32 turns per catalog, including at most two simulated OpenAI admissions and one outstanding OpenAI hold at a time. Unsent checkpoints count toward the 32 turns and hold a review digest until invalidated or resumed. An eligible recheck examines at most 32 turns and starts at most one. These test limits have no relationship to plan quotas or billed tokens. A successful settlement releases only the hold. Reply bodies use the existing message limits. All rows fit under the same database page ceiling or the write fails. Keep the [separate experiment](#provider-access-experiment) as a regression for usage recovery and session replacement.

## Provider access experiment

Use the reviewed development tree and cached dependencies. Set the decoder to the absolute path of the local release build. Provision the [pinned SDK](owner-auth.md#sdk-setup-for-qualification) first. No real credentials, owner store or external transport is used during these checks.

```sh
cargo build --release --locked --offline -p atomos-provider --bin qualification-decode
export ATOMOS_QUALIFICATION_DECODER="$(realpath "${CARGO_TARGET_DIR:-target}/release/qualification-decode")"
cargo test --locked --offline -p atomos-core --features responses-replay --lib --test responses
python3 -I scripts/test-provider-access.py -v
bash scripts/test-auth.sh
timeout 240s node --test scripts/auth/plan-policy.test.mjs
node scripts/test-plan-response.mjs
timeout 900s node --test scripts/auth/openai-provider.test.mjs
cargo test --locked --offline -p atomos-provider
cargo test --locked --offline -p atomos-tasks --test attempts
```

The [SDK tests](../scripts/auth/openai-provider.test.mjs) exercise the installed client with an in-memory transport and disposable credentials. Block socket connections and global fetch. Check the first failure with trailing events, redirects, interrupted transport, malformed usage, a valid answer, request correlation, refusal to replay and encrypted recovery. Exercise the [SDK qualification](owner-auth.md#one-use-sdk-qualification) with separate disposable histories for successful and failed responses. Verify rejection of missing or different evidence, declined approval, changes during review, preserved prior records and a lost receipt. Run the reader and SDK tests against the same release binary. Check that the plan path passes one record of at most 32 KiB to Rust. Verify inert metadata, identity and text conflicts, early failures, malformed totals, duplicate keys and trailing bytes. The fixed qualification keeps the 256 KiB response and 128-event limits. Session replies keep the same byte limit and allow 1,024 events. Check the SDK final response against missing or repeated items, named SSE events, conflicting text, SDK exceptions and verifier faults. Test that the SDK receives validated keepalives before, during and after text. Check the shared four-notice limit and compare empty and structured metadata with identical answer evidence. Test conflicting top-level fields, missing usage, duplicate keys and oversized frames. Verify the reduced record and receipt exclude metadata contents. Exercise multiple deltas, a missing or altered SDK event and the unchanged reservation after a closed metadata rejection. Reject cumulative delta bytes or terminal text over 4 KiB before verification, including multibyte input split across deltas. Compare diagnostics off and on with the same fixtures. Confirm that the SDK sees all notices and the same request count, including when a local rejection follows a completed event. Recover both an earlier generic diagnosis and a specific rejection from encrypted fixtures without reopening either decision. No extra process or network call retries a rejected completion.

The [plan policy tests](../scripts/auth/plan-policy.test.mjs) use disposable encrypted stores and stubbed catalog traffic. Run them separately from the shorter authentication suite. The [reader test](../scripts/test-plan-response.mjs) copies the selected decoder and matching source modules to temporary storage, injects synthetic fragments and removes its private directory. It makes no model calls. The [terminal observation](inference-architecture.md#terminal-observation) checks both failure positions, compact output, conflicting frames and malformed usage against the same synthetic reader.

The [offline experiment](provider-feasibility.md) uses disposable SQLite files, synthetic events and a bounded single-message context. Its one-use permits and test clock are simulated. Preserve the distinction between reported counts, accepted local reservations and account headroom. The test launches only the fixed decoder with an empty child environment. There is no resident process. Keep measurements private.

## Owner qualification bounds

The [end-to-end check](owner-auth.md#end-to-end-qualification) adds at most one review, intent and receipt. Test the exact paired diagnostic, a different observation, missing evidence, read-only preview, required flags, decline, changed history, one dispatch with structured metadata, receipt recovery, missing acknowledgement and replay refusal. Check reported usage with and without an HTTP request reference. Keep all earlier holds unchanged.

The [diagnostic qualification](owner-auth.md#sdk-diagnostic-qualification) adds at most one review, intent and receipt. Test the exact prior payload rejection, refusal of a receipt with an observation, required flags, read-only preview, decline, changed history, one dispatch, independent SDK observation, retained usage, missing receipt and replay denial. Diagnostic mode shares the same bounded response and deadline.

The [native answer check](owner-auth.md#native-answer-qualification) adds at most one encrypted review, intent and receipt. Test the offline preview, mismatched or incomplete history, refusal before account traffic, decline, tampering, successful synthetic SDK completion, duplicate submission and lost receipt. Use the same release verifier for the SDK and replay checks. The [final response check](owner-auth.md#final-response-qualification) adds a separate review, intent and receipt. Test the exact prior rejection and reject a diagnosed or missing receipt before discovery. Check the offline preview, included-only confirmation, tamper detection, one synthetic completion and interruption. The [metadata check](owner-auth.md#metadata-compatibility-qualification) adds one independent review, intent and receipt. Check the original generic diagnosis against missing and more specific receipts. Exercise a validated keepalive, decline, review conflict, single dispatch, interruption and replay refusal. The [snapshot qualification](owner-auth.md#snapshot-qualification) adds a distinct review, intent and receipt. Test the offline preview, changed and missing evidence, decline, interruption and replay refusal. Use a synthetic keepalive with nested metadata to check SDK text assembly without assuming the cause of a past failure. The longer offline test deadline covers the extra encrypted history checks. The provider deadline stays at 30 seconds.

The [usage recovery check](owner-auth.md#usage-recovery-qualification) adds at most one encrypted review, intent and receipt. Test the paused tenth receipt, missing capacity confirmation, declined approval, repeated limit, successful synthetic recovery, lost receipt and replay prevention with disposable stores. No polling or reset job runs.

Each [one-use operation](owner-auth.md#one-use-qualification) runs outside the service. The optional diagnostic adds at most three encrypted records and holds the same per-request limits. The [stream checks](inference-architecture.md#stream-check-policy) add at most six encrypted records across two separately approved requests. Each operation holds the account writer lock during interactive review (up to two minutes), the single HTTPS exchange (30-second deadline), decoding and journal writes. Allow 16 KiB for response headers, 256 KiB for the body and two seconds for a single decoder process with bounded output. The optional end marker shares the existing event and wire limits. Decoder output remains bounded to 256 bytes. Rejection diagnostics use the same receipt and require no additional requests or processes. Local timeouts and byte limits cannot bound provider generation. Keep terminal and release evidence private. Use only synthetic data in automated checks.

## Browser review checks

Use the [SDK chat prerequisites](#sdk-chat-checks) and the pinned release decoder. Point the test environment at the new catalog binary. Run with disposable files and no external provider connectivity.

```sh
cargo build --locked --offline -p atomos-tasks --features browser-plan --bin atomos-projects
python3 -I scripts/test-browser-plan.py -v
node scripts/test-chat-ui.mjs
node --test scripts/auth/openai-provider.test.mjs
```

Exercise the browser action with synthetic HTTPS, reject browser claims and settlements and verify restart, redaction and simulation holds. Check the private journal separately with an encrypted fixture and fake transport. Verify changed text, lost receipts, exact input, ordinary non-arithmetic output and duplicate denial. Bound the single prepared message to 512 printable ASCII bytes. Retain the SDK stream limit, 4 KiB answer text limit and one 30-second request. No resident provider process or additional background polling is required.

## Chat session checks

Use the offline chat test setup, disposable account fixtures and the matching catalog binary.

```sh
cargo build --locked --offline -p atomos-tasks --features chat-session --bin atomos-projects
python3 -I scripts/test-chat-session.py -v
node scripts/test-chat-ui.mjs
node --test scripts/auth/chat-grant.test.mjs
```

Exercise one approval, bounded context, duplicate denial, expiry, stop, restart, redaction, usage pause and ambiguous transport. Keep the SDK transport synthetic. Check explicit reconnect reads without generation. Limit grants to four hours and 32 turns, with one outstanding send, 2,048 UTF-8 bytes per owner message, 4,096 bytes per answer and two context pairs. The foreground utility watches catalog changes with a 30-second fallback. The browser bounds progress reads and offers manual refresh.

## Browser session controls

Use the [session setup](#chat-session-checks) with an entry test executable built using `--features browser-session`, the pinned SDK in the auth directory and the qualification decoder. The HTTPS test needs Linux, libseccomp, a short private temporary path and local sockets. Use disposable identities only.

```sh
node scripts/test-chat-ui.mjs
node --test scripts/auth/browser-session.test.mjs scripts/auth/chat-grant.test.mjs
python3 -I scripts/test-browser-session.py -v
```

Verify the disabled route, replay and wrong-login denial, review cancellation, one approval, reconnect, two synthetic SDK replies, stop and rejection of a later send. The broker inherits one local listener, allows eight concurrent control connections, one session worker and five unlock attempts per minute per process. The browser polls only while checking or starting. The owner session retains the same time, turn, context and receipt limits.

## Assisted application checks

Run `python3 -I -B scripts/executor/test_design.py` with the same offline environment as the planner, a local OpenSpec installation and disposable repositories. Check the workspace UI fixture too. The design test covers project selection, stale reviews, one simulated answer, example failure, schema rejection, strict generated specifications and local branch contents. Check a second design independently before allowing a live request.

The fixed prompt and payload together fit 2,048 bytes. A design is at most 3,500 bytes with up to six document fields, eight columns, six outputs and eight examples. Each formula has at most 24 tokens. The generated app permits 100 documents with 500 rows each, subject to browser quota. A job uses the existing commit queue and one separately reviewed provider turn. There is no persistent model process.

## Assisted planning checks

The workspace UI and session controller tests cover the optional server credential. A capability probe reads configuration only. The HTTPS fixture runs the manual and saved paths with a disposable private file and substitutes the service directory and socket ownership check. Test actual isolation, credential decryption and recovery separately following [server unlock](server-vault.md).

Run `node --test scripts/auth/browser-session.test.mjs`, `node scripts/test-workspace-ui.mjs` and `python3 -I -B scripts/executor/test_browser_planning.py` with the workspace prerequisites. The disposable review uses HTTPS, a local socket pair, isolated Codex and a simulated SDK response. Verify the actual socket permissions and service separation separately. Task reads return up to 16 rows. A planning control carries at most 1,160 bytes before the login binding. Limit a review to two minutes, one worker and one turn. The private client exchange times out after 270 seconds. A completed status is available to the same review for up to one minute.

Run `python3 -I -B scripts/executor/test_planner.py` with the workspace test binaries, pinned Codex and decoder from the project fallback checks. Deny external traffic and allow only local test connections. Verify zero invocations for local work, one simulated exchange for an unfamiliar compound request, reload, stale selection, double claim, uncertain usage, malformed output and a disposable proposal with no Git changes.

Exercise a two-request recovery across status questions and a catalog check. Check exact source order and exclusion of the other events. Verify that a changed head voids a preview, a withdrawn source removes its proposal, and a simulated plan cannot create tasks. The selector uses one current page of at most 50 events and up to two original messages. It never truncates a prompt to fit.

One explicitly started watcher polls one project every five seconds for at most 15 minutes. Each poll runs a short catalog command. No model is resident. The broker accepts at most 2,048 bytes including the instructions and encoded request. Longer prompts remain local. Keep at most 128 planner claims per project. A selection ends the watch, including on decline or failure.

The workspace suite includes a saved proposal fixture using disposable data. Check local answers across reconnects, duplicate saves, stale reviews, cross-project rejection and withdrawal. The UI fixture checks the local composer and text rendering. Each project allows 128 attached proposals within the shared catalog limit. Each answer is at most 256 bytes. The proposal and its questions retain the existing planning bounds.

The [project fallback checks](#workspace-work-checks) also exercise the encrypted unknown receipt, local terminal decision and readback with external sockets denied. Check cancellation, stale decisions, concurrent writers, project isolation, a separately approved new task, another interruption and unchanged original usage. Only the disposable fixture may supply an automated challenge answer. The project journal remains bounded at 256 session records within its existing size limit.

Run `python3 -I -B scripts/executor/test_missing_reply.py -v` for local pipe closure, malformed frames, safe diagnostics and the consumed claim. The SDK fixture varies fragmentation while holding answer content fixed. Check 128, 129, 240, 650 and 1,024 events, a terminal marker at the boundary, rejection at 1,025, and independent rejection of a 4,097-byte answer. Run the encrypted [project fallback checks](#workspace-work-checks) to verify readback, unchanged holds and replay denial.

Run `scripts/test-workspace-work.py` in the offline test environment with the reviewed Codex executable selected by `ATOMOS_CODEX_TEST`. The assisted planning fixture uses disposable stores and a local simulated provider. Check the compound expense tracker request, a paraphrase, an expanded clarification, negative cases, restart, reuse and forgetting. Use `node scripts/test-workspace-ui.mjs` for the conversation rendering check. Routine routing starts no additional process.

Allow up to 2,048 bytes for a planning request and 4,096 bytes each for the complete prompt and simulated response. Reject oversize frames. A proposal contains one to twelve tasks, at most four assumptions and three questions. The app server starts only for a selected turn. A saved simulation is separate from provider usage and executable work.

## Writing checks

Exercise private review with the browser planning test, the workspace UI fixture and `python3 -I -B scripts/executor/test_github_publish.py`. Use disposable histories and local Git remotes. Check wrong projects, replaced refs, multi-part readback, restart, duplicate and conflicting decisions, feedback limits, stale offers and local base changes. Each preview read transfers at most 24,000 bytes as hexadecimal in the existing 64 KiB response. At most three reads reconstruct the 64 KiB HTML. Each rechecks the pinned branch and evidence. Verify frame isolation, keyboard interaction, cancellation and review reload in a private test browser before activation.

Use the [workspace prerequisites](#workspace-work-checks) and the pinned validator. Run `python3 -I -B scripts/executor/test_design.py`, `node scripts/test-workspace-ui.mjs` and `python3 -I -B scripts/executor/test_browser_planning.py`. Test the saved credential and single draft against a disposable account. The private account bridge must accept `--writing-control` with its fixed catalog anchor. Keep general commit control unavailable to both web and account services. Check the typed review, a single simulated turn, scope rejection, restart, an incomplete response, a clean checkout and strict validation of the generated requirements. Run catalog unit tests for malformed mappings and mixed requests. Keep fixtures private for installed project acceptance.

Run `python3 -I -B scripts/executor/test_preview.py` as an unprivileged user with Internet sockets denied (`RestrictAddressFamilies=AF_UNIX`), a file size limit and the reviewed Node runtime. Check changed inputs, incomplete counts, denied writes and failure after a plausible report. The helper allows 15 seconds and reads up to 8 KiB of test output plus one overflow byte. For an operator preview, the same browser planning fixture checks the original branch, missing or extra rows, failed counts, wrong scope, file changes, conflicting replay and the per-task display. The frame is limited to 96 KiB. HTML is limited to 64 KiB and the test source to 16 KiB. One to five documents each need 1 to 128 passing checks. Only Git blob input accepts more than 4 KiB, with a bounded nonblocking write. A successful submission needs no background process or model call.

A writing job covers one to five tasks with an aggregate prompt of at most 2,048 bytes and a draft of at most 3,500 bytes. Each task creates two local files. The same limits on Git input, history and approval apply.

## Local application checks

Use the workspace work commands below with system Node.js available at `/usr/bin/node`. The local build tests a fixed program of at most 16 KiB with a four-second deadline and a 32 MiB old-space setting. This setting does not cap process memory. Each of the seven Git blobs must fit the existing 4 KiB limit. No new daemon is needed.

Check the browser fixture, the worker suite including interruption after commit, stale review and changed checks, and the generated package with strict OpenSpec validation. Verify the broken month filter is rejected. Repeat with the release catalog in a disposable project before deployment. A simulated document is separate from a real-browser application test.

## Workspace work checks

Run `node scripts/test-workspace-ui.mjs` for the local status detour, pending question, earlier request, collapsed check, forgotten message and active session. Run `python3 -I -B scripts/test-workspace-work.py Work.test_project_status -v` with the workspace prerequisites below for a real catalog check in a disposable project. Compare the history head after readback.

The interface fixture uses the shipped scripts and synthetic page data. Exercise the local composer during an active simulated session, restore an unanswered question, reject wrong examples, distinguish local and external sends, and double-click assignment. The disposable HTTPS project-thread test starts from a goal, restarts, answers with a rule, checks the plan and its tasks, prepares it, assigns a branch, verifies the commit and checks the history for provider activity. Neither fixture replaces checking the installed interface in a browser.


Run the workspace suite with disposable data. The dialogue test checks reconnect, intervening messages, idempotent delivery, revision and project isolation, forgotten sources, the review checklist and zero assignment. The UI fixture exercises a follow-up and a blank answer. Catalog tests check separate behaviors from one goal, rule selection, missing examples and correcting contradictions. Limit the local rule snapshot to 512 ASCII bytes and each reply to 256 bytes. No model or additional process is needed for planning.

For [request planning](workspace-work.md#plan-a-task), run the catalog tests with `cargo test --offline --locked -p atomos-tasks --features workspace-work --bin atomos-projects` and the workspace and [publisher fixtures](#github-publication-checks). Check mixed operations, conflicts, scope and revision, clarification, suggested examples, the saved checklist and the separate Codex wait. The local rule planner handles one message up to 512 ASCII bytes, at most four local steps and two to eight examples. It starts no subprocess and needs no credentials. The browser saves a new project message before requesting a preview. Reuse a saved message to avoid duplicate notes.

For the [project fallback](offline-executor.md#one-project-task), use the workspace and pinned SDK prerequisites below. Run `python3 -I -B scripts/executor/test_project_task.py /path/to/reviewed/codex` and the existing qualification regression with isolated data. The fixture rebuilds the encrypted history and may take several minutes. Check one owner decision, no duplicate dispatch, independent browser serial accounting, no external socket and recovery after a refused request.

For [local commits](workspace-work.md#implement-and-commit), also set `ATOMOS_CODEX_TEST` to the reviewed native app-server executable. Run `python3 -I -B scripts/executor/test_tool_cache.py` for local download fixtures. The combined workspace suite uses a disposable catalog and local binary. Verify no client starts on a deterministic task, a missing binary waits, the simulated route consumes one turn, and an interrupted receipt resolves to the same commit. Check a changed base, stale approved files, a linked target, unrelated staged content, disabled hooks, cache tampering and a failed example. Only loopback connections are needed.

The worker accepts up to 128 commit assignments per project. Repository metadata inspection stops at 32,768 entries and a depth of 18. The application prompt is at most 2,048 bytes and the response at most 4,096 bytes. [Workspace icons](instance-avatars.md#workspace-icons) are limited to 512 KiB for the account and Codex and 3 MiB for the instance, each up to 2,048 pixels per side. Reuse the decoded image for each role during the session. A pinned native tool is at most 512 MiB and is installed only when needed.

Use the [workspace prerequisites](#project-workspace-checks) and pinned OpenSpec launcher. Build the combined catalog last and point the fixtures at that executable. Set `ATOMOS_ENTRY_TEST` from the [entry test build](#offline-chat-checks) with `browser-session` and use the existing offline qualification decoder.

```sh
cargo build --offline --locked -p atomos-tasks --features workspace-work --bin atomos-projects
export ATOMOS_PROJECTS_BIN="$(realpath "${CARGO_TARGET_DIR:-target}/debug/atomos-projects")"
node scripts/test-workspace-ui.mjs
python3 -I scripts/test-workspace-work.py -v
python3 -I scripts/test-project-changes.py
python3 -I scripts/test-project-execution.py
```

For rule implementations include system Python 3. The workspace fixture stops HTTPS before dispatch, checks separate number and text packages, a wrong expectation, cancellation, stale commits, changed specs, destination conflicts and restart after a failed completion write. Verify that duplicate assignment returns one task and that tampering fails a fresh read. Each job uses one Python child with a two-second wait limit, at most 4 KiB of generated input, up to eight examples, five additional cases and two output files. The deterministic worker needs no persistent interpreter or provider session.

The optional proposal consumes one existing session send, a prompt of at most 2,048 bytes and an answer of at most 4,096 bytes. The expression is limited to 160 printable ASCII characters. Only recognized rules get the five extra cases. The workspace fixture exercises isolated SDK context, a disconnected web entry, rejection, example failure, stale authority, stop and read-back. Use disposable accounts with outbound connections blocked. No provider call or deployed catalog is required for these tests.

Repeat with the release catalog before activation. Exercise disabled routes, wrong scope, commit drift, oversized and binary files, stale drafts, duplicate submission, cancellation, unrelated work and independent publication while HTTPS is stopped. Check recovery, exact bytes and the synthetic SDK flow separately. Exercise Trash with an eligible project, wrong name, stale revision, protected original project and pending work. Restore after restart and compare the history and repository identity. Removed entries count toward the same 32-project ceiling. The [inspection bounds](workspace-work.md#inspection-limits) and [assignment limits](#project-execution-checks) both apply. Check supervisor idle load, catalog lock latency and storage headroom separately on the intended deployment.

Existing function updates use the same worker and interpreter. Each run accepts at most 96 combined cases and 4 KiB of generated Python including tests. The review reserves space for the proposed function. Updates stop at either limit without dropping old cases. Budget for two copies of the small package during exchange. The workspace tests cover a tracked source update, failed old and new cases, staged changes, shared files, stale reviews, simulated ChatGPT edits and recovery after exchange with a failed receipt write.

## Project workspace checks

Use the [browser session setup](#browser-session-controls). Run `node scripts/test-workspace-ui.mjs` and `python3 -I scripts/test-browser-session.py WebSession.test_workspace -v`. Check remembered selection, unavailable storage, stale IDs, independent tabs, logout and no send on reload. Rehearse [workspace startup](project-workspace.md#workspace-startup) using copied units with the drop-in, service manager validation and isolated boot enablement and rollback. An isolated test cannot establish a successful host reboot. Exercise two projects and an excluded checkout, duplicate creation, restart, wrong-project review and send, shared accounting, exact simulated context and withdrawal after forgetting. The catalog ceiling is 32 projects including excluded and unfinished entries. Each page reads a bounded index and one project. The existing storage, grant and context limits apply.

## Project documentation checks

With the [workspace prerequisites](#workspace-work-checks), run the Git project, workspace work, UI, design, browser planning and publication fixtures. Run `scripts/executor/test_preview.py` with Internet sockets denied. Cover the clean checkout, missing overview recovery, owner files, local acceptance before linking, exact branch documents, screenshot checksums and metadata rejection. Check file equality against a disposable Git remote.

The README limit is 8 KiB. Allow one 24 KiB PNG with sides up to 2048 pixels, 8-bit RGB or RGBA and no interlacing or ancillary chunks. The verifier bounds decompression by the expected row size. The private checked-preview input is at most 144 KiB including hexadecimal encoding. The application publication reply stays bounded at 256 KiB. Other channels retain their limits. Use compact encoding and a smaller image if the combined payload is too large.

## GitHub publication checks

The publisher fixture exercises repeated polls in Trash and after restore, wrong project and policy, rejected mutations, blocked removal during delivery, and fresh linking. Check that idle polls never construct the transport. Disable retired timers to eliminate even local wakeups. A catalog upgrade needs no new daemon or table.

For a checked app, exercise publication over the private catalog socket with a payload larger than the browser frame. Confirm that missing or stale approval, a changed branch, a simulated draft, earlier local acceptance, public policy and requested changes cannot cause a push. Interrupt queue insertion and verify that the decision also rolls back. Replay acceptance, compare the local bare remote commit and files with the checked build and verify the next poll is idle. Run the publisher with its 64 MiB file size limit and network access restricted to local fixtures. The catalog permits up to 256 KiB for an application package on this channel. Browser frame limits are unchanged.

Use the [workspace work prerequisites](#workspace-work-checks) and the reviewed combined catalog. Run `python3 -I -B scripts/executor/test_github_publish.py` and `node scripts/test-workspace-ui.mjs`. The fixture substitutes local bare repositories and disposable policy material. Verify successful delivery, exclusion of unrelated staged files, old and simulated assignments, policy changes, failed tests, a competing branch, changed base, interrupted delivery, the Unix socket and restricted receipt links. Trace connections to confirm no non-loopback traffic. Validate rendered service templates separately with `systemd-analyze verify`. Use local OpenSSL to generate disposable signing material. Check the issuer with synthetic installation responses, rejected permission and identity changes, and two deliveries under one binding. No registered key or GitHub Actions job is needed.

Each invocation checks at most one delivery. The control request is limited to 2 KiB and the response to 64 KiB. Git commands have a 25-second deadline and a 64 KiB captured output allowance. The publisher unit limits file size to 64 MiB per file, memory to 256 MiB, tasks to 32 and startup to 240 seconds. The separate issuer has 40 seconds, 128 MiB and three API calls per delivery, with a 128 KiB limit per response. Bound total temporary storage at the site. A large repository can exceed these limits and require a different policy.

## Optional GitHub work

[GitHub work limits](github-work.md#limits-and-recovery) bound each file, model disclosure, pending execution and journal. Do not reset reservations on failures.
