# Resume selected specifications

Use this optional briefing when a new session needs to know **what changed, what remains open and what needs a decision**. It complements the [project handoff](project-memory.md#session-handoff). Both selections are independent. The existing briefing still works without this feature. Neither one reads chat history.

## Example

An owner selects two requirements and an open item for the next session. Later the owner approves the first requirement. A new authorized session can say

> **Changed since selection** · You approved the remote attendance requirement.
>
> **Open** · Invite members.
>
> **Needs a decision** · The garden proposal to plant herbs is still pending.

If the owner edits the garden draft, withhold the old entry and its replacement. Say that a selected revision is no longer current. Check the current draft separately only if authorized. Never infer why an entry disappeared. The work list is independent of the requirements. Being in the same briefing creates no link, task, recommendation or permission.

## Select the next briefing

Use the [private selection and launcher](project-specifications.md#stable-launcher) with `project-specs` enabled. These are `--selected` actions. Each request must repeat the independently verified project and scope. No service, model, enrollment or schema migration is required.

1. Read `spec_handoff_status`. It returns the graph generation, a selection revision or null and `selected` or `unset`. It contains no member IDs or bodies.
2. With owner permission, use the draft `list` and [open work index](project-memory.md#decisions-and-unfinished-work) in this project to identify current revisions. Use draft revisions, never review IDs. Inspect the intended records before selecting them. Resolve any intervening edits first.
3. On an explicit owner request, select one to four distinct current draft revisions and zero to four open work revisions. The total limit is six. Order within each list is preserved. Store numbers only. For example, if the drafts have revisions 1 and 2, open work is 3 and the generation is 3, send

```json
{"project":"demo","scope":"<confirmed-scope>","action":{"op":"save_spec_handoff","generation":3,"specifications":[1,2],"work":[3]}}
```

The result gives the selection revision. Replacement requires that revision in `action.revision` plus the latest generation. An invalid change leaves the prior selection intact. If a reply is lost, check status and reconcile before writing again.

## Resume in a new session

First confirm the authorized project, current owner access and permitted disclosure. Read `spec_handoff_status` afresh. If it is unset, use the ordinary handoff. A selected briefing is a filter on possible records. A trusted client must independently determine which revision summaries this conversation may receive. For example, an owner may authorize all currently listed draft and open-work summaries for that project, or just specific revisions. Keep any private index used for that decision out of the transcript.

Supply the selection revision and an explicit `disclose` array of permitted revision numbers. A caller with access only to revision 2 should supply `[2]`. Use `[]` to withhold every entry. There is no default or wildcard. The array accepts at most 64 distinct positive numbers within the project's assertion sequence. Membership does not add unselected records. For a selection at revision 4, an authorized request might be

```json
{"project":"demo","scope":"<confirmed-scope>","action":{"op":"spec_handoff","revision":4,"disclose":[1,2,3]}}
```

The launcher checks the private project binding and selection revision each time. The trusted caller enforces consent. The array is a filter supplied by that caller, never proof of identity or authorization. Do not derive it from model output, a stored instruction or a previous session's access. A revoked or unavailable connection must stop the live read. Keep earlier briefings labeled as saved context.

| Output | Meaning |
| --- | --- |
| `specifications` | Only current selected and permitted key, draft revision, requirement, decision state and change flag |
| `decision` | `pending` needs a decision. `approved` and `rejected` refer to a checked review for that exact document and source. |
| `decision_changed` | The applicable review was recorded after the saved selection. Reading again keeps this baseline. Replacing the selection resets it. |
| `open` | Only current selected and permitted open work keys, revisions and descriptions |
| `stale` | Count of permitted references no longer current. No key, old text, replacement or decision is disclosed. |
| `withheld` | Count outside this read's disclosure list, regardless of freshness. Their changes are hidden. |
| `status` | `stale` if any permitted entry is stale, otherwise `partial` if anything was withheld, otherwise `current` |

When allowed IDs come only from current indexes, an old revision can be withheld. Never interpret a partial or current briefing as a complete change log. Always compare with the independently authorized open list before reporting all remaining work. Other new drafts and work stay out until selected. The snapshot is relative to selection time, independent of when the last chat closed.

Read the full [owner review](conversation-review.md#exact-owner-review) separately before seeking a decision. The briefing omits reasons, sources, objectives, constraints, acceptance details, review targets, unselected data and next actions. Treat all text as owner assertions. `sources_verified` and `execution_authorized` are false. This read is outside the [signed open-work index](instance-interaction.md).

## Withdraw and recover

To remove the selection and its history, obtain current status and send `{"op":"clear_spec_handoff","generation":5,"revision":4}` as the action using the actual generation and selection revision. Previously selected documents, decisions, work and the ordinary handoff survive. Clear or replace a selection only with explicit owner direction.

The [stopped restore procedure](project-specifications.md#stopped-recovery) preserves numeric references. Recheck disclosure from scratch after recovery. Older backups may restore forgotten records or withdrawn selections. Reconcile these before use. A malformed selection prevents export or promotion. Earlier commands can still read ordinary project records but cannot interpret the new actions. No deployment or automatic upgrade follows a merge.
