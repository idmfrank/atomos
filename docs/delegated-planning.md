# Plan and approve a request from a connected assistant

For a [hosted project](github-first-repositories.md), the repository check is a reviewed remote read of the pinned README. Inspect the exact task and commit before approval. Local-only checks still apply to existing local projects.

Start with [project intake](project-intake.md). This option lets the enrolled sender continue its own pending requests in the same conversation. Anyone using the delegated account can exercise its rights. A task title, decision, proposal or model output is data and cannot grant authority.

## Enrollment

Keep the private reader, writer, user, client, workspace, selection and original deadline. Test the candidate offline, pause the route and drain connections for installation. Back up the catalog and grant. Add top-level `"planning":true` only on an intake policy. Without that flag the additional tools stay hidden. Use the same delegated client and explicitly permit the following cumulative scopes at the issuer and in the client grant.

| Scope | Additional authority |
| --- | --- |
| `projects:read` | Eligible project names, IDs and progress |
| `projects:write` | Create a local project and submit a task |
| `projects:plan` | Start or resume a pending request and answer the current question |
| `projects:approve` | Approve the exact reviewed plan and its displayed effect |

Renewal uses the existing offline access setting. Tokens missing a prerequisite cannot exercise the higher permission. Refresh the tool list and request additional consent on the intended device. Verify the granted scopes and a real result before assuming the client can write. For rollback pause the route, drain requests, revoke the expanded grant and restore the prior policy and compatible programs. Check admitted work separately. Withdrawing a grant prevents further use and does not undo a committed decision.

## Phone workflow

1. From `get_project_status` select a pending MCP request by exact title and numeric position. Use the matching project name and ID from `list_projects`. Stop on ambiguity.
2. Call `start_planning` with `project_name`, `project_id`, `position` and a fresh 32-character lowercase hexadecimal `request_id`. Keep the destination and position fixed. Use a distinct ID for each deliberate action. Reuse an ID only for identical retries. A retry reads the current state and cannot repeat the effect.
3. For `question`, pass the returned `review` and one single-line `answer` of up to 240 UTF-8 bytes to `answer_clarification`. Use the next review for the next question. Resolve genuine ambiguity with the owner. The local planner proposes a check or asks for an observable success criterion. An existing standalone proposal can instead supply several questions and dependent steps. Joined history and answers from outside this sender's MCP conversation are excluded.
4. At `review`, inspect the tasks, checks, dependencies, assumptions, answers and effect. Do not interpret a question as an approval. Call `approve_work` with the final review only when the entire displayed effect matches delegated intent. A review expires after ten minutes. A changed history, policy or fresh start invalidates the old review. Use a fresh start on the same pending request to review again.
5. Inspect the task panel and status after approval. The request should be replaced by the saved steps. For a missing reply, check status first. Do not submit a replacement request.

| Effect | Expected outcome |
| --- | --- |
| `overview` | Worker reopens the private project and compares the bounded overview and project name against the approved snapshot. A change fails the check. |
| `repository` | Worker reopens the registered local Git binding and checks project identity and revision. |
| `plan_only` | Save steps for separate assignment. The backlog stays planned. |

Only the fixed local checks can be queued here. Select a check by its exact answer when offered. A free-form criterion saves a plan. There is no remote shell, file download, model call, installation, publication or administrative action. A checked overview is evidence of local persistence across a fresh worker read. Browser rendering and machine restart are separate tests.

## Offline verification

In the [private test environment](private-execution.md#reproduce-the-private-test), run `python3 -I -B scripts/test-mcp-planning.py`, `python3 -I -B scripts/test-mcp-intake.py` and `node scripts/test-workspace-ui.mjs`. The planning test uses a disposable issuer and catalog, private sockets, a local proxy, the task panel and a restarted worker. It also checks replay, review expiry, policy changes, negative permissions, multiple questions, dependent tasks and a changed file.

See [task results and cancellation](task-controls.md) for the optional follow-up permissions.
