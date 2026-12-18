# File and directory lifecycle

AtomOS should always be able to answer what created a directory, whether something still uses it and how to recover its contents. This policy applies to development and informs future runtime work. The implemented helper manages only participating development fixtures. No production sweeper, schedule or new registered command is included.

| Class | Keep | Retirement condition |
| --- | --- | --- |
| Persistent data | [Signing identity, client pins](instance-interaction.md#recovery-and-limits), stable instance and project roots, task and graph stores, journals, receipts, approvals and unsettled usage | Use the relevant owner-approved retention or recovery procedure. Never select by age or last access. |
| Release and recovery | [Selection, private graph exports and interrupted restore stages](project-specifications.md#stopped-recovery), active release, compatible rollback, protected launchers and verified backups | Review dependencies and restore evidence before explicit retirement. Never move a root-bound store as housekeeping. |
| [Draft exchange](draft-interchange.md) | Private base references and explicitly retained review copies. The command writes no exchange files. | Reconcile with the owner after an import, archive, withdrawal or deletion. Account separately for any shared copies and editor backups. |
| [Git project catalog](git-projects.md) | Owner catalog, journal, creation keys, staged directories, local origins, checkouts and optional [local history](project-history.md) with its guard, reader positions, receipts and optional [simulation records](project-provider.md) | Preserve both databases together. Reconcile later corrections and deletions before restoring. Preserve [assignments](project-execution.md), approvals, revocations, pending stages and [change drafts](project-changes.md) for reconciliation. Never assume a source withdrawal retracts published files. Never prune by age, adopt an unverified directory or delete an externally bound repository. |
| [Project schedules](project-schedules.md) | Plan generations, occurrence links, assignment events, cancellations and receipts in the private catalog | Stop the supervisor before backup. Preserve the guard and the complete history. Resolve newer effects before restoring. Never launch a copied active plan. |
| Proposed workspace | Private project history, search indexes, repository bindings, task checkpoints, decisions and migration manifests | Preserve while referenced. Reconcile deletion, usage and later effects before restoring or retiring a generation. Never place these files in a project checkout. |
| Development | One approved checkout and a shared build cache when practical | Check worktrees, changes, ignored files, stashes, processes and references. Preserve unique work. Prune only reproducible caches when idle. |
| Evidence | Commit and tree IDs, commands, outcomes, exceptions and measurements | Keep a compact private record. Verify any consolidation against original bytes before retiring redundant copies. Preserve sensitive records in their original controlled stores. |
| Scratch | Temporary fixtures, staging, downloaded tools and generated trial output | Allocate for one operation and release when it finishes. Review abandoned jobs separately. |
| Unknown | Unrecognized, inaccessible, shared or changing content | Leave in place. Never infer disposal permission from the directory name or age. |

## Working development helper

The [managed scratch module](../scripts/managed_scratch.py) is used by the [OpenSpec tests](../scripts/test-specification.py). Set a trusted local `TMPDIR` outside the checkout, releases, recovery and owner stores. Keep the same location across runs. A private parent is reused for the current OS user. Each job gets a random directory and a lock held for its lifetime. A short parent lock serializes allocation, inspection and cleanup. The 64-entry limit is an admission limit, not a disk quota. A busy parent can cause refusal. Use a bounded job and disk quota.

Use `with scratch() as path` for trusted synchronous tests. Close child processes before leaving the block. Normal return and exceptions remove only that newly allocated tree. Cleanup checks the directory identity, refuses nested mounts including bind mounts and uses descriptor-relative, symlink-resistant removal. Do not run untrusted or concurrent same-user writers in these directories. A failed check or interrupted cleanup can leave data for inspection.

```bash
python3 -I scripts/managed_scratch.py
python3 -I scripts/test-managed-scratch.py
```

The report prints counts only. `active` means a held lock. `leftover` and `stale` are unlocked candidates below or above the 24-hour directory modification threshold. `unknown` covers other names and unsafe entries. Directory modification time can miss changes below the top level. A crashed job may leave children alive. Age, a matching name or a free lock alone can never justify deletion. The reporter never deletes or adopts anything. It covers this single scratch root only.

## Recovery and future integration

On an interrupted job, check the owning operation, active processes and open files, references, mounts, unique changes and retained evidence before any manual retirement. Do not follow symlinks or thaw expired grants. A stopped synthetic restore in the same project root is distinct from migrating data. Follow [operations and recovery](linux-cli-deployment.md).

Follow the [workspace migration and rollback](linux-cli-deployment.md#workspace-migration-and-rollback) plan for future multi-store upgrades. Preserve the old selection until recovery is demonstrated. Unverified staging directories are held for inspection, even when the process has exited.

Before runtime adoption, define a durable allocation record, class, owner, purpose, immutable binding, size and expiry policy. Account for quotas, interruptions, backups, deletion and retention conflicts. Demonstrate refusal under substitution, pressure, crash and restart. A future cleanup proposal must identify its precise targets and authority. Never give a draft, generated checklist or model response permission to erase data.
