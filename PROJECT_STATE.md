# AtomOS current engineering state

Updated 2026-12-08. Active work: MVP Step 4c, narrowly mediated service administration. Main base a6c964d17fb5db266c36b0e9ae8c5e0eae380f37 (PR #49) passed [main CI](https://github.com/idmfrank/atomos/actions/runs/46224829260). Candidate implementation and validation only; no merge, deployment activation, owner credential access or live inference.

## Progress

| Step | Scope | Current status |
| --- | --- | --- |
| 1 | MVP contract | Complete and merged |
| 2 | Persistent task runtime and worker/service loop | Complete and merged |
| 3 | Authenticated LAN web interface | Complete and merged; private owner login/HTTPS confirmation received |
| 4a | Isolated local tools | Complete and merged |
| 4b | Durable local tasks/browser | Complete and merged; workspace lease fix and merged CI passed |
| 4c | Mediated service administration | Implemented candidate; hosted privileged/browser validation and review pending |
| 5 | Local reasoning/model integration | Next; private calibration required |
| 6 | Continuous learning/graph consolidation | Not started; AMG foundations available |
| 7 | Scoped system/network observation | Not started; payload capture remains later |
| 8 | Optional external inference | Not integrated; auth/accounting foundations available |
| 9 | Deployment and MVP qualification | Synthetic web privately confirmed; local-tool/service activation, integrated acceptance/reboot/soak pending |

## Implemented scope

The [service adapter](docs/service-administration.md) adds typed inspect/start/stop/restart by registered alias to the existing durable local-task actor and opt-in authenticated browser. The web process stays unprivileged. A pinned child drops inherited privileges/handles, checks root Unix-socket peer identity, then applies mandatory connected-channel-only Landlock V3/seccomp before sending bounded input. The separately installed broker accepts only the configured kernel owner UID and a current root-policy/broker/service-executable digest.

Broker startup and every request reject remote, automounted, overlay or unknown filesystem views; service socket clients accept only the canonical root-broker runtime path. Only exact broker-rendered atomos-managed units qualify, with no aliases/drop-ins/triggers or arbitrary unit/command hooks. Each managed service has a different non-root identity, no capabilities or network sockets (explicit socket/socketpair/io_uring denial), read-only system/protected homes, private temporary space and explicit process/cgroup bounds. The hardened root broker has AF_UNIX-only networking, no capabilities/escalation and only its runtime directory writable. Root/package configuration and a trusted service manager remain assumptions; unrestricted root/same-UID tampering are not solved.

Scope/idempotency binding includes optional service configuration. File-only None serialization preserves existing scope bindings. Durable task acceptance and action intent precede client dispatch; a successful receipt precedes separate read-only verification of requested final service state and task completion. Restart requires a new invocation identity at the broker. Duplicate submissions and process restarts cannot blindly repeat an action. Missing receipts, stale state/policy or deadlines remain uncertain, never success or implicit retry.

Cancellation prevents new actor dispatch and kills/reaps the client. A request already delivered to the broker or accepted by the service manager can finish; cancellation is not service rollback or proof of daemon quiescence. Process state is sampled verification, not general application health. No arbitrary existing-service manager, general shell/sudo, unit editing, package manager, model, learning or external-effect approval transport is added.

The existing isolated file executor, durable synthetic/file modes, task budgets, protected SSH/control paths and memory/accounting compatibility remain. No registry version/checksum replacement or new registry package is introduced; only the existing rustix net feature is enabled. Default task/core compiler gates remain 1.77/1.75; optional tools/web remain 1.95.

## Candidate validation

Pure tests cover bounded strict registry/protocol/name/action authority, identity separation, generated no-network/no-privilege units and unavailable/legacy file-only behavior. Browser-state tests cover exact service request/scope replay and absence of authority when unconfigured. Full offline regression, worker lifecycle, affected sandbox/task/web fixtures, response replay, admission/session regressions and tool/durable-file benchmarks passed. Final service-state/compatibility additions also passed targeted tool/task/web reruns.

Hosted-only disposable fixtures exercise real hardened broker and system-manager units, independent start/stop/restart identities, duplicate/restart safety, kernel egress/filesystem denial, unauthorized peers, stale digest/executable and changed unit refusal, real PAM/HTTPS service tasks and a third Chromium journey. The hosted service suite is not yet qualified: [candidate CI](https://github.com/idmfrank/atomos/actions/runs/46230407270) failed at broker readiness. Bounded startup diagnostics showed a running broker: the unprivileged fixture could not observe the owner-protected runtime directory. The readiness check now uses fixture-admin observation without broadening permissions, and the negative-peer test can reach the broker to exercise kernel UID authentication. A later run found a separate file-fixture readiness race: the PID marker became visible before its contents were written. The helper now atomically publishes its complete PID and the cancellation test validates it before retaining the original child-reaped assertion. Process-death fixtures also distinguish ESRCH/ENOENT from other proc read errors when a child disappears during observation. An isolated real overlay mount must be refused before broker startup. Thirty repeated child-entry suites passed after the proc observation fix. Hosted real-service/browser acceptance now runs immediately after the base smoke checks, before unrelated benchmarks, with every existing gate retained. The filesystem allowlist also admits local kernel BPF/SELinux pseudo-filesystems and local FAT EFI filesystems while retaining remote/automount/overlay denial; bounded category diagnostics identify any remaining unsupported class. Broker readiness and real overlay rejection now pass; the first service-task refusal is being diagnosed using fixed property/check categories. Browser wording distinguishes local service actions from workspace-only files, and reconnect acceptance locates the exact saved task through paginated events. The service-manager idle Job property is empty, so the broker now accepts an explicit empty/zero job while still rejecting missing or live jobs. Draft CI now runs focused regressions and real service/browser security checks; ready-for-review, non-draft updates, main and manual runs retain full regressions, compiler gates and benchmarks. Twenty service timing samples run in the full tier. The isolated production broker channel is checked directly before higher-level task tests, with fixed frame/action refusal categories for diagnosis. A valid serialized client frame must decode with the same policy, request and expiry before transport integration is claimed. Final hosted acceptance remains pending. Twenty durable service inspection timing samples are planned by that fixture, not completed evidence. Broker release bytes also bind the policy digest so an upgrade invalidates old authority.

Baseline [PR #49 CI](https://github.com/idmfrank/atomos/actions/runs/46224373318) passed all 26 workflow steps; its deterministic inherited-descriptor lease regression and existing active-owner exclusion remain mandatory. Repeated feature/compiler runs and benchmark samples are not additional distinct tests. Do not claim full A01-A13 or conversational MVP acceptance from fixture results.

## Operations and remaining gates

The installed synthetic HTTPS service remains unchanged. File/service activation needs reviewed private executable copies, workspace/store and broker registry/configuration, dedicated service identities and verified systemd definitions. Do not give the web owner generic sudo/systemctl/polkit privileges. Preserve SSH, existing PAM/network rules, owner data, identity and unknown usage. No service installation or package provisioning is performed by source tests.

All builds/tests/Git preparation run on the approved remote checkout or hosted CI. Public source, metadata, logs and artifacts contain generic requirements/examples and hosted fixture evidence only; actual identities, host details, paths, certificates, inventory and private measurements remain outside the repository.

Natural-language/multi-step reasoning, automatic learning/retention, observation, external approvals/inference and integrated reboot/load/soak remain pending. Main-DB caps and free-space checks are not total storage reservations. Advisory locks/hashes are not protection against privileged hostile writers or hard real-time kernel I/O. Next capability work is measured local reasoning after this candidate is reviewed and merged.
