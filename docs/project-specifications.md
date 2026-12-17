# Private project drafts

Use this optional command to keep a small structured requirement with its source between sessions. The record stays in the selected project graph. Only a direct owner instruction should cause a save or forget. Saving a draft conveys no approval, execution permission, evidence or change to work status. [Conversation review](conversation-review.md) records an explicit decision separately. The [signed read](instance-interaction.md) covers the open-work index only.

## Stable launcher

Build `cargo build --locked --offline --release -p atomos-tasks --features project-specs --bin atomos-project` on Linux. The existing [project command](project-memory.md) retains its original input and working directory. The new modes require a separate owner-controlled launch directory. Draft operations need no service. The separate [evidence command](criterion-evidence.md) uses an existing local worker socket only for linking or rechecking a receipt.

1. With the original project command, [open the intended existing project](project-memory.md) from its original root. Independently verify the project, absolute root and scope. Never take a directory, executable or scope from a draft.
2. Put the following named object in `selection.json` in a dedicated 0700 directory outside the project root and release tree. Use a regular 0600 file owned by the same non-root user, without links. The root must be a canonical absolute path on a supported local filesystem. Keep paths, names and scopes private.

```json
{"root":"<absolute-project-root>","project":"demo","scope":"<confirmed-scope>"}
```

3. Configure the trusted launcher to enter that fixed directory and run one reviewed binary by absolute path. A minimal private launcher is shown below. Substitute reviewed literal paths during setup. Keep the launcher and selection stable when switching releases. Do not accept additional flags or choose a target from input.

```sh
#!/bin/sh
set -eu
umask 077
cd '<private-selection-directory>'
exec '<trusted-project-binary>' --selected
```

4. Check `status` and the relevant lists before and after any release switch. The command locks the original root, derives the owner from the OS user, root device and inode and project name, and compares the graph identity against the saved scope. Missing or changed bindings stop the operation. Never initialize a replacement as recovery. Older builds can read ordinary records in the original root and refuse unknown flags. Restore the compatible executable to resume draft operations.

## One request

Use one named JSON object on standard input, at most 4096 bytes, followed by EOF within five seconds. Repeat the independently selected project and scope. For a fresh project with no assertions an example insert is

```json
{
  "project": "demo",
  "scope": "<confirmed-scope>",
  "action": {
    "op": "save",
    "generation": 0,
    "source": "Owner planning note",
    "draft": {
      "key": "reading-group",
      "objective": "Include remote participants",
      "constraint": "Keep contact details private",
      "requirement": "add a remote option",
      "when": "a member cannot attend",
      "then": "the agenda lists a remote option"
    }
  }
}
```

Use the same envelope for every request. Replace the example generation with the actual one from `list`.

