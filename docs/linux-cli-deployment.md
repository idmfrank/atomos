# Linux operations and recovery

Use authorized SSH for interactive work. Keep connection details, account configuration and deployment manifests private. No host model or network listener beyond SSH is required. The [sample workspace](ssh-workspace.md) uses a private Unix socket. Supervise it separately from the login shell. Test user-manager lifetime and startup before claiming unattended availability.

## Local Git projects

The [catalog command](git-projects.md) is an opt-in development tool. Use a fresh private directory and disposable repositories. Keep the command for existing project memory separate. No service unit, credentials, network access or installation change is required. Review [interrupted creation](git-projects.md#interruption-and-recovery) before repeating any request. For disposable histories, review [the explicit schema upgrade and stopped restore](project-history.md#recovery) first. Never mix catalog binary versions after enabling history. The [replay feature](project-provider.md) requires a separate disposable catalog and a compatible build for all later access. It has no installation or startup step. The [change command](project-changes.md) upgrades history separately. Keep the disposable catalog and its checkout on one filesystem and use the matching features after upgrade. The [assigned worker](project-execution.md) runs separately from the submission client and exits after a bounded pass. It requires no unit changes or system privileges. Keep it outside the installed sample workspace.

### Optional project supervisor

Use [project schedules](project-schedules.md) only with a disposable upgraded catalog. Run the foreground worker as its unprivileged owner with a fixed working directory, a verified executable and no provider credentials. The [transient rehearsal](resource-budget.md#project-schedule-checks) exercises automatic process restart. A user manager can stop at last logout. Demonstrate user-session independence and boot recovery separately before installing anything. Keep the existing sample service and catalog separate.

## Private browser entry

The [entry library](../crates/atomos-entry/src/lib.rs) is available for isolated evaluation. An optional foreground executable serves the [owner access trial](#owner-page-trial). No installation command runs on build. The existing CLI and sample worker keep their private interfaces. A merge or local preview never starts a listener. Require a separate installation decision. Keep the actual origin, LAN ranges, OS identity, certificate, key paths and recovery manifest in private operator configuration outside Git. An operator note records intent and must never be loaded as configuration.

### Isolated readiness

`Entry::bind(None)` opens nothing. A trusted caller in a Tokio runtime can explicitly supply one `Settings` value with an HTTPS origin, socket address, prefix length, certificate chain, matching private key and independently trusted anchor. The library never discovers configuration, reads credentials from disk or resolves DNS. Use a lowercase ASCII DNS name with no path and optional explicit `:443`. Bind a single assigned address on port 443. Supply an IPv4 private subnet contained in one RFC 1918 block (up to /30) or an IPv6 unique local subnet (/48 to /128). Only that family and subnet can reach the handshake. IPv4 network and broadcast addresses are excluded.

Each `serve_one` waits for a peer and handles at most one connection. Only a matching TLS connection and HTTP/1.1 `GET /ready` return a fixed `ready` line. It says nothing about login, task progress or worker health. Dropping the entry releases its socket. Never install a test harness or route browser traffic to the sample worker. Run the [isolated checks](resource-budget.md#https-entry-checks) without privileges.

### Owner sessions

A trusted caller can opt in with `enable_owner_sessions(owner, project)` after private binding. Supply the designated non-root Linux username and a single project key from trusted configuration. Each value is 1–64 ASCII letters, digits, periods, underscores or hyphens. This is an isolated scope check ahead of Git provisioning. A browser cannot select another binding. Reconfiguring, disabling sessions or dropping the entry clears access.

| Request | Requirements | Successful result |
| --- | --- | --- |
| `POST /login` | Exact Origin, `X-AtomOS-User`, `application/octet-stream` and a canonical Content-Length for 1–512 password bytes without NUL | Fresh session cookie and a separate anti-forgery token in the body. Replaces the previous session. |
| `GET /session` | Current session cookie | Returns the current anti-forgery token on a new connection. No project contents or task actions. |
| `POST /logout` | Exact Origin, current cookie and matching `X-AtomOS-CSRF`, empty body | Invalidates the session and clears its cookie. |

All three require the configured Host and an exact `X-AtomOS-Project` header. Only the login accepts a body. Use same-origin requests. Never put credentials or tokens in URLs, logs or persistent browser storage. A malformed request may close without a reply. Authentication and scope failures return an empty 403. A lost login response requires a fresh login if no cookie was received. Check a lost logout result with the current session. No browser operation manages worker lifetime.

The helper source is separate from the Rust build. The fixed path is `/usr/libexec/atomos-entry-pam`. Run it without elevated privileges as the designated OS user. The dedicated `/etc/pam.d/atomos-entry` policy must be a regular root-owned file without group or other write access. Protect the executable and parent directories. Require both authentication and account checks, a single hidden password prompt and no user mapping. Never install the synthetic module. No policy or installation is supplied by the [isolated checks](resource-budget.md#https-entry-checks).

The [offline chat evaluation](offline-chat.md) has a separate build and scope. Its additional POST route is excluded from the following owner-page deployment. Do not add catalog permissions to a running login service.

### Owner page trial

Build `cargo build --locked --offline --release -p atomos-entry --features owner-entry` on Linux. The [launcher](../crates/atomos-entry/src/main.rs) requires an explicit mode, canonical origin, assigned socket address with port 443, numeric LAN prefix length and local non-root username. No argument defaults to an address or user. Use the following invocation only inside a controlled trial with the [activation requirements](#activation-requirements) reviewed.

```sh
"$ENTRY_BIN" --owner-page "$ORIGIN" "$LISTEN_ADDRESS" "$PREFIX" "$OWNER"
```

- Run as that OS owner under an independent supervisor. Grant only the privileged bind capability for HTTPS. Restrict network access to the designated LAN. Keep the home directory, provider store, SSH material and worker data outside the service namespace. Verify the specific PAM helper and policy described above. Never grant the entry direct shadow access.
- Supply a protected read-only working directory with three single-link, owner-only DER files, each at most 16 KiB. Use `leaf.der` for the server certificate, `key.der` for its matching private key and `anchor.der` for the independently verified trust anchor. The launcher provides no intermediate certificates. Verify the certificate from a separate client before entering credentials. Do not bypass browser warnings.
- Only the explicit owner-page mode serves `/`, `/owner.js`, `/owner.css` and `/atomos.svg`. The page uses the session protocol above with a fixed `entry` scope. The scope confers no project authority. No form values appear in URLs. The server keeps one session, which a subsequent login replaces.
- Check denied access before login, owner authentication, refresh, logout and denial with the revoked cookie. Check worker identity independently. Stop the trial process to revoke access, confirm port closure and verify worker continuity. Remove trial credentials and any trial trust independently. Replacing credentials requires stopping the entry and starting a newly verified process.

### Disposable service rehearsal

Run the [isolated process test](resource-budget.md#service-isolation-checks) before considering activation. It uses the sample worker command with a new private project and a separate test-only HTTPS process. The HTTPS peer uses a synthetic login, a new certificate and an ephemeral loopback port on each launch. All task operations go through the workspace command. No browser task route is implied.

1. Save a one-occurrence schedule, log out the only browser session and confirm the old cookie is denied. Stop the entry before the check becomes due.
2. Observe the task, verified receipt and completed schedule together in a read-only database transaction before reconnecting. The actor can finalize a schedule on a later tick than its task. Read the original occurrence by scope, generation and position without resubmission.
3. Restart the entry under supervision after a forced process exit. Require a fresh login, unchanged worker identity and the same result. Then force a separate worker exit after completion. Require automatic recovery with the same scope, one dispatch, zero model calls, the original receipt and the existing browser session.
4. Disable session intake by replacing the test entry with a readiness-only peer. Reject the session route, stop that peer and recheck the result. This exercises configuration rollback while retaining the current store. No older database is restored.

Last browser logout, last OS logout and reboot are separate observations. An optional last-login run samples login state before the due time and at completion. A user service may finish short work during the [user manager stop delay](https://man7.org/linux/man-pages/man5/logind.conf.5.html). Before activation also verify a task due beyond that delay under the intended independent system supervisor. Keep SSH recovery available. Do not enable lingering, change login policy or sign out other users to make a test pass.

### Activation requirements

1. Verify local name resolution, the intended LAN address, port ownership and a trusted certificate covering the canonical hostname. Use HTTPS on TCP 443 only. Provision trust independently. Never suppress certificate errors. Reject an unspecified address, wildcard exposure, plaintext downgrade, port substitution or a conflicting listener.
2. Use a supervised, least-privileged entry service separate from the worker. Give only the entry point permission to accept the HTTPS socket. Keep internal worker and provider channels private. Enforce the LAN allowlist for IPv4 and IPv6 before login. Disable unused address families. Test both on- and off-network access using isolated clients.
3. Validate the designated OS owner through a service-specific authentication policy. Preserve existing SSH and system login policies. Keep provider authorization separate. Enforce bounded login attempts, exact host and origin checks, anti-forgery protection on mutations, expiring secure sessions and project scope on streams and reads. Never save passwords. Test logout, session expiry and revoked access with an open stream.
4. If name, address, certificate or policy checks fail at boot or renewal, keep browser intake unavailable. Recheck safely when the address becomes available. Do not stop the worker or alter SSH to recover a listener. Confirm boot readiness independently of an interactive login.
5. Before activation, verify an accepted task with the browser closed, the last user signed out, the entry service restarted and the host rebooted in separate trials. Reconnect with a fresh login. Check the original task, occurrence and receipt with no new dispatch. Preserve independent inspection, cancellation and rollback over SSH.

## Workspace migration and rollback

Apply these proposed steps only after the matching readers, writers and recovery tests exist. Rehearse on disposable stores first.

1. Inventory the selected release, schema versions, owner and project IDs, repository identities, open work, task keys, receipts, grants, cancellations, schedule positions, usage holds and deletion records. Reserve space for a stopped backup, staged copy, journals and recovery. Stop new admissions and scheduling. Drain or checkpoint accepted work. Record ambiguous effects before stopping writers.
2. Export a consistent cut across stores. Retain an independent checksum and test restoration with a compatible reader. Keep secrets and pins separately protected. Never move a root-bound live graph to obtain a test copy.
3. Stage the upgrade without dispatch or external access. Keep existing unbound records available through the original command. Require explicit repository binding before workspace activation. Preserve existing identities and revisions. Never infer links from folder names or import prototype data, chat transcripts or credentials. Link authorized records to the new history by source reference. Rerunning a stage must not duplicate imports.
4. Compare counts, bindings, revisions, pending decisions, consumed approvals, hold totals, occurrence positions and deletion markers against the inventory. Activate the verified release and matching store generation as one recoverable selection with a single writer. Verify read-only access and independent SSH recovery before resuming intake. Do not admit missed runs in bulk.
5. Before any new writes, a failed candidate can return to the intact prior selection after confirming the original stores are unchanged. After new writes or a possible external effect, fence intake and retain both generations. Reconcile changes with a compatible recovery reader before enabling any writer. Do not replay effects, reopen spent decisions, drop holds, undo cancellations or expose forgotten records from a stale backup. If reconciliation fails, stay stopped for that scope and preserve evidence.

See [workspace release checks](workspace-release.md#release-checks) and [retention rules](storage-lifecycle.md#recovery-and-future-integration). Verify rollback after a staged failure and after a new write separately.

## Installed layout

Use a private, versioned release with a selected-current link and owner-local launchers. Keep task stores, graph, approval records and credentials outside the development checkout and execution workspace. Never seed fixtures into owner stores. A Git merge does not change installed software.

## Choose the command

| Purpose | Process lifetime | Private state |
| --- | --- | --- |
| [Project records](project-memory.md) | `atomos-project` exits after one request. No service is needed. | One stable owner-only root with a graph per project. |
| [Sample checks](ssh-workspace.md) | Supervise `atomos-workspace --serve` independently of SSH. Keep the reviewed `atomos-tools` binary beside it. | A dedicated sample workspace, task store, graph and private socket. |
| [Synthetic tests](worker-service.md) | `atomos-taskd` handles a fixed test recipe. | A separate synthetic store. |

Build the project command as in the [offline walkthrough](../README.md#try-it-offline). For persistent use, select a trusted release binary by absolute path and enter the approved private root before each invocation. A launcher must keep the root stable across release changes. Moving the graph to a new root can invalidate its binding. The optional [read adapter](instance-interaction.md#owner-setup) needs separate owner enrollment and a trusted control client. Protect its identity directory and client pin separately during upgrades. Never generate a new key as an installation side effect.

Before backing up a project, stop writers and preserve the complete directory and any journal. Test the recovery procedure with disposable data. A readable database alone does not establish that the command will accept the project binding. Never overwrite a live graph to test a restore. Investigate mismatches and reconcile newer revisions and deletions before recovery.

Use the [storage lifecycle policy](storage-lifecycle.md) when retiring development material. Keep private records, open journals and rollback copies outside temporary job directories. No automatic production cleanup is enabled.

## Recovery before specification writes

The opt-in [stable launcher](project-specifications.md#stable-launcher) keeps a private selection outside release directories. Its [logical recovery procedure](project-specifications.md#stopped-recovery) restores only a missing project under its original root. Use owner-reconciled backups and preserve interrupted stages for private review. After [owner decisions](conversation-review.md) are adopted, retain a review-aware rollback release. Disable mutations if only an older binary is available. Keep the decision command separate from the ordinary launcher.

The [project fixture](../scripts/test-project.py) stops each synthetic writer before copying. It checks refusal of an identical store under another root and recovery of unchanged bytes, scope, handoff and open work under the original private root. It does not cover a lost root, old snapshots after deletion, host replacement or production power loss. Preserve the existing root and owner binding. Do not copy databases into a replacement path or bypass checks.

Before enabling draft writes on an installation, test the launcher with a disposable selection and review the recovery procedure with the owner. Stop on missing bindings, conflicting revisions or unresolved deletions. Treat a new instance identifier or SSH key as a separate enrollment decision. Keep OpenSpec, its package tree, generated development instructions and draft examples out of service releases. No extra daemon or startup override is required.

## Development and release

1. Build in an isolated Linux checkout. Prepare locked dependencies and frozen Git references first. Run [affected checks](resource-budget.md#offline-checks) locally. Reserve manual Actions for isolated privileged tool qualification.
2. Record the reviewed tree, release hashes, tool policy and test results privately. Keep the previous working release available. Verify independent SSH access, free space and recovery before promotion.
3. Inspect [schedule status](ssh-workspace.md#scheduled-checks) and cancel future occurrences before changing releases. Retain the generation and reconcile accepted tasks. An older worker may ignore a pending schedule. Drain active work. Stop the affected writer cleanly. Back up consistent stores and their required journals with private permissions. Verify restoration on isolated copies. Never restore spent approvals or replace newer usage records.
4. After owner review, install a protected release, test with synthetic data and switch the release pointer. Check readiness and restart recovery. Do not change SSH, login or network policy as a side effect.
5. On failure, stop the new writer, retain evidence and roll back only to a compatible release. Reconcile interrupted work and preserve new receipts, deletions and unknown usage. Never replay an ambiguous effect or open a store with an incompatible binary.

## Synthetic worker supervision

[Worker operations](worker-service.md) describe the user-service template. Only the synthetic recipe is available through this supervisor. Initialization is explicit. Daemon mode ignores stdin EOF and quiesces on termination. Closing a foreground stdin session stops its process. Install no service from a test run.

## Scoped local work

The [local worker library](durable-local-tasks.md#authority-and-configuration) requires a protected tool, private workspace and separate store. Test scope and resource bounds in isolation. A new session should query the original task before resubmitting anything. A successful shell exit alone cannot establish a verified task outcome.
