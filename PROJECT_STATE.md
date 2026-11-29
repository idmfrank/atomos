# AtomOS current engineering state

Updated 2026-11-28. Active work: MVP Step 4a, bounded local filesystem tools and aggregate inspection. Main base c98e5861bb518566b44c86e3646dd3144ac7b479 (PR #46) passed [post-merge CI](https://github.com/idmfrank/atomos/actions/runs/46157322930). This candidate changes source/tests/docs only; no merge, executor activation, private vault access or live inference.

## Progress

| Step | Scope | Current status |
| --- | --- | --- |
| 1 | MVP contract | Complete and merged |
| 2 | Persistent task runtime and worker/service loop | Complete and merged |
| 3 | Authenticated LAN web interface | Complete and merged; private owner login/HTTPS confirmation received |
| 4 | Local tools and administrative authority | In progress: isolated tool foundation implemented; durable task/browser integration and mediated administration pending |
| 5 | Local reasoning/model integration | Not started; private calibration required |
| 6 | Continuous learning/graph consolidation | Not started; AMG foundations available |
| 7 | Scoped system/network observation | Not started; payload capture remains later |
| 8 | Optional external inference | Not integrated; auth/accounting foundations available |
| 9 | Deployment and MVP qualification | Synthetic web privately deployed/confirmed; integrated acceptance, reboot and soak remain pending |

## Implemented scope

The [bounded local executor](docs/local-tools.md) supports private workspace create/read/replace/list/mkdir/find/move/trash/restore and aggregate filesystem/memory/CPU inspection. The one-request Rust executable requires openat2, fully enforced Landlock V3, seccomp and no-new-privileges; it rejects root, inherited capabilities, unsafe stdio/extra descriptors, remote mounts and special files. Explicit logical byte/entry/free-space bounds, expected hashes, recoverable originals, synchronized writes and final-state checks bound effects. Unsupported isolation fails closed.

The direct SDK is not sandboxed. The production executable is separate from the existing worker/web and has no shell, service administration, network, model or credential adapter. The web listener's bind capability must not be inherited by tools. Durable action intent, uncertain-effect reconciliation, cancellation supervision and independent task verification are required before connecting it. Same-UID/root tampering, hostile external writers and atomic disk reservation are not solved.

The [HTTPS/PAM browser adapter](docs/lan-web.md) continues to own the bounded synthetic worker directly. It supports owner login, protected sessions, Host/Origin/CSRF/peer CIDRs, idempotency, task/activity/action inspection, cancellation and conservative resume. Browser goals are private labels for a fixed counter recipe, not natural-language execution. Mutual TLS is not enabled.

AMG, text CLI and provider decoder/admission/accounting are unchanged. Existing owner stores/account identity/unknown usage remain intact. New registry packages are locked; existing registry versions/checksums are preserved. Workspace/web/tools build with Rust 1.95; separate task/core minimum gates remain 1.77/1.75.

## Candidate validation

The merged web baseline passed [candidate CI](https://github.com/idmfrank/atomos/actions/runs/46156021983), followed by successful main CI above. These are synthetic subsets, not full conversational MVP acceptance.

[Hosted CI 46212525810](https://github.com/idmfrank/atomos/actions/runs/46212525810) passed for runtime source 9ccc3ad71798e1b075eb72e283b18bdc235cb101. The tool candidate adds 12 Rust cases, ten unprivileged process cases and two isolated privileged cases for bind mounts and root/inherited capabilities. The audited distinct full suite is 264 cases (192 Rust, 46 Python, 26 Node), plus the retained real Chromium journey. This corrects the initial projected count: two existing core unit cases occur only in the default feature configuration and must be included in the union. Repeated feature/compiler and benchmark samples are not additional cases.

Tool fixtures independently check exact effects/recovery, registration, quotas, stale hashes, path/link/special-file rejection, strict input/redaction, cancellation/deadline, output backpressure, inherited descriptors, outside access, socket/exec denial and post-open directory reparenting. The read comparison requires 30 equivalent 8-KiB reads with exact bytes/hash/final-state checks through both SDK and isolated executable. Only hosted fixture measurements may be published.

Full regressions and graph 1K/10K/100K parity/quality/recovery passed in the approved remote checkout with the staged/published runtime tree verified identical. Hosted CI also passed the retained decoder, auth/accounting, admission/outcome/session comparisons, core 1.75/task 1.77 compiler gates, browser/PAM and tool fixtures. Private logs and numerical device measurements remain unpublished. Documentation-only reconciliation follows the tested runtime; final head/run evidence is recorded in PR metadata.

## Operations and remaining gates

Development and installed release are separate. All builds/tests/Git preparation run in the approved remote checkout or hosted CI; no desktop/WSL Cargo workload. Public source contains requirements and synthetic hosted evidence only. Actual addresses, accounts, inventory, certificates, paths, limits, units and deployment logs remain private.

The owner confirmed the synthetic browser deployment and standard HTTPS operation. This does not qualify real tools, conversational reasoning, reboot continuity, load or soak. Source tests never use owner passwords or change owner PAM/SSH policy; real PAM fixtures use disposable hosted accounts.

Step 4b: bind typed tools to durable task/action identity and intent, policy, cancellation and read-only crash reconciliation before browser dispatch. Step 4c: narrowly mediated service administration with protected SSH/control plane and external-effect confinement. Complete all affected A01-A13 gates before claiming MVP. No new executor deployment is included in this candidate.