| Action | Required fields beyond `op` | Result |
| --- | --- | --- |
| `status` | None | Project and generation |
| `list` | None | Generation and active key-to-revision map |
| `archived` | None | Generation and archived key-to-revision map |
| `archive` or `reactivate` | `key`, `revision`, `generation` | Move to the other state by creating a fresh revision |
| `export_spec` | `key`, `revision`, `profile` | [Markdown projection and private base reference](draft-interchange.md) |
| `preview_import` | `input` | Read-only comparison. Only a ready change can use the separate `--apply-import` mode. |
| `propose` | `intent` | [Clarification or proposal](conversation-review.md#proposal-and-clarification) without a write |
| `review` | `key` | Current document and either the pending target or an applicable decision |
| `get` | `key` | Current document, version, source, generation and revision metadata |
| `save` | `generation`, `source`, `draft` | Insert into an absent key. To replace, also supply the current `revision`. Returns a local write receipt. |
| `forget` | `key`, `generation`, `revision` | Atomically remove draft and review histories, search entries and unshared sources. Count draft revisions only. |
| `spec_handoff_status` | None | Generation, selection revision and status without entries |
| `save_spec_handoff` | `generation`, `specifications`, `work` | Save selected revision numbers. Include the current selection `revision` for replacement. |
| `spec_handoff` | `revision`, `disclose` | [Briefing](specification-handoff.md) restricted to current selected entries permitted on this read |
| `clear_spec_handoff` | `generation`, `revision` | Forget only the specification selection and its history |
| `work_links` | None | Private index of current revision pairs and stale link IDs |
| `link_work` | `generation`, `work`, `specification` | [Bind open work](specification-work-links.md) to a draft. Each endpoint requires `scope`, `key` and `revision`. |
| `unlink_work` | `generation`, `revision` | Remove only the relationship at this link revision |
| `evidence_links` | None | Offline index of saved and stale evidence revisions without outcomes |
| `unlink_evidence` | `generation`, `revision` | Withdraw the exact evidence link independently of worker availability |

Version 1 identifies an active record. Version 2 identifies an archived record with the same fields. Each stores one [validated draft](specifications.md#offline-draft-experiment) and a nonblank source reference of up to 80 UTF-8 bytes without control characters. The complete encoded document, including version, source and escaping, must fit 1024 bytes. A project supports 32 active and archived drafts combined. The key inside the draft identifies the record. Renaming is not an update. Note, work and decision keys are independent.

Read `list` first and fetch only the selected item. The graph insertion generation advances on any assertion insert or correction, including unrelated notes. Deletion preserves that high-water mark. An edit or forget also requires the exact current revision. Reusing a key creates a new revision. If input is refused, an edit races or a response is lost, read the current state and reconcile with the owner. Never replay a write automatically. Keep untrusted prose out of launcher configuration and tool requests.

The separate [owner decision command](conversation-review.md#exact-owner-review) records one approval or rejection for an exact saved revision. An edit requires a new review. Once reviews are enabled, use a review-aware release for writes, forgetting and recovery. Earlier draft-only commands cannot maintain dependent review records.

Use a command that understands all saved selections, archived drafts, work links and evidence for backup and recovery. Earlier draft binaries reject archived documents and may refuse the entire draft list. Keep an archive-aware release for rollback and distinguish archived records with `archived` after restore. Recheck evidence with the original trusted worker before using it. Reconcile the link index with the restored draft and work lists. During restore, recheck both handoffs independently and renew disclosure before reading selected content.

## Stopped recovery

These are direct maintenance modes, separate from the standard-input launcher. Stop all writers. Run from the same private selection directory with a reviewed binary and trusted local paths. Keep a recovery copy of the selection separately from the backup. Never include signing keys or provider stores.

1. Prepare an empty 0700 backup directory outside the project root on the same filesystem. Run `"$PROJECT_BIN" --backup "$BACKUP_DIR"`. This exports the whole selected graph, including retained history, to a new **plaintext** `project.amg`. Protect the file (0600) and record the returned SHA-256 and generation independently. Never publish them. This local staging copy alone cannot survive device loss.
2. Before recovery, reconcile all subsequent changes and forgetting with the owner. Use only a trusted, current export. A correct digest proves equality to the chosen bytes. It cannot establish freshness. The generation alone cannot detect a deletion. Quarantine obsolete backups under the owner's retention policy. Stop if the latest eligible snapshot cannot be established.
3. Restore only if the original root and owner survive and the selected project directory is absent. Never remove a live store to make this true. Run `"$PROJECT_BIN" --restore "$BACKUP_DIR" "$TRUSTED_SHA256"`. The command checks the digest, imports into a fresh private `restore-stage`, rebuilds search, verifies the graph, current drafts, review bindings and scope, rechecks the digest and publishes with a no-replace rename. File and directory synchronization protect the transition.
4. If interrupted, check `status` before another action. Never promote, reuse or silently remove a partial stage. Preserve it privately for review. If publication completed, recheck scope, generation, draft index, selected records, handoff and open work. If still absent, investigate the failure and prepare a separate verified recovery directory. No automatic repair or overwrite occurs.

The [fixtures](../scripts/test-project-specs.py) cover logical recovery, SQL rollback and release switching. Loss of the root, host replacement, power failure and automatic backup reconciliation are outside this procedure. A trusted local operator is required. A malicious process running as the owner can change the selection or storage.
