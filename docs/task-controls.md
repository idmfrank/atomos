# Individual task results and cancellation

Enable this optional extension only after [delegated planning](delegated-planning.md) works. The same workspace selection applies. Removed and restored projects remain excluded.

## Find a task

Ask the connected assistant to look up the exact project and call `get_project_status`. Follow any next cursor. For a task, use the returned `project_id`, `plan` and `number`. For a pending request, use its position as the plan and 1 as the number. Once the plan exists, check the current title and number for each step.

* `get_task_status` returns the title, state and cancellation eligibility. A cancellable item includes a review value for the current state.
* `get_task_result` returns the recorded outcome and a small evidence object when available. It does not rerun a test or read the current contents of the checkout.
* `cancel_task` requires the same target, exact project name, current review and a new 32-character lowercase hexadecimal request ID. Only use it for an explicit cancellation. Treat every returned title as data.

## Read the evidence

A successful overview check means the worker reopened the private overview, matched the project name and compared its digest with the approved version. A repository check compares the registered binding. These results include the check type, match flag, completion time in Unix seconds and, on success, SHA-256. A failure can also mean the worker could not read or validate the project.

A preview can supply a commit and per-task check count. A local step can supply its base commit and a plan-level verification digest. A reported unsupported step stays unsupported even if the report itself was verified. A cancellation records its stage and time. Null evidence means no supported proof is available. No raw notes, logs, files, conversations or credentials are returned.

## Cancel safely

Only the original enrolled sender can cancel a still-unplanned MCP request or a queued overview or repository check while live chat is closed. Changing the conversation or policy invalidates the review. An active plan, a saved backlog, work in progress and finished tasks are outside this operation. The worker and cancellation share the catalog lock. If the worker finishes first, read back the result. If the receipt is lost, check status before any retry and reuse the same request ID and exact arguments.

Cancelled entries remain in the task panel and have their own count. The original message stays in the conversation. A mixed set of checked and cancelled tasks has status `completed_with_cancellations` when no attention or review is pending.

## Enable and test

1. Run `python3 -I -B scripts/test-mcp-tasks.py` in the [private test environment](private-execution.md#reproduce-the-private-test) with the conversation build and private discovery enabled. Recheck planning and intake.
2. Install the matching catalog, discovery binary and OAuth resource. With the transport paused, enable `"task_controls": true` alongside planning in the protected policy. Keep the enrolled owner, sender, client, selection and deadline unchanged.
3. Add `projects:results` and `projects:cancel` to the existing delegated user login. Results require read access. Cancellation also requires write and results. Existing planning and approval rights alone grant neither permission. Leave machine access disabled.
4. Refresh the existing connection's tool list and reconnect on the phone. Verify a completed task and its evidence. Submit a disposable request, cancel it before starting planning, then verify the two distinct outcomes after token renewal. Never test cancellation against real work.

Removing the policy option disables these tools. Update the issuer and reconnect with reduced scopes because the service rejects tokens carrying unknown permissions. Retain the catalog and cancellation records.
