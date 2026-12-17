# Link open work to a requirement

A work link records the owner's intent that a particular piece of work addresses a requirement. For example, the owner might ask *Link “Invite members” to the remote attendance requirement.* The relationship answers “What work is planned for this version?” It says nothing about whether the owner approved the requirement, a task ran or the group can actually join remotely.

## Create a link

Use the [selected project command](project-specifications.md#stable-launcher) with `project-specs` enabled. Only a trusted client with permission to inspect both records and the private relationship index should perform this workflow.

1. Reopen the intended project and verify the root and scope. Inspect the [open work list](project-memory.md#decisions-and-unfinished-work) and the draft `list`. Resolve the owner's words to the current keys and revisions. If the description is ambiguous, ask which records to use.
2. Read each selected record. Keep its own verified scope with it. Never copy the destination scope onto records fetched elsewhere. Check the intended versions with the owner. A link can describe planned work even for a pending or rejected requirement. Consult [review](conversation-review.md#exact-owner-review) separately for that decision.
3. Read `work_links` to check existing pairs and the current generation. If a record has changed, reconcile before writing. Only an explicit owner instruction authorizes creating a link. Sharing a key, a topic or a [briefing](specification-handoff.md) creates none.

Suppose the requirement has revision 1 and the open work item has revision 2. At generation 2, the complete `--selected` request would look like this. Replace the placeholders with the independently confirmed values.

```json
{
  "project": "demo",
  "scope": "<confirmed-scope>",
  "action": {
    "op": "link_work",
    "generation": 2,
    "work": {"scope": "<work-scope>", "key": "invite", "revision": 2},
    "specification": {"scope": "<draft-scope>", "key": "reading-group", "revision": 1}
  }
}
```

All three scopes must match the selected store. The write returns a link revision, here `{"revision":3}`. Each pair is unique. Several work items may support one draft, and one item can address several drafts. The project holds up to 32 links including stale ones.

[Criterion evidence](criterion-evidence.md) is independent. It can check a supported observation without changing this link or the work state.

## Inspect current and stale links

In the same envelope, send `{"op":"work_links"}` as the action. In the example the result is

```json
{"generation":3,"current":[{"revision":3,"work":2,"specification":1}],"stale":[]}
```

The trusted client matches revision numbers privately against the current open work and draft indexes. Share only the entries authorized for this conversation. For a complete list of unfinished work, check the open list separately. The index omits keys, descriptions, reasons and sources. It carries no signed instance attribution.

A review decision on the unchanged draft leaves the link current. Editing either record, closing work or forgetting either record makes the link stale. Reopening work or reusing a key never revives it. If the owner edits the requirement at generation 3, the next read returns

```json
{"generation":4,"current":[],"stale":[3]}
```

Only the stale link's own revision remains visible. Never infer the cause or substitute a newer record. Confirm the new pair separately if the owner wants to link it.

## Remove and recover

On explicit owner instruction, use `{"op":"unlink_work","generation":4,"revision":3}` with the actual generation and **link revision** from the index. This removes just that relationship, current or stale, and frees its slot. It leaves the endpoint records, reviews, handoffs and other links intact. Forgetting does not advance the assertion sequence. Always reread the index after a refusal or lost reply before proposing another write.

Follow [stopped recovery](project-specifications.md#stopped-recovery) with a link-aware release. A backup may contain previously removed relationships or forgotten records. Reconcile later edits and deletions, discard cached revision mappings and verify both endpoints again after recovery. Older commands can read ordinary records but cannot manage links. No new service, schema migration or worker access is required.
