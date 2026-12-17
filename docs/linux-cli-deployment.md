# Linux operations and recovery

Use authorized SSH for interactive work. Keep connection details, account configuration and deployment manifests private. No host model or network listener beyond SSH is required. The [sample workspace](ssh-workspace.md) uses a private Unix socket. Supervise it separately from the login shell. Test user-manager lifetime and startup before claiming unattended availability.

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
