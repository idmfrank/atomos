# AtomOS current engineering state

Updated 2026-11-28. Active work: MVP Step 4b, durable scoped local-file execution and opt-in browser integration. Main base 36a863a2e3dbd621ee0d6791fd6b230c1934f37f (PR #47) passed [main CI](https://github.com/idmfrank/atomos/actions/runs/46213598235). Candidate source/tests/docs only; no merge, deployment activation, private vault access or live inference.

## Progress

| Step | Scope | Current status |
| --- | --- | --- |
| 1 | MVP contract | Complete and merged |
| 2 | Persistent task runtime and worker/service loop | Complete and merged |
| 3 | Authenticated LAN web interface | Complete and merged; private owner login/HTTPS confirmation received |
| 4a | Isolated local tools | Complete and merged |
| 4b | Durable local tasks/browser | Implemented; owner review/merge pending |
| 4c | Mediated service administration | Next; not implemented |
| 5 | Local reasoning/model integration | Not started; private calibration required |
| 6 | Continuous learning/graph consolidation | Not started; AMG foundations available |
| 7 | Scoped system/network observation | Not started; payload capture remains later |
| 8 | Optional external inference | Not integrated; auth/accounting foundations available |
| 9 | Deployment and MVP qualification | Synthetic web privately confirmed; local-tool deployment, integrated acceptance/reboot/soak pending |

## Implemented scope

The [durable local worker](docs/durable-local-tasks.md) binds a typed request/label/idempotency key to one registered workspace, executable digest, policy and explicit limits. It rejects owner-home/standard SSH scopes and any overlap with coordinator storage, live web configuration, certificates/keys or executor/control-plane executables. It commits scoped task acceptance and action intent before launching a pinned production ELF over bounded pipes. Child entry drops capabilities/inherited descriptors, sets no-new-privileges/parent-death protection, then retains mandatory openat2, Landlock V3 and seccomp. There is no arbitrary command, administrative, model, credential or network adapter.

Successful bounded receipts are durably stored before independent read-only verification of real file/directory/recovery state. Verified action state precedes task completion. Versioned replacement, source/destination checks, recoverable trash/restore and backup verification are implemented for the typed catalog. Completed result reads include a bounded recorded operation/path summary without echoing file-creation payloads into metadata. The simple browser form exposes resource inspection, list/read, create and mkdir; advanced mutations are API operations, not guessed from labels.

Cancel saves stop intent before killing/reaping a running child and acknowledging. outcome_uncertain flags unverified/cancelled intents that may have partial effects. Restart never dispatches interrupted work automatically. Resume requires a durable successful receipt and current matching state/scope, then finishes without another tool dispatch. Missing receipt, stale state/scope, budget exhaustion and storage failure never authorize replay or false completion.

Synthetic mode and stores remain separate. Existing task stores without optional local tables still open; local mode requires an explicitly initialized fresh store with a distinct policy, not an automatic migration/reset. Optional local-tools builds require Rust 1.95; default task/core minimum gates remain 1.77/1.75. Existing memory/provider data and account identities/unknown usage are untouched. Existing registry versions/checksums remain preserved.

## Candidate validation

[Hosted CI 46221758244](https://github.com/idmfrank/atomos/actions/runs/46221758244) passed for runtime source 0f5f6dd2fa3f625027aaeffc2d2615c9ef433b71: 286 distinct cases (208 Rust, 50 Python, 28 Node), plus two real Chromium journeys. Rust cases are grouped by completed test-harness blocks, not interleaved Cargo stderr headers; feature/compiler repetitions, ignored child helpers and benchmark samples are not additional cases. This includes both new registration cases and owner-readable saved action summaries. The final documentation-only count reconciliation follows this verified runtime; final-head CI is tracked in PR metadata.

The merged tool baseline passed 262 distinct cases (190 Rust, 46 Python, 26 Node), plus a real hosted Chromium journey. [Runtime CI](https://github.com/idmfrank/atomos/actions/runs/46212525810), [final candidate CI](https://github.com/idmfrank/atomos/actions/runs/46213236929) and main CI above are green. Repeated feature/compiler and benchmark samples are not additional cases.

The new dedicated fixture suite covers full real file operations/recovery, duplicate/conflict binding, stale versions/scopes, isolated mode separation, forced storage failure, old-store compatibility, false/malformed/oversized replies, intent deadlines, stop/cancel and five actual process-kill boundaries. Authenticated API fixtures cover real file results/restart and authority/request protection. Three process tests cover inherited descriptor cleanup, wrong-parent refusal and parent-death termination; two new browser-state tests cover exact scoped replay. Hosted tests add real disposable-account PAM/HTTPS file execution, a second real Chromium journey and positive inherited-capability dropping. Owner passwords are never used.

Targeted fixtures, full offline regressions, the 20-task durable file benchmark and graph 1K/10K/100K parity/quality/recovery passed in the approved remote checkout. Hosted real-account/browser, inherited-capability and minimum-compiler gates remain mandatory CI checks before review readiness. Current head results, exact tested source/run links and hosted numerical evidence are recorded in PR metadata, with source-tree identity verified. Private deployment measurements/logs are not public evidence.

## Operations and remaining gates

The installed synthetic HTTPS service is unchanged. Opt-in local mode requires a protected executable copy, an explicitly initialized workspace/limits, a separate initialized local-task store and reviewed private configuration. The parent keeps only its required listener/login arrangement; child privilege removal does not alter parent PAM/SSH policy. No task service, firewall, owner password policy, vault or installed binary is changed by source tests.

All builds/tests/Git preparation run remotely or in hosted CI, with no desktop/WSL Cargo workload. Public source contains requirements, generic examples and synthetic hosted evidence only; inventory, addresses, accounts, paths, certificates, rendered units and private measurements remain outside the repository.

One typed action per task is implemented; natural-language/multi-step planning, learning, external approvals and mediated service administration remain pending. Private task receipts can include file content within the main-DB cap; no transcript archive, automatic learning or retention purge is added. Main-DB caps/free-space prechecks are not aggregate storage reservations. Advisory leases/hashes do not solve same-UID/root tampering, hostile concurrent writers or hard real-time kernel I/O. Complete affected A01-A13 and device-load/reboot/soak gates before claiming conversational MVP.
