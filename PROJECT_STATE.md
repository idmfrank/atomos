# AtomOS current engineering state

Updated 2026-11-28. Active work: MVP Step 3, authenticated LAN web control plane. Main base 71da53ba5e25a57ded96a86733e94eda60137623 (PR #45) passed [post-merge CI](https://github.com/idmfrank/atomos/actions/runs/46147860235). Source/tests/docs only; no merge, service deployment, real tools, private vault access or live inference.

## Progress

| Step | Scope | Current status |
| --- | --- | --- |
| 1 | MVP contract | Complete and merged |
| 2 | Persistent task runtime and worker/service loop | Complete and merged |
| 3 | Authenticated LAN web interface | Implementation/test complete; PR #46 awaiting owner review/merge |
| 4 | Local tools and administrative authority | Next after web review; not started |
| 5 | Local reasoning/model integration | Not started; private calibration required |
| 6 | Continuous learning/graph consolidation | Not started; AMG foundations available |
| 7 | Scoped system/network observation | Not started; payload capture remains later |
| 8 | Optional external inference | Not integrated; auth/accounting foundations available |
| 9 | Deployment and MVP qualification | Not started |

## Implemented scope

The [HTTPS/PAM browser adapter](docs/lan-web.md) owns the existing bounded synthetic worker directly. It adds local static assets, OS owner login, protected in-memory sessions, Host/Origin/CSRF and explicit peer CIDRs, idempotent submission, cursor activity, bounded action inspection, cancel and conservative resume. No HTTP/proxy/public listener or extra resident bridge. A dedicated PAM policy is required; login checks the service owner's local OS password/account through a bounded unprivileged child, never an AtomOS password database. Mutual TLS is not enabled.

The browser preserves one unconfirmed key/goal in tab-scoped storage and retries only with that key. Reconnect/logout never resubmit/cancel accepted tasks. Goals remain private labels for a fixed counter recipe; completion is synthetic verification, not natural-language understanding. Tools, models, learning and external approvals are truthfully unavailable. The worker adds read-only Actions inspection without altering dispatch/recovery policy.

AMG, text CLI, provider decoder/admission/accounting and owner auth are unchanged. Existing registry versions/checksums are preserved. Web adds locked HTTP/TLS/PAM support and declares the project build requirement Rust 1.95; task/core minimum gates remain separate at 1.77/1.75.

## Candidate validation

[Hosted CI 46156021983](https://github.com/idmfrank/atomos/actions/runs/46156021983) passed for runtime source bd3d0ac8b74f3625d2a986607f480ae1ad2805db. Distinct suite: 238 cases (178 Rust, 34 Python, 26 Node), plus one real Chromium journey. Repeated feature/compiler runs, cancellation samples and subprocess-only fixtures are not additional tests. The project web build uses Rust 1.95 in CI; separate core 1.75 and task 1.77 gates passed. Source-state evidence for later commits is recorded in PR metadata and reconciled at the next reviewed change.

Fifteen web Rust cases cover verified/untrusted/mismatched certificates, peer restrictions, Host/Origin/CSRF, login/session/input limits, reconnect/idempotency/conflicts, truthful action history and cancellation. Completion checks wait for committed state within the bounded service fixture window. Six Node cases cover browser working-state replay, same-key retries, password exclusion from storage, logout, text rendering and input limits.

Seven hosted real-PAM cases validate a disposable local account, wrong/locked/expired credentials, IPv4/IPv6 restrictions, restart/session invalidation and 30 HTTPS cancellation trials. No owner credentials are used. The Chromium journey passes login, submission, reload, task/action inspection, local-only page requests, mobile layout and logout under strict CSP. Hosted synthetic desktop/mobile screenshots were visually reviewed.

Retained workspace, worker/process, decoder (18,000 samples), owner-auth/accounting/admission, frozen session/text-reference and benchmark regressions passed. Full 1K/10K/100K graph parity/quality/recovery also passed in the approved remote checkout; numerical private-environment measurements/logs remain unpublished. Active links, publication boundaries and staged/published tree identity were reviewed. No unsafe project code or existing registry version/checksum replacement is added.

These are synthetic subsets of A05-A07/A11, not conversational MVP/device acceptance. Real owner login, trusted browser TLS, intended subnet/firewall/IPv6 exposure, PAM/supervisor privilege compatibility, actual boot/isolation and soak remain Step 9 gates.

## Operations and publication

All builds/tests and Git preparation run in the approved remote development checkout or hosted CI. No desktop/WSL Cargo workload. Actual certificates, keys, inventory, paths and configuration stay private outside the repository. No real PAM/SSH policy, service, firewall or browser trust change is installed by source tests. Private host certificate preparation is separate from public source; publish no fingerprint or host-specific material.

The generic web user-unit/PAM templates need reviewed deployment and administrative installation. Do not run web as root; preserve SSH/recovery and qualify PAM helper compatibility before stronger supervisor restrictions or real tools. Deployment/resource/reboot/soak remain Step 9. Next capability: a bounded local executor with explicit privilege/egress confinement, without granting authority from model/data content.
