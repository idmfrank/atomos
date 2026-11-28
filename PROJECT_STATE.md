# AtomOS current engineering state

Updated 2026-11-28. Active work: MVP Step 3, authenticated LAN web control plane. Main base 71da53ba5e25a57ded96a86733e94eda60137623 (PR #45) passed [post-merge CI](https://github.com/idmfrank/atomos/actions/runs/46147860235). Source/tests/docs only; no merge, service deployment, real tools, private vault access or live inference.

## Progress

| Step | Scope | Current status |
| --- | --- | --- |
| 1 | MVP contract | Complete and merged |
| 2 | Persistent task runtime and worker/service loop | Complete and merged |
| 3 | Authenticated LAN web interface | Implementation complete; candidate validation/review pending |
| 4 | Local tools and administrative authority | Next after web review; not started |
| 5 | Local reasoning/model integration | Not started; private calibration required |
| 6 | Continuous learning/graph consolidation | Not started; AMG foundations available |
| 7 | Scoped system/network observation | Not started; payload capture remains later |
| 8 | Optional external inference | Not integrated; auth/accounting foundations available |
| 9 | Deployment and MVP qualification | Not started |

## Implemented scope

The [HTTPS/PAM browser adapter](docs/lan-web.md) owns the existing bounded synthetic worker directly. It adds local static assets, OS owner login, protected in-memory sessions, Host/Origin/CSRF and explicit peer CIDRs, idempotent submission, cursor activity, bounded action inspection, cancel and conservative resume. No HTTP/proxy/public listener or extra resident bridge. A dedicated PAM policy is required; login checks the service owner's local OS password/account through a bounded unprivileged child, never an AtomOS password database. Mutual TLS is not enabled.

The browser preserves one unconfirmed key/goal in tab-scoped storage and retries only with that key. Reconnect/logout never resubmit/cancel accepted tasks. Goals remain private labels for a fixed counter recipe; completion is synthetic verification, not natural-language understanding. Tools, models, learning and external approvals are truthfully unavailable. The worker adds read-only Actions inspection without altering dispatch/recovery policy.

AMG, text CLI, provider decoder/admission/accounting and owner auth are unchanged. Existing registry versions/checksums are preserved. Web adds locked HTTP/TLS/PAM support and declares tested compiler Rust 1.95; task/core minimum gates remain separate at 1.77/1.75.

## Candidate validation

Server-safe HTTPS/task/browser-state and full retained regression/scale checks passed. HTTPS authority normalization, actor-failure detection under traffic and both supervisor-template parsers passed focused regression. Hosted real-PAM checks passed seven disposable-account cases; The real Chromium journey and desktop/mobile visual review passed; older-compiler and final full-CI qualification remain pending. Browser assertions use native locators under the unchanged strict CSP. Completion fixtures wait for committed state within the existing service test window rather than assume fsync completion from a fixed sleep; isolated account fixtures own copies of the built binaries so no runner-home traversal is needed. New coverage targets 15 Rust cases and six Node cases, seven hosted-only disposable-account HTTPS/PAM tests and one real Chromium journey. Candidate distinct suite target: 238 test cases (178 Rust, 34 Python, 26 Node), plus one browser journey. Repeated compiler/feature runs, cancellation samples and subprocess-only fixtures are not additional tests.

Checks include trusted/untrusted/mismatched certificates, peer-family restrictions, Host/Origin/CSRF, login/session/input limits, event reconnect/idempotency/conflicts, truthful action history, cancellation, expired/logout sessions, lost-response browser replay and text rendering. Hosted tests exercise real local PAM password/account validation against a disposable account, not owner credentials; generated localhost fixtures/screenshots contain no deployment information. Numerical private-environment measurements/logs remain unpublished.

Hosted CI/commit links for this candidate belong in review metadata and will be reconciled in the next reviewed change. The merged baseline suite was 210 distinct tests. Do not claim a passing conversational MVP, deployed owner login, firewall/IPv6 exposure, certificate trust, actual boot/isolation or soak from synthetic tests.

## Operations and publication

All builds/tests and Git preparation run in the approved remote development checkout or hosted CI. No desktop/WSL Cargo workload. Actual certificates, keys, inventory, paths and configuration stay private outside the repository. No real PAM/SSH policy, service, firewall or browser trust change is installed by source tests. Private host certificate preparation is separate from public source; publish no fingerprint or host-specific material.

The generic web user-unit/PAM templates need reviewed deployment and administrative installation. Do not run web as root; preserve SSH/recovery and qualify PAM helper compatibility before stronger supervisor restrictions or real tools. Deployment/resource/reboot/soak remain Step 9. Next capability: a bounded local executor with explicit privilege/egress confinement, without granting authority from model/data content.
