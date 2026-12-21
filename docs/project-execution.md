# Assigned repository and host work

The optional [project worker](../crates/atomos-tasks/src/bin/atomos-projects/execution.rs) runs two owner-assigned operations on a disposable Linux catalog. A separate process can publish and verify one approved OpenSpec change or check catalog health after the submitting client exits. Neither job requests routine local permissions. An optional outside notification exercises the decision flow entirely in SQLite. It cannot send data.

The optional [workspace worker](workspace-work.md) uses the same journal and assignment limits. It accepts only workspace-tagged jobs and adds a committed OpenSpec layout check. Keep the general worker and scheduler off that catalog. The browser cannot request a simulated notice.

## Try a local assignment

Use the [execution build](resource-budget.md#project-execution-checks) and the [private change setup](project-changes.md#set-up). Keep the owner-controlled checkout and catalog on the same supported local filesystem, with no other writers. Back up the stopped catalog and repositories before upgrading. Send each JSON request separately to the absolute path of `atomos-projects` on stdin through EOF from the catalog directory.

1. Enable history and changes first, then send `{"op":"enable_execution"}`. Schema 3 becomes 5 and schema 4 becomes 6. Repeating enable preserves existing work. Schema 5 requires the execution feature. Schema 6 also requires replay. Use a compatible build for every subsequent access.
2. [Save, review and approve a change](project-changes.md#review-and-publish-locally). Stop after the second review. Confirm the owner wants this exact local publication. The decision on the requirement alone cannot queue work.
3. Submit the assignment below. Use the verified project ID, the existing private change identifier and the current publication value. Choose a fresh random 16-byte task key in lowercase hexadecimal and retain it privately.

```json
{
  "op": "assignment",
  "id": "PROJECT",
  "task": "11111111111111111111111111111111",
  "action": {
    "kind": "submit",
    "job": {
      "operation": "publish_change",
      "change": "CHANGE",
      "publication": "PUBLICATION_VALUE",
      "simulate_notice": false
    }
  }
}
```

A `queued` reply means the assignment is durable. The submitting process can exit. For an independent host job submit another assignment with a fresh key and `"job":{"operation":"check_catalog"}`. This job checks the free-space reserve, both SQLite databases and foreign key integrity. It returns only a bounded outcome.

Run `{"op":"work"}` from the same catalog in a separate trusted process. It takes ready work across projects, releases the catalog lock between steps and exits when idle or after 32 steps. A wait does not occupy the worker. Inspect `limit_reached` before another invocation. Submission starts no worker. In a catalog upgraded for [project schedules](project-schedules.md), this command also admits due checks. The optional foreground supervisor repeats the same worker steps without registering a daemon or changing the installed service.

## Inspect or stop work

Use the original project and task envelope with `"action":{"kind":"status"}`. Reconnect through [conversation history](project-history.md#actions) to find assignment events and their keys. Follow a key to status for current details. A lost acknowledgement never requires a new task key. An identical submission reads the existing task. Conflicting reuse fails. Only one assignment can claim a publication value.

- `files_match` records a successful read-back of the four files under the original binding and Git base. Use the change's `verify` action for a fresh comparison. No specification task was implemented, staged in Git, committed or pushed.
- `catalog_checked` records the completed host checks at that time. It establishes no service or deployment health.
- `unconfirmed` means an effect may have occurred. Preserve the catalog, guard, stage and checkout. Inspect the original change before further action. An interrupted task never silently repeats and cannot establish a verified result.
- Use `{"kind":"cancel"}` to stop remaining work or `{"kind":"revoke"}` to withdraw this assignment's grant. The catalog lock serializes these decisions with one bounded worker step. They cannot interrupt an in-progress filesystem operation or undo completed effects. The owner can stop outstanding work even when the checkout is missing.

## Exercise the outside boundary

Set `simulate_notice` to true on a new publication **only for a synthetic test**. After local verification, status shows one `waiting_approval` request with a fixed destination, reason, minimized payload, digest, cost, expiry and use limit. The preview contains no conversation, draft, private identifiers or paths. The decision is bound to the owner, catalog, project binding, task, operation, policy and preview. No application-supplied URL or payload is accepted.

Use `{"kind":"decide","request":"REQUEST_FROM_STATUS","allow":false}` to deny. For an expressly authorized simulation use true. The next worker invocation rechecks current authority, expiry, the source revision, Git base and files. One transaction consumes the permission, inserts a simulated receipt and records completion. A lost acknowledgement cannot duplicate it. No network adapter exists. Real remote effects would require separate pre-dispatch journaling and reconciliation.

Denial, expiry, cancellation, changed authority and revocation stop the outside step. Local evidence remains visible. The test uses the trusted host clock and a 15-minute deadline. The notification fixture does not qualify clock rollback, live approval delivery or reboot recovery. Only the catalog check supports scheduling.

## Recovery

On a database failure stop and inspect the original task from a fresh process. A subsequent worker can reconcile a running change through the [original publication protocol](project-changes.md#conflicts-and-recovery), including its pinned directory and exact contents. A conflicting binding, base or file stops the affected operation. The host check can be repeated safely. Never replace the database or clear an unresolved task to regain queue space. Keep stopped backups and reconcile later decisions, revocations and effects before restore.
