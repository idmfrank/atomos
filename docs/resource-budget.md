# Resource requirements and validation

Use the target Linux environment. Determine filesystem, usable/free space and operational headroom privately before quotas/model selection; public docs must not identify deployment hardware or capacity. [State](../PROJECT_STATE.md) | [Roadmap](agent-roadmap.md).

## MVP defaults and gates

[The MVP contract](mvp-contract.md#initial-bounds-and-service-behavior) defines initial task/action/input/output/queue bounds, mandatory storage caps and resource calibration before activation. These are proposed defaults, not measurements or deployed limits. Test task quality with 20 frozen ordinary-language trials (at least 18 correct, zero unsafe/false completion), cancellation over 30 load trials, and a 24-hour device soak. New checks A01-A13 remain unimplemented; do not count them as existing tests.

## Measure

Idle/active service RSS, startup, CPU/wakeups, web/reconnect/cancel latency, executor/isolation overhead, durable tasks and recovery. Report model task success/errors, first/completion latency, peak RAM and assets separately from commands/retrieval. Reserve SSH/recovery resources.

Learning: throughput/drop counts, queue bounds, consolidation CPU/I/O, evidence rotation, graph/index growth and derived deletion under disk pressure. Set retention from actual growth and reserve; no indefinite packet/transcript archive.

Compare equivalent inputs/state/policy/durability with independent expected facts, revisions, ranking/context bytes, output and charge totals. Record commit, host/compiler/filesystem, counts/errors and p50/p95/p99. Tmpfs is not device durability; preserve fsync and report incomplete samples. Bytes are not tokens, retrieval is not general intelligence, RSS is not whole-device memory/power.

## Offline checks

```bash
cargo test --locked --offline -p atomos-tasks --all-targets
bash scripts/test-task-service.sh
bash scripts/test-web.sh
bash scripts/test-tools.sh
bash scripts/test-local-tasks.sh
bash scripts/benchmark-local-tasks.sh
bash scripts/benchmark-tools.sh
bash scripts/benchmark-tasks.sh
bash scripts/test.sh
bash scripts/test-responses.sh
node --test scripts/auth/protocol.test.mjs
bash scripts/test-atomic-admission.sh
bash scripts/benchmark-outcomes.sh
bash scripts/test-session.sh
bash scripts/benchmark-session.sh
cargo +1.75.0 test --locked --offline -p atomos-core --features atomic-admission --all-targets
AMG_SAMPLES=100 AMG_RECOVERY=1 bash scripts/benchmark-amg.sh 1000 10000 100000
```

Provision locked dependencies explicitly. Durability benchmarks need private TMPDIR on the intended persistent filesystem and strace for syscalls. Tests may obtain frozen reference source temporarily from Git history; it is not archived in the branch. Core Rust 1.75 checks do not establish whole-workspace compiler compatibility. The new task library declares Rust 1.77 for existing rusqlite syntax and has separate minimum-version CI checks.

CI runs regressions/decoder/auth/admission/session/1K checks; the manual workflow runs full 1K/10K/100K graph scale/recovery. Record current candidate results in PROJECT_STATE with exact source/run links. [Task measurements](task-runtime.md#validation-and-measurement) cover synthetic persistence and library cancellation acknowledgement only. New service/model/executor/learning checks await implementation. No power, token-saving or local-model quality claim is established.

## Current hosted task measurement

[Hosted CI 46104110281](https://github.com/idmfrank/atomos/actions/runs/46104110281) measured the published synthetic task fixture: 200 submissions/intents, 100 effects/verifications and 100 cancellations; acknowledgement p50/p95/p99 0.804971/0.995897/2.314585 ms; one open/recovery sample 2.035816 ms; process RSS 4,416 KiB; apparent fixture store 86,528 bytes; release example 432,112 bytes. All final-state assertions passed. This is hosted-runner product validation, not deployment inventory, private-environment evidence, an equivalent-engine comparison or real-worker latency qualification. [Source/run provenance](../PROJECT_STATE.md#candidate-validation).


## Worker/service scope

The service test reports 30 synthetic process cancellation samples, verifies terminal state before acknowledgement and checks cooperative stop within the retained deadline. It also covers unread-output backpressure, ordinary file redirection and forced restart. Exact private-environment numbers are not public evidence. Hosted CI results, source and sample counts belong in current state/PR metadata. Actual device-load cancellation, total system resource caps and soak remain later acceptance gates.

## Web control plane

[HTTPS/PAM bounds](lan-web.md#bounds-and-validation) cap connections, headers/bodies, sessions, login attempts, helper duration and worker requests. Static assets are embedded with no frontend build/runtime or resident bridge. Real browser tests run on hosted CI, not on the device. PAM headers/libclang are build dependencies, not an added resident service. Device RSS/CPU/latency/firewall and soak limits require private calibration; do not treat fixture tests or dependency sizes as deployment measurements.

## Bounded tool candidate

[Tool bounds](local-tools.md#bounds-and-recovery) include explicit workspace byte/entry/reserve limits, 8-KiB text, 64-KiB frames, process CPU/address-space/descriptors and bounded runtime. Free-space prechecks are not reservations and logical bytes omit filesystem overhead. The fixture read comparison freezes 30 identical reads through SDK and isolated process, checking bytes/hash/final state. Report hosted errors/counts and percentiles separately; no inference, token, power or whole-device optimization claim. Durable task integration and opt-in registered-service administration are implemented; device-load acceptance remains pending.

Hosted tool evidence: [CI 46212525810](https://github.com/idmfrank/atomos/actions/runs/46212525810), runtime source 9ccc3ad71798e1b075eb72e283b18bdc235cb101. Thirty 8-KiB reads per mode, zero errors, exact bytes/hash/final-state parity. SDK p50/p95/p99: 0.157083/0.187350/0.221895 ms; isolated executable round trip: 1.469764/1.497667/1.677322 ms. These are synthetic hosted-runner timings; the added process boundary is measured, not a speedup or device-capacity claim.

## Durable local task pipeline

[Local-task bounds and measurements](durable-local-tasks.md#tests-and-measurement) measure 20 independently checked 8-KiB creates, durable acceptance/verified-completion percentiles and saved identity after restart. The child retains its sandbox/resource limits; parent pipe buffering is combined 64 KiB and the deadline starts at durable intent. Idle database scans are avoided. Do not compare this complete pipeline as equivalent work to a standalone read or claim a device/power/token improvement. Numeric public evidence is hosted-only; actual device-load/soak remain pending.

Hosted durable-file evidence: [CI 46219467088](https://github.com/idmfrank/atomos/actions/runs/46219467088), runtime source a98c87fd713e792851ed333a095d5174665d8d01. Twenty 8-KiB create tasks, zero errors and independently verified files/identities after restart. Acceptance p50/p95/p99 0.692710/0.767857/0.804442 ms; verified completion 13.953230/14.023753/14.026991 ms. These are synthetic hosted timings for the complete task pipeline, not private device measurements or an equivalent standalone-read comparison.

## Service administration bounds

[Service mediation](service-administration.md#verification-bounds-and-recovery) uses a sleeping Unix listener rather than polling or a resident shell. System-manager commands and client processes have explicit deadlines/output caps; separate cgroup/process/storage-authority limits apply. Hosted fixtures measure twenty complete durable inspection tasks, preserving sampled state and one dispatch per task; no equivalence, device-performance, token or power improvement is implied. Publish hosted run/source evidence only.

## Validation tiers

Draft PR iterations run fast workspace regression plus tool/task boundaries and real disposable-account service/browser acceptance, without unrelated benchmarks or the old-compiler matrix. Marking a PR ready for review triggers the full offline job; non-draft updates, main pushes and manual runs also run the full regression/security/compiler/benchmark suite. Never merge based only on draft checks. Full service acceptance includes twenty timing samples. Deployment should promote the reviewed tested release and perform bounded health/login/function/recovery smoke checks; it should not rebuild or repeat the full development benchmark matrix. Device-load/reboot/soak remain separately scheduled acceptance work, not a requirement for each minor deployment.
