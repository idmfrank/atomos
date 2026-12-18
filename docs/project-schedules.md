# Schedule a project catalog check

A Linux owner can ask the [project worker](project-execution.md) to check storage headroom, SQLite health and foreign keys at a fixed time. The owner can disconnect after saving the plan if an independent worker stays up. The [scheduler](../crates/atomos-tasks/src/bin/atomos-projects/schedule.rs) accepts only `check_catalog`. It cannot schedule publication, an outside request, a model call or a supplied command.

## Try a finite series

Use a disposable private catalog and the [schedule build](resource-budget.md#project-schedule-checks). Complete the [assignment setup](project-execution.md#try-a-local-assignment) through `enable_execution`. Stop all writers and back up the catalog, guard and bound repositories together before upgrading. Keep credentials and live data out of the trial.

1. From the catalog directory send `{"op":"enable_schedules"}` on standard input to the absolute path of `atomos-projects`. Send one request per process through EOF. Schema 5 becomes 7, or 6 becomes 8 with provider replay. Keep the upgraded build for every access. Enabling again preserves the plans. This creates no schedule or service.
2. Check the project ID and repository binding. Query the latest series with `{"op":"schedule","id":"PROJECT","action":{"kind":"status"}}`. Expect `off` for a new project.
3. To request two checks a minute apart, replace PROJECT with the verified ID and FIRST with a future Unix timestamp in whole seconds, for example the number from `date -u -d '+2 minutes' +%s`. Submit the following template after substitution.

```text
{"op":"schedule","id":"PROJECT","action":{"kind":"set","plan":{"generation":1,"first_at":FIRST,"interval_seconds":60,"runs":2}}}
```

4. Verify `active`, the plan and `next_at`. In an independent process run the same executable with `--supervise` from that directory before the first due time. It runs in the foreground until stopped. It can also complete other accepted local assignments across this catalog. Review those assignments first. A login shell alone does not guarantee continued service.
5. Reconnect with the status request. Compare `accepted` and `completed`. Each occurrence lists its position, task key, state and local evidence. Successful checks report `catalog_checked`. Look for `completed` on the series after the final receipt. A null `next_at` can also mean the last task is still pending. Stop the disposable worker with SIGINT or SIGTERM when finished.

For manual operation, `{"op":"work"}` processes up to 32 steps and exits when idle. It cannot wake itself later. The supervisor releases the catalog lock between steps and sleeps for one second between batches of up to 32 steps. A pending outside decision does not block independent ready work. Investigate any process failure before restarting.

## Limits and cancellation

- One active series per project. Choose 1–24 runs, 60–86,400 seconds apart, starting in the next 30 days. Each start window lasts 30 seconds from its original due time, excluding the endpoint. The worker checks timing and authority at admission and again before dispatch. Completion does not shift later windows.
- Start at generation 1. Resubmitting the identical latest plan reads its current status. No edit can replace an active plan. Once stopped, use the next consecutive generation for a new authorization. Include `generation` in the status action to inspect an earlier plan.
- To stop generation 1 send `{"op":"schedule","id":"PROJECT","action":{"kind":"cancel","generation":1}}`. The worker cancels a pending occurrence and the rest of the series together. Completed checks remain visible. Cancelling or revoking an individual queued task also stops further runs for review. Stopping the process alone leaves the authorization in place.
- At most 128 series are retained per catalog. The shared queue permits 16 active or waiting assignments and 128 retained assignments. Signing up for a series does not reserve future space. No automatic eviction occurs.

## Recovery

Read status before submitting anything after a disconnect. Each position has one reserved task key. A queued task may start inside its original window after a restart. A running task without a terminal receipt is uncertain and must not run again. If the commit outcome is unknown, inspect the saved task and series together.

A missed window, detected rollback, changed authority, exhausted capacity or interrupted occurrence can put a series in `needs_review`. Inspect the reason and task history, verify the binding, clock and storage, then decide whether to authorize a fresh generation. There is no backlog replay. The worker compares the host clock to observations in the process and saved checkpoints. Idle polls make no durable time record. A clock change entirely between observations can go undetected.

Follow [stopped recovery](project-history.md#recovery) for storage errors. Never run a restored copy alongside the original. Reconcile all newer cancellations, receipts and authority changes before starting a worker. The [release checks](workspace-release.md#release-checks) still require separate evidence for last logout, interface restart, boot and rollback.
