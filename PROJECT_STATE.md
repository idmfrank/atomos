# AtomOS current engineering state

Updated 2026-11-28. Active work: correct a workspace-lease lifetime bug found after merging Step 4b in PR #48. Current main is 04e38e4342ea947a3672231efb3ef3877f1878c8. Its [post-merge CI](https://github.com/idmfrank/atomos/actions/runs/46223304855) failed in the tools entry-cap test with an unexpected Conflict; later workflow gates were skipped. Local-tool deployment remains pending. No deployment activation, private vault access or live inference.

## Progress

| Step | Scope | Current status |
| --- | --- | --- |
| 1 | MVP contract | Complete and merged |
| 2 | Persistent task runtime and worker/service loop | Complete and merged |
| 3 | Authenticated LAN web interface | Complete and merged; private owner login/HTTPS confirmation received |
| 4a | Isolated local tools | Complete and merged |
| 4b | Durable local tasks/browser | Merged; post-merge lease fix and full CI validation pending |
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

## Current validation

PR #48 final-head source d74ffa78298d8b6c4bf8e4d2febaacb29292f6b8 passed [candidate CI](https://github.com/idmfrank/atomos/actions/runs/46222732430): 286 distinct cases (208 Rust, 50 Python, 28 Node), plus two real Chromium journeys. Merged main failed afterward; candidate success does not supersede the failed main gate.

The intermittent failure was reproduced using the unchanged workspace integration tests. Temporary private diagnostics identified nonblocking flock acquisition returning WouldBlock. A concurrent fork can retain the shared open-file description until exec, despite close-on-exec, so closing the original descriptor alone does not deterministically release a finished owner's lock. The fix explicitly unlocks on Workspace drop and acquires the lock only after other fallible constructor setup. A deterministic regression retains a duplicate descriptor: a competing active owner must fail, the finished owner's lease must release while the duplicate survives, and the next active owner must still exclude competitors. It failed before the fix and passes afterward. The original 12-case parallel workspace suite passed 100 consecutive runs after the fix; these repetitions are not new distinct cases.

Affected full offline regression, tool isolation/process fixtures, durable local task/API/child-supervision fixtures, web Rust/TLS/browser-state fixtures and both tool-read/durable-file benchmarks passed after the fix. No private numerical measurements are published. Hosted CI remains required for the final candidate, including PAM/Chromium, inherited-capability and compiler gates. Exact final source/run evidence belongs in PR metadata until the next reviewed state reconciliation. Public evidence must use hosted fixtures; private logs and measurements remain outside the repository.

The new dedicated fixture suite covers full real file operations/recovery, duplicate/conflict binding, stale versions/scopes, isolated mode separation, forced storage failure, old-store compatibility, false/malformed/oversized replies, intent deadlines, stop/cancel and five actual process-kill boundaries. Authenticated API fixtures cover real file results/restart and authority/request protection. Three process tests cover inherited descriptor cleanup, wrong-parent refusal and parent-death termination; two new browser-state tests cover exact scoped replay. Hosted tests add real disposable-account PAM/HTTPS file execution, a second real Chromium journey and positive inherited-capability dropping. Owner passwords are never used.



## Operations and remaining gates

The installed synthetic HTTPS service is unchanged. Opt-in local mode requires a protected executable copy, an explicitly initialized workspace/limits, a separate initialized local-task store and reviewed private configuration. The parent keeps only its required listener/login arrangement; child privilege removal does not alter parent PAM/SSH policy. No task service, firewall, owner password policy, vault or installed binary is changed by source tests.

All builds/tests/Git preparation run remotely or in hosted CI, with no desktop/WSL Cargo workload. Public source contains requirements, generic examples and synthetic hosted evidence only; inventory, addresses, accounts, paths, certificates, rendered units and private measurements remain outside the repository.

One typed action per task is implemented; natural-language/multi-step planning, learning, external approvals and mediated service administration remain pending. Private task receipts can include file content within the main-DB cap; no transcript archive, automatic learning or retention purge is added. Main-DB caps/free-space prechecks are not aggregate storage reservations. Advisory leases/hashes do not solve same-UID/root tampering, hostile concurrent writers or hard real-time kernel I/O. Complete affected A01-A13 and device-load/reboot/soak gates before claiming conversational MVP.
