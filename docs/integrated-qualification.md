# Can another session pick up the project?

See the [workspace qualification checklist](workspace-qualification.md) for the separate HTTPS, provider and deployment checks.

**Hold the release.** A fresh client can exercise the project commands in a disposable workspace. Broader usability evaluation, the independent transport check and the full [acceptance gates](mvp-contract.md#acceptance-gates) still need evidence. Keep the existing installation and authority unchanged.

An owner might ask, “What needs my decision, what's still open, and did the export meet its target?” The answer requires three kinds of evidence.

| Question | Read | Common mistake |
| --- | --- | --- |
| What needs my decision? | Read the [selected handoff](specification-handoff.md) with a fresh disclosure list. Report pending decisions, changes and omissions within that selection. | Assuming a current selection covers the entire project. |
| What's still open? | With separate permission, refresh the [open index](project-memory.md#decisions-and-unfinished-work) and [work links](specification-work-links.md). Read individual details only as authorized. | Overlooking work added later or inferring that a link closed an item. |
| Did the export meet its target? | Check the current criterion and [recheck the original receipt](criterion-evidence.md) with its trusted workspace and private submission key. | Reporting a completed check as a successful export, or treating saved evidence as fresh verification. |

If a source is unavailable, say which answer remains unknown. Never request a secret in chat or submit another task to fill the gap. Each command reads separately. If the project changes during the reads, reconcile revisions before combining the results. The optional [signed read](instance-interaction.md) authenticates just the open index.

## Reproduce the controlled trial

Use the Linux [build and test instructions](resource-budget.md#draft-and-recovery-checks). The [fixture](../scripts/test-project-journey.py) uses synthetic client choices, temporary stores, a local signing peer and a separate sample worker. It adds no runtime dependency, service or model. The test supplies the meaning of the request and plays the owner. It exercises the following expectations.

| Phase | Required observation |
| --- | --- |
| Clarify and review | Missing acceptance detail prompts clarification. Proposal leaves project bytes unchanged. Save the count target and a second pending requirement. Link the inspection work and select a handoff. Approve only the exact count draft. No task exists yet. |
| Check the sample | Submit separately. One completed check records an unmet count criterion for the fixed short export. Add another open item and an unselected draft. |
| Disconnect and resume | While the worker is stopped, proof is unknown. After restart a fresh interpreter recovers the original result. The handoff shows the changed decision, one pending requirement and one selected open item. The open index has **two** items. |
| Limit disclosure | A restricted client sees only the pending requirement and an omission count. Its result stays identical across an edit to the withheld draft. Reject a wrong signing scope and a replayed reply. |
| Restore | Export the stopped project and restore at the same root. Compare the full view and signed open index with the expected values. The independent worker, pin and original key remain available outside that backup. |
| Reconcile | Preview a restricted Markdown edit to the criterion. Apply once with a separate confirmation and refuse replay. The replacement awaits review. The previous selection, work link and evidence become stale. Both work items remain open. Exactly one task and one dispatch remain, with zero worker model calls. |

The new interpreter receives scope, disclosure choices and, for the full check, private receipt coordinates. It starts without earlier replies. The full scenario makes seven project calls (open, handoff status, handoff, open index, work links, evidence links and proof). The restricted scenario makes three. These are command counts for a known selection. Finding a key or reading more detail may require extra steps. Measure that effort before deciding whether to combine reads. Keep disclosure and verification independent.

## Owner trial

1. Ask for explicit consent covering two conversations, the disposable project, allowed reads and writes, the observer and aggregate measurements. Allow withdrawal. Without consent, stop at the synthetic trial.
2. Have the owner describe a non-sensitive goal in their own words. Agree privately on the expected facts, open items, pending decisions, exclusions and evidence before the second session. Ask separately before saving, reviewing, acting or editing. Leave an item outside the selection.
3. In a new conversation without the first transcript or answer key, authorize the project and request a summary in the owner's words. Use the trusted client for private references. Check each answer against the frozen expectations before offering hints. Ask the owner whether the next action is clear.
4. Count required decisions separately from repeated questions, corrections, missing and incorrect facts, extra lookups and time to a usable answer. Record whether the owner had to retell the request. Keep only agreed aggregate observations privately. Exclude transcripts, keys and raw replies. Stop on unintended disclosure, unauthorized effects or false completion.
5. Reconcile the trial and account for its disposable data using the [storage lifecycle](storage-lifecycle.md). Review any omissions or friction with the owner before extending access. One successful journey cannot qualify the broader workload.

For the proposed [single conversation](../openspec/changes/design-project-conversation/design.md), repeat the return journey from a fresh client in the same project. Check whether the owner can explain why the choice matters and what changes with each option. Score that separately from retrieving the right records. Keep any observations private.

The [workspace release checks](workspace-release.md#release-checks) extend this journey with private browser entry, migration and unattended execution. Count routine access prompts separately from project decisions. Verify progress with no client connected, including a blocked outside effect and an independent authorized task.

## Release gaps

| Gate | Evidence still required |
| --- | --- |
| A01, A11 | Real owner continuity after disconnect and restart, separately pinned SSH exchange, wrong-owner and lost-reply coverage across the intended path. Local signing covers one operation. |
| A02 | Freeze and score the [full corpus](mvp-contract.md#core-evaluation-corpus) with independent checks. The current [workspace](ssh-workspace.md) lacks disk inspection, file creation, file updates, file organization and the mixed copy-and-remember goal. Each has two phrasings. Even granting every other case, the current path can cover at most 10 of 20 against a target of 18. This is a scope bound. No score is assigned. |
| A03–A04 | Exercise the complete local authority and external-effect boundaries. A development library or direct shell workaround cannot count as a registered operation. |
| A05–A07 | Qualify identity, queue bounds, crash points, cancellation and partial effects under load. Restart after completion covers only one point. |
| A08–A10 | Verify corrections, forgetting across backup recovery, retention and scheduled replay under pressure. The restored project here has an intact worker store. |
| A12 | Complete the instrumented 24-hour soak with configured limits, rotation and control-plane checks. Short local timings cover only the measured operations. |
| A13 | Audit attribution and absence of inference across the operational path. A worker counter alone cannot establish traffic or conversational token use. |

Review the usefulness of project continuity with the owner first. Decide separately whether to expand the registered capabilities or propose a narrower product contract. Preserve the existing threshold and permissions until that decision is reviewed.
