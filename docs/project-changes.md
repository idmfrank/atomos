# From a project message to an OpenSpec change

An owner asks for a remote attendance option. A trusted client clarifies what the agenda should show and presents a small engineering draft. The owner saves it against one message revision in the [project conversation](project-history.md). The owner can then review the proposed files, decide whether the requirement is right and separately authorize writing those files into the bound checkout.

This optional local command supports **one new capability with one requirement and one WHEN/THEN scenario per change**. Use a disposable project. The client supplies the structured draft. There is no language model, transcript import or general Markdown parser. The optional [workspace controls](workspace-work.md) expose a restricted subset through the signed-in project. The [selected graph draft](project-specifications.md) and its [interchange command](draft-interchange.md) remain independent.

## Set up

Use the [change test build](resource-budget.md#project-change-checks) and the [catalog instructions](git-projects.md). Use a fresh owner-only directory and a conventional checkout on the same supported local filesystem. Stop other writers. Create or bind the project, enable history and back up the stopped catalog and repositories under the [recovery rules](project-history.md#recovery). Run each JSON request separately in the catalog directory on stdin through EOF.

Send `{"op":"enable_changes"}` to add private draft storage. This leaves existing project IDs and history intact. Repeating enable preserves decisions. The schema moves from 1 to 3, or from 2 to 4 if replay was enabled. Schema 3 needs the change feature. Schema 4 needs both features regardless of activation order. Only use compatible builds afterward. The optional [execution upgrade](project-execution.md) lets the owner assign the reviewed publication to a separate worker instead of writing it directly.

## Save the owner's intent

Start with a current owner message, for example “Make the reading group accessible to people who cannot attend in person.” Ask about missing constraints or acceptance criteria. Show the owner the exact draft and source before saving. Use the original message cursor and its current revision. A simulated suggestion, activity event or withdrawn body cannot be the source.

Replace PROJECT and PROJECT:2 with the verified ID and cursor. Choose a private random 16-byte change identifier in lowercase hexadecimal. Keep it across draft edits and reconnects. It differs from the engineering key that will appear in filenames.

```json
{
  "op": "change",
  "id": "PROJECT",
  "change": "11111111111111111111111111111111",
  "action": {
    "kind": "save",
    "expected": 0,
    "source": "PROJECT:2",
    "source_revision": 1,
    "draft": {
      "key": "reading-group",
      "objective": "Make the next meeting accessible.",
      "constraint": "Keep all contact details private.",
      "requirement": "offer a remote reading option.",
      "when": "a member cannot attend in person",
      "then": "the agenda lists a remote option."
    }
  }
}
```

Use the same outer request and change only its action below. Save with `expected: 0` for creation. On revision, provide the current draft revision in `expected` and all fields again. Each save replaces the prior draft and clears any decision. A lost reply calls for `get` before any further write. History links each transition to the source and draft revision.

## Review and publish locally

| Action object | What to check |
| --- | --- |
| `{"kind":"get"}` | Read the private record. Check project, source, both revisions, intent and state. |
| `{"kind":"review"}` | Inspect the current Git reference, base commit, directory and exact contents of four files. A new checkout needs its first commit except for the explicitly enabled initial-branch case in [workspace work](workspace-work.md). |
| `{"kind":"decide","target":"REVIEW_TARGET","approve":true}` | Record the owner's explicit decision against the displayed target. Use false to reject. This creates no checkout files. |
| `{"kind":"review"}` | Confirm the same revision and base. Only a current approval or matching pending write returns a publication value. |
| `{"kind":"publish","publication":"PUBLICATION_VALUE"}` | After separate authorization for this exact disclosure, install the four files into the bound checkout. |
| `{"kind":"verify"}` | Reopen the bound project, check directory identity and compare every file. Inspect the original base, current commit and task file link. |

The example creates `openspec/changes/add-reading-group/` with `proposal.md`, `design.md`, `tasks.md` and `specs/reading-group/spec.md`. Only the engineering key, requirement and scenario enter the fixed templates. The objective, constraint, source text, private identifiers, decisions and accounting stay outside the checkout. Read all projected prose for sensitive details before disclosure. Field selection cannot detect every secret. Never place private content in an engineering field.

The [renderer](../crates/atomos-tasks/src/bin/atomos-projects/artifacts.rs) implements a fixed subset of the pinned OpenSpec 2.4.1 format. The [fixture](../scripts/test-project-changes.py) independently checks the generated change with strict validation and artifact status. Runtime verification checks the exact local files. It does not execute a validator supplied by a project, claim a Git commit contains those files or verify task outcomes. A successful result reports `files_match` and `tasks_verified: false`. Staging in Git, committing, pushing, merging, executing tasks and changing main specifications are outside this operation.

## Conflicts and recovery

- A changed source, private revision, branch, base commit or destination blocks reuse. Review the conflict. For a changed base or rejected draft, save a new revision and review it from the start. Corrections and forgetting withdraw dependent drafts and clear their private bodies. They do not retract previously disclosed files. Use a separate authorized remediation for those copies.
- The command accepts only a new change directory and a new capability. It checks existing paths, the index and committed entries. Unexpected links or altered files fail closed. Keep other writers stopped during publication. A directory lock coordinates catalog clients only.
- The [change record](../crates/atomos-tasks/src/bin/atomos-projects/changes.rs) records pending intent before preparing files in the private catalog. A no-replace rename installs the complete directory. Keep any pending stage with the catalog. After a lost reply inspect `get`. If published, use `verify`. If pending, check `review` against the already authorized action before repeating that same publication. Recovery checks the original directory identity and exact bytes even if the move already finished.
- Preserve an unrecognized stage, a partial preparation without a saved identity, an altered destination or an unresolved base conflict for manual reconciliation. Do not delete, adopt or overwrite it. Keep the catalog and guard together. Reconcile later writes and withdrawals independently before restoring either.
