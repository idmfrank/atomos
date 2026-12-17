# Check one acceptance criterion

The sample worker finished its check. It found nine records where twelve were expected. Whether that observation meets a criterion depends on what the owner asked to verify.

| Exact `when` | Exact `then` | Outcome for this receipt |
| --- | --- | --- |
| the sample export is checked | the sample export contains 12 records | `unmet` |
| the sample export is checked | the sample export is flagged as failed | `met` |

These are the only supported pairs. Case and punctuation matter. A different condition or expected observation is refused. Never rewrite an owner's criterion just to obtain a match. Review the whole draft and confirm relevance separately. The check establishes only the specified observation about one historical sample. It cannot establish whether an arbitrary requirement is satisfied today.

## Choose the two sources

Use the optional [project launcher](project-specifications.md#stable-launcher) with `project-specs` and a separately trusted [sample worker](ssh-workspace.md) supporting `report_proof`. No new worker or submission is required for a saved receipt. A project and workspace are different stores, each with its own scope.

1. Independently check both installations, the owner, the selected project, the private workspace directory and its scope. The owner must authorize the association. Use only an existing private submission key for a completed direct or procedure check. Never derive it from a draft. Retain the scope and original key privately for later verification.
2. In the private launcher directory beside `selection.json`, the owner configures a regular, single-link `evidence.json` with mode `0600`, at most 1024 bytes. Use this shape with real local values. The workspace root must be an absolute canonical private directory owned by the same user, separate from the project root.

```json
{"project_scope":"<selected-project-scope>","workspace_scope":"<workspace-scope>","root":"<absolute-workspace-directory>"}
```

3. Check the exact draft, source, revision, criterion and intended receipt with the owner. A saved [work link](specification-work-links.md) establishes no evidence. A [review decision](conversation-review.md) remains separate. Read `evidence_links` through `--selected` to check generation and existing records.

## Link a receipt

Only on explicit instruction, send one JSON object on standard input to `atomos-project --evidence` from the launcher directory. In this example the draft is revision 1 and the project generation is 1.

```json
{
  "project": "demo",
  "scope": "<selected-project-scope>",
  "action": {
    "op": "link_evidence",
    "generation": 1,
    "key": "count",
    "revision": 1,
    "workspace": "<workspace-scope>",
    "task_key": "<original-32-lowercase-hex-key>"
  }
}
```

The command checks the selected binding, generation, exact draft and supported criterion. It asks the configured local worker for the existing receipt. The worker rechecks the admitted action, verified state and saved output. The client cannot supply an outcome, receipt, executable path or policy. An unavailable proof prevents a link. A successful count check in this example returns

```json
{"revision":2,"draft":1,"verification":"verified","outcome":"unmet"}
```

Here `revision` identifies the evidence link. A draft can have several observations. The same scoped receipt cannot be linked twice to the same draft revision. Do not treat an observation as approval, a work transition or evidence for the rest of the specification.

## Recheck without running the task

Keep the project and scope envelope. Pass this action to `--evidence` with the original private source and the **link** revision.

```json
{"op":"check_evidence","revision":2,"workspace":"<workspace-scope>","task_key":"<original-32-lowercase-hex-key>"}
```

| Verification | What a session may report |
| --- | --- |
| `verified` | The worker confirmed the same source, task, verifier, completion and receipt binding. Report `met` or `unmet` for this criterion only. |
| `unknown` | The trusted source could not confirm the saved proof. The outcome is null. Investigate privately, even if the visible report looks identical. |
| `stale` | The draft revision is gone or replaced. The outcome is null. Check the current draft separately. |

A wrong key, wrong scope, malformed record or refused request establishes no outcome. A fresh verification checks the original receipt without repeating its effect. A later correction to an assessment does not rewrite the receipt. Never automatically submit, replace, approve or close anything.

## Inspect, withdraw and recover offline

Use the same project envelope with `atomos-project --selected` for these actions. Neither contacts the worker.

- `{"op":"evidence_links"}` returns generation, `saved` link and draft revisions, and `stale` link revisions. It reports no outcomes. Reconcile this list after a lost reply before another write.
- `{"op":"unlink_evidence","generation":2,"revision":2}` removes only that link at the current generation, on explicit owner instruction. The draft, reviews, work and worker receipt survive. Removing or changing a draft leaves stale evidence until separately withdrawn.

Use a release that understands evidence for [stopped recovery](project-specifications.md#stopped-recovery). A project backup contains private observations and bindings. It excludes the worker store, the separate pin and the submission key. Reconcile changes and deletions since the backup, verify the pin and retrieve the original key independently before rechecking. A restored link alone cannot confirm a current result.
