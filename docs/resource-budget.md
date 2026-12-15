# Resource requirements and validation

Use the target Linux environment. Determine filesystem, usable/free space and operational headroom privately before quotas/model selection; public docs must not identify deployment hardware or capacity. [State](../PROJECT_STATE.md) | [Roadmap](agent-roadmap.md).

## MVP defaults and gates

[The MVP contract](mvp-contract.md#initial-bounds-and-service-behavior) defines initial task/action/input/output/queue bounds, mandatory storage caps and resource calibration before activation. These are proposed defaults, not measurements or deployed limits. Test task quality with 20 frozen ordinary-language trials (at least 18 correct, zero unsafe/false completion), cancellation over 30 load trials, and a 24-hour device soak. Existing fixtures cover only subsets of A01–A13.

## Measure

Idle/active service RSS, startup, CPU/wakeups, web/reconnect/cancel latency, executor/isolation overhead, durable tasks and recovery. Report model task success/errors, first/completion latency, peak RAM and assets separately from commands/retrieval. Reserve SSH/recovery resources.

Learning: throughput/drop counts, queue bounds, consolidation CPU/I/O, evidence rotation, graph/index growth and derived deletion under disk pressure. Set retention from actual growth and reserve; no indefinite packet/transcript archive.

Compare equivalent inputs/state/policy/durability with independent expected facts, revisions, ranking/context bytes, output and charge totals. Record commit, host/compiler/filesystem, counts/errors and p50/p95/p99. Tmpfs is not device durability; preserve fsync and report incomplete samples. Bytes are not tokens, retrieval is not general intelligence, RSS is not whole-device memory/power.

## Offline checks

Work directly in a separate checkout on the approved Linux development host. Use reviewed code, temporary synthetic stores, no owner credentials and no live inference. Do not register the host as a GitHub runner. Select the commands relevant to the change. Provision locked dependencies before testing.

Before publishing, run `python3 scripts/check-publication.py`. To include proposed metadata, set `GITHUB_EVENT_PATH` for that command to a private JSON file outside the repository with `pull_request.title`, `pull_request.body` and `head_commit.message` nested as in a GitHub event. Review the diff, commit and PR text manually as well. There is no automatic publication scan on GitHub.

```bash
cargo test --locked --offline --workspace --features atomos-core/atomic-admission
cargo test --locked --offline -p atomos-tasks --all-targets
bash scripts/test-task-service.sh
bash scripts/test-web.sh
bash scripts/test-tools.sh
bash scripts/test-local-tasks.sh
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

The provider suite uses Rust 1.95 and the OpenSSL CLI for ephemeral TLS fixtures. The existing workspace checks include it. The focused suite requires no accounts, machine certificates or listening ports. Durability benchmarks need private TMPDIR on the intended persistent filesystem and strace for syscalls. Tests may obtain frozen reference source temporarily from Git history; it is not archived in the branch. Core Rust 1.75 checks do not establish whole-workspace compiler compatibility. The task library requires Rust 1.77 for existing rusqlite syntax. Run these compatibility checks locally with the specified toolchains. The authentication suite has a two-minute local timeout for its encrypted fixtures. Treat a timeout as incomplete evidence.

### Which checks run when

| Change or deployment | Where to check |
| --- | --- |
| Documentation or workflow edits | Review text, links, workflow syntax and trigger conditions locally. |
| Routine code change | Run affected suites locally. Run workspace tests for cross-crate changes. |
| Provider or account utility only | Check the provider, replay and authentication paths locally. No hosted login test is needed for a standalone utility. |
| Release candidate | Verify applicable regression, compiler, recovery and benchmark results on the reviewed tree. Reuse matching results. Run additional deployment fixtures only as specified below. |
| Graph scale or recovery | Run the local AMG benchmark with the relevant sizes and recovery enabled. Keep device results private. |
| Web deployment affecting OS authentication, HTTPS, browser behavior or browser task integration | Select `web` for real PAM login and Chromium journeys on a disposable runner. |
| Tool deployment affecting filesystem isolation, mounts or privileges | Select `tools` for privileged mount and capability fixtures on a disposable runner. |
| Both deployment boundaries affected | Select `both` once. |

No workflow runs on push, PR or merge. When isolation is required, select **Actions → Deployment checks → Run workflow** on the reviewed ref. Verify its resolved commit and the selected scope before promotion. The workflow never deploys software. Keep privileged fixtures off the development and deployment host. Never set `GITHUB_ACTIONS` locally to bypass those boundaries.

Record the source commit and tree, checks, results, pending work and applicable run links privately. Keep the installed service separate from the checkout. Verify startup, protection, recovery and rollback as applicable to the release.

Run the affected fixture during development. For offline accounting, `cargo test --locked --offline -p atomos-tasks --test attempts` covers limits, failed writes, cancellation and process death. The parent test runs the subprocess-only helper at each durable boundary. The suite already runs under workspace tests. Before release, require successful qualification on the reviewed revision and the applicable scale and recovery evidence. Verify the promoted source tree matches the tested tree. Requalify after relevant changes. Keep private measurements separate from hosted fixture results. [Task measurements](task-runtime.md#validation-and-measurement) cover synthetic persistence and library cancellation acknowledgement.

The local task suite exercises one direct read followed by five mock submissions with one active worker. The test records acceptance and observed completion time, including queue and polling delay. Five observations are a functional check. For release measurements, use repeated trials. Record errors, p50/p95, CPU, peak RSS, persistence overhead, idle application memory and OS memory separately. Require zero idle provider traffic and attribution for every decision. Measure the share of routine commands served locally against a fixed corpus.

## Current hosted task measurement

[Hosted CI 46104110281](https://github.com/idmfrank/atomos/actions/runs/46104110281) measured the published synthetic task fixture: 200 submissions/intents, 100 effects/verifications and 100 cancellations; acknowledgement p50/p95/p99 0.804971/0.995897/2.314585 ms; one open/recovery sample 2.035816 ms; process RSS 4,416 KiB; apparent fixture store 86,528 bytes; release example 432,112 bytes. All final-state assertions passed. This is hosted-runner product validation, not deployment inventory, private-environment evidence, an equivalent-engine comparison or real-worker latency qualification. [Source/run provenance](../PROJECT_STATE.md#candidate-validation).


## Worker/service scope

The service test reports 30 synthetic process cancellation samples, verifies terminal state before acknowledgement and checks cooperative stop within the retained deadline. It also covers unread-output backpressure, ordinary file redirection and forced restart. Exact private-environment numbers are not public evidence. Hosted CI results, source and sample counts belong in current state/PR metadata. Actual device-load cancellation, total system resource caps and soak remain later acceptance gates.

## Web control plane

[HTTPS/PAM bounds](lan-web.md#bounds-and-validation) cap connections, headers/bodies, sessions, login attempts, helper duration and worker requests. Static assets are embedded with no frontend build/runtime or resident bridge. Real browser tests run on hosted CI, not on the device. PAM headers/libclang are build dependencies, not an added resident service. Device RSS/CPU/latency/firewall and soak limits require private calibration; do not treat fixture tests or dependency sizes as deployment measurements.

## Bounded tool candidate

[Tool bounds](local-tools.md#bounds-and-recovery) include explicit workspace byte/entry/reserve limits, 8-KiB text, 64-KiB frames, process CPU/address-space/descriptors and bounded runtime. Free-space prechecks are not reservations and logical bytes omit filesystem overhead. The fixture read comparison freezes 30 identical reads through SDK and isolated process, checking bytes/hash/final state. Report hosted errors/counts and percentiles separately; no inference, token, power or whole-device optimization claim. Task integration, mediated administration and device-load acceptance remain pending.

Hosted tool evidence: [CI 46212525810](https://github.com/idmfrank/atomos/actions/runs/46212525810), runtime source 9ccc3ad71798e1b075eb72e283b18bdc235cb101. Thirty 8-KiB reads per mode, zero errors, exact bytes/hash/final-state parity. SDK p50/p95/p99: 0.157083/0.187350/0.221895 ms; isolated executable round trip: 1.469764/1.497667/1.677322 ms. These are synthetic hosted-runner timings; the added process boundary is measured, not a speedup or device-capacity claim.

## Durable local task pipeline

[Local-task bounds and measurements](durable-local-tasks.md#tests-and-measurement) measure 20 independently checked 8-KiB creates, durable acceptance/verified-completion percentiles and saved identity after restart. The child retains its sandbox/resource limits; parent pipe buffering is combined 64 KiB and the deadline starts at durable intent. Idle database scans are avoided. Do not compare this complete pipeline as equivalent work to a standalone read or claim a device/power/token improvement. Numeric public evidence is hosted-only; actual device-load/soak remain pending.

Hosted durable-file evidence: [CI 46219467088](https://github.com/idmfrank/atomos/actions/runs/46219467088), runtime source a98c87fd713e792851ed333a095d5174665d8d01. Twenty 8-KiB create tasks, zero errors and independently verified files/identities after restart. Acceptance p50/p95/p99 0.692710/0.767857/0.804442 ms; verified completion 13.953230/14.023753/14.026991 ms. These are synthetic hosted timings for the complete task pipeline, not private device measurements or an equivalent standalone-read comparison.

## Owner qualification bounds

Each [one-use operation](owner-auth.md#one-use-qualification) runs outside the service. The optional diagnostic adds at most three encrypted records and holds the same per-request limits. The [stream checks](inference-architecture.md#stream-check-policy) add at most six encrypted records across two separately approved requests. Each operation holds the account writer lock during interactive review (up to two minutes), the single HTTPS exchange (30-second deadline), decoding and journal writes. Allow 16 KiB for response headers, 256 KiB for the body and two seconds for a single decoder process with bounded output. The optional end marker shares the existing event and wire limits. Decoder output remains bounded to 256 bytes. Rejection diagnostics use the same receipt and require no additional requests or processes. Local timeouts and byte limits cannot bound provider generation. Keep terminal and release evidence private. Use only synthetic data in automated checks.
