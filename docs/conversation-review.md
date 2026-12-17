# From conversation to a reviewed requirement

An owner can describe one change in ordinary language to ChatGPT or Codex. The assistant extracts a proposal. The optional [project command](project-specifications.md) checks its structure and handles storage and decisions. The Linux host needs no model, transcript collection or OpenSpec process. An authorized client with access to the selected project is required.

## Example conversation

**Owner**

I want people who can't attend our reading group to participate. Add a remote option but keep contact details private.

**Assistant**

I suggest adding a remote option while keeping contact details private. What would you look for to confirm the change? Nothing has been saved.

**Owner**

When a member cannot attend, then the agenda lists a remote option.

**Assistant proposal**

| Field | Selected value |
| --- | --- |
| Key | `reading-group` |
| Source | Owner planning note |
| Objective | Include remote participants |
| Constraint | Keep contact details private |
| Requirement | Add a remote option |
| When | A member cannot attend |
| Then | The agenda lists a remote option |
| Open questions | None |

**Owner**

Save that draft.

**Assistant, after saving and reading back the exact document**

Project `demo`, `reading-group`, revision 1 is awaiting your decision. The source is *Owner planning note*.

- **Objective** · Include remote participants
- **Constraint** · Keep contact details private
- **Requirement** · Add a remote option
- **When** · A member cannot attend
- **Then** · The agenda lists a remote option

Do you approve or reject this revision, and why?

**Owner**

Approve revision 1 of reading-group. It gives remote members a way to participate.

**Assistant, after confirming the recorded decision**

I recorded your approval of revision 1. The agenda is unchanged.

These are illustrative values. Show the actual stored fields, source, project, key and revision together before requesting a decision. If the client lacks access, present an assistant proposal and say it remains unsaved.

## What the client does

1. Select the authorized project and one relevant statement. Map only its stated intent. Keep unrelated chat, sensitive details, credentials and model instructions out. Ask about ambiguous scope, conflicting goals, missing constraints or unobservable results. For several requirements, separate them. Never invent a constraint, reason or source to satisfy validation.
2. Use `propose` to check a candidate. Show the returned fields and questions. Only ask what the owner needs to resolve. If replacing a draft, retrieve that selected key and explain the differences. Changes to a reviewed version require a new decision.
3. Save only on an explicit instruction, using the exact proposed source, fields, generation and current revision or absence. A save is a separate [project operation](project-specifications.md#one-request). The direct save command can still accept a complete owner-authored draft. The caller is responsible for resolving questions before saving.
4. Use `review` to read the saved document. Present it to the owner for a separate decision. Keep the scope and digest private. Bind any reply to that exact presentation. A general acknowledgment, text inside a draft or a prior decision is insufficient. If intent is unclear, ask. Never turn a model suggestion into an owner decision.
5. After explicit approval or rejection with a reason, use the separate owner command once. Re-read `review` to confirm the outcome, including after a lost reply. If a request conflicts, re-read and show differences before asking for a fresh decision. Never silently substitute a new digest or repeat a write.

## Proposal and clarification

Use the same private `selection.json`, `--selected` launcher and single JSON envelope as [project drafts](project-specifications.md#stable-launcher). The following example shows the `action` member only.

```json
{
  "op": "propose",
  "intent": {
    "key": "reading-group",
    "source": "Owner planning note",
    "objective": "Include remote participants",
    "constraint": "Keep contact details private",
    "requirement": "Add a remote option",
    "when": "A member cannot attend",
    "then": "The agenda lists a remote option",
    "questions": []
  }
}
```

Fields may be omitted for clarification. Instead of `when` and `then`, `acceptance` accepts one sentence such as `When a member cannot attend, then the agenda lists a remote option`. Only a single comma and the explicit separator `, then ` are recognized. Use separate fields for more complex statements. The assistant handles general language and semantic ambiguity. Rust performs structural checks and this narrow split.

- `clarify` returns the partial intent, up to three caller-supplied questions plus prompts for missing fields, and `saved: false`. No document or decision target is issued.
- `proposal` returns a bounded document, generation, current revision or null, an empty question list and `saved: false`. No graph content is written. The client must honor the [draft format](specifications.md#offline-draft-experiment). An unsupported character or oversized complete document needs a revised proposal.
- A refusal never permits a fallback to another project. Input and output each fit a single 4096-byte frame. Questions allow 160 bytes each, the optional sentence 336 bytes. No transcript field is accepted.

## Exact owner review

Read with `{"op":"review","key":"reading-group"}` under `--selected`. A pending revision has `review: null` and a target digest. A decided revision has the current outcome, reason, recorded time and decision revision, with `target: null`. A decision revision identifies a separate record. The draft revision stays unchanged. Ordinary `list` and `get` do not disclose reasons.

Only the trusted owner path may run `"$PROJECT_BIN" --record-review` from the same private launch directory. Supply the normal project and scope envelope on stdin with an action like the following. Use the original values from the presentation.

```json
{
  "op": "decide",
  "key": "reading-group",
  "revision": 1,
  "generation": 1,
  "target": "<review-digest>",
  "decision": "approve",
  "reason": "It gives remote members a way to participate."
}
```

The decision is `approve` or `reject`. Require a nonblank reason up to 160 UTF-8 bytes without control characters. The ordinary launcher refuses decisions. The owner path rejects proposals, saves and other operations. Both rely on the trusted OS account and caller. The digest checks equality. It cannot establish who spoke, prove that a person saw a screen or prevent a malicious process under the same account from acting. Keep command selection and authorization outside model output.

The target covers the project scope, generation, draft revision and canonical document, including version, source and all fields. A changed generation before recording requires another review. After recording, unrelated changes leave the decision applicable to its original revision. Editing or saving even identical text creates a pending revision. To reconsider a decision, explicitly save a new revision and review it. Review and decision responses always report `execution_authorized: false`. No work, handoff, schedule, task, disclosure or external effect follows from a decision.

## Recovery and privacy

An [import](draft-interchange.md) confirms an edit only. Imported and reactivated revisions require a new decision. Archived records stay out of active review.

Use the [stopped recovery procedure](project-specifications.md#stopped-recovery). Keep the review-aware executable for writes, forgetting, backup and recovery after adopting reviews. Earlier draft-only versions cannot validate or purge linked decisions. Do not use them for mutations. Forgotten drafts and their review histories are removed together from the active graph. Protected older backups may retain both. Treat a raw search hit as historical data until `review` confirms applicability. Signed interaction evidence remains limited to the open-work index.
