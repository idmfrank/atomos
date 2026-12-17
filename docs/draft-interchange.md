# Exchange a selected draft with OpenSpec

Use this workflow to edit one existing private requirement as an OpenSpec main specification. AtomOS compares the returned Markdown with the exact exported revision and today's draft. The project graph remains authoritative. Nothing is sent, written to an exchange directory or imported automatically.

For example, an organizer edits the meeting objective locally while a reviewer changes the requirement from *offer a remote reading option* to *organize a remote reading option*. A restricted preview keeps the local objective private and shows the new requirement. If both change the requirement differently, the preview names the conflict and provides no way to apply it until the owner resolves it.

## Choose the projection

Start with the [selected project launcher](project-specifications.md#stable-launcher) and the `project-specs` feature. Verify the intended root, project and scope independently. Use `list` and `get` to review the current record. Obtain specific authorization for the fields to disclose.

| Required profile | Markdown content |
| --- | --- |
| `restricted` | The key, requirement and WHEN/THEN scenario. The objective and constraint are replaced by `Withheld by owner.` |
| `full` | Also includes the objective and constraint. Use only with permission for both. |

Neither profile puts the private source, scope, revision, decision, proof or work links in Markdown. Even a restricted requirement can contain sensitive prose. Read the output and confirm the intended recipient and destination separately before sharing.

With `atomos-project --selected`, send one object on standard input and close the stream. Replace placeholders with the verified private values.

```json
{
  "project": "demo",
  "scope": "<confirmed-scope>",
  "action": {
    "op": "export_spec",
    "key": "reading-group",
    "revision": 1,
    "profile": "restricted"
  }
}
```

Keep the returned object privately with the revision actually shared. It contains `key`, `revision`, `base_revision`, `base_digest`, `profile` and `markdown`. Only the decoded `markdown` string is intended for exchange. Preserve the final line feed. The digest binds the stored document, project scope, revision and profile. It proves neither authorship nor consent.

## Compare returned text

1. Reopen the original project. Fetch the latest revision and review any changes to the private source or hidden fields. If the original base reference is lost, stop and obtain a new export. Never take private metadata from the incoming document.
2. Copy the original result into `action.input`. Replace only `markdown` with the returned text and `revision` with the current local revision. Retain the original key, profile, base revision and base digest. Use the same project envelope with this action and `--selected`.

```json
{
  "op": "preview_import",
  "input": {
    "key": "reading-group",
    "revision": 2,
    "base_revision": 1,
    "base_digest": "<privately retained digest>",
    "profile": "restricted",
    "markdown": "<complete returned Markdown as one JSON string>"
  }
}
```

The parser accepts only the [single-requirement layout](../crates/atomos-spec/fixtures/expected.md) that it can recreate exactly. Edit the plain-text slots in place. Keep all repeated key labels, heading levels, spacing, LF line endings, placeholders and the final newline. Extra sections, deltas, renamed keys, embedded markup and unsupported prose are refused. No imported repository, plugin, path or instructions are loaded. New requirements use the existing [proposal workflow](conversation-review.md).

The preview is read-only. It reports local and incoming changes to the projected fields. The condition and expected observation form one criterion. Disjoint changes combine. Identical edits agree. Private fields outside the profile always keep their current local values.

| State | Owner action |
| --- | --- |
| `unchanged` | No write. The result already matches the local draft. |
| `conflict` | Inspect the named fields against the base. Agree on intended wording with the owner. Start a fresh comparison against the current export for a deliberate replacement. |
| `ready` | Review the combined Markdown, current private record and scope. A target identifies this specific proposed change. |

## Apply a reviewed change

Only after explicit owner confirmation, use `atomos-project --apply-import` with the same project and scope. The action is `apply_import`. Pass the **same original preview input**, the returned `generation` and `target`. Never substitute the combined output for the input. For a trusted client the sequence is

```python
candidate = selected({"op": "preview_import", "input": incoming})
if candidate["state"] == "ready" and owner_confirmed(incoming, candidate):
    apply_import({
        "op": "apply_import",
        "input": incoming,
        "generation": candidate["generation"],
        "target": candidate["target"],
    })
```

The functions above represent private client operations. The caller handles consent. The command rechecks the selected store, exact basis, incoming text and merged document before a revision-checked write. A conflict, changed input or stale generation requires a fresh review. If the reply is lost, inspect the current draft before any further action.

A saved change retains the current local source and creates a pending revision. Review the source separately if the editor needs attribution. Prior decisions, handoffs, work links and receipt relationships stay on the earlier revision. Approval and task authority are independent.

## Archive, reactivate and forget

Use `--selected` with `archive` or `reactivate`, the current `generation`, `key` and exact `revision` only on owner instruction. Both create a new revision. Archived drafts remain in the private graph and count toward capacity. Use `archived` to list them and `get` to inspect one. An archived record cannot be edited, reviewed, selected for a briefing or exchanged. Reactivation requires fresh review and a new export.

Use `forget` only for intended deletion. It removes the draft and associated review history, including archived revisions. Other numeric references become stale and require separate withdrawal. Old copies, editor files and backups require separate reconciliation. Follow the [storage policy](storage-lifecycle.md). A base must be on the same active history within 32 prior revisions. Crossing an archive, forgetting and reusing a key, or choosing a foreign base is refused. After recovery, discard cached targets and reconcile deletions before starting a new exchange.
