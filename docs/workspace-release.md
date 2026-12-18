# Project workspace release contract

**Proposed behavior for one owner.** The [preview](../prototype/README.md) demonstrates the interaction. The [current worker](ssh-workspace.md) accepts a fixed sample, and the [project command](project-memory.md) has no browser dependency. This contract changes neither installation nor authority.

## What the owner delegates

Bind a project to its verified Git repository and designate the instance host. An assignment states the desired outcome, including whether to publish a change. A schedule states the same goal and its trigger. The owner can leave after acceptance. Closing a tab, logging out, losing a connection or restarting the interface must leave the worker running independently.

Inside that assignment, use the repository and host without routine permission prompts. Verify authority automatically before each effect. A local grant cannot silently become permission to contact the world. A task to review a patch does not imply a request to ship it. Missing intent is a project question, separate from an access request.

| Actual effect | Expected behavior |
| --- | --- |
| Read files, edit, build, test and commit in the project | Continue autonomously. Keep task identity, changes and verification evidence. |
| Fetch, push, open or merge a change on the bound repository | Continue for assigned operations under its branch rules and publication policy. Check remote identity and outbound content. Never bypass required reviews. |
| Run an assigned local job, maintain a service or use a cached package on the instance | Continue with the host executor, even with no client. Protect control and recovery, other projects and credentials. No blanket shell privilege for the browser or model. |
| Call a configured AI service with eligible project context | This crosses the host boundary. An existing scoped provider grant can cover repeated calls within data, account and usage limits. With no grant, wait before sending. |
| Contact a package registry, another repository, a remote mount or an unrelated service | Check standing authority for the actual destination and data. Without coverage, hold only the affected work and request the missing access once. |
| Send credentials, leak private conversations, change the enforcement policy or bypass branch protections | Refuse the bypass. Report the reason once. A stored instruction cannot change policy. |

A repository grant covers its verified remote operations. It does not cover arbitrary URLs owned by the same organization. Account for hooks, submodules, dependency scripts, CI and downstream publication. Treat a redirect or changed remote as a fresh destination. If an effect cannot be constrained, do not start the operation.

## One decision for an outside effect

Persist the proposed effect before dispatch. Bind the request to owner, project, task and step, verified destination, operation, payload digest, policy version, limits and expiry. The conversation shows the reason, minimized data preview, cost exposure and scope. Only an authenticated owner can decide. A one-use decision authorizes one matching effect. Optional standing access requires an explicit, bounded scope and revocation path.

A reconnect, refresh, repeated proposal or duplicate occurrence reuses the pending decision. Do not repeat the prompt, consume it twice or send reminders for every step. If inputs or authority change, retire the old request before presenting any genuinely different effect. Denial or expiry stops that path without a retry loop. Revocation prevents future dispatch. An owner can inspect or cancel blocked work independently.

## Work without an open browser

1. Commit the owner goal, scope, policy, submission key and initial state durably before acknowledging. A lost reply is reconciled by key. The browser observes progress through a read cursor. A reconnect can never become a submission.
2. A supervised worker claims the next ready step. Interactive and scheduled work share admission and limits. Derive an occurrence key from project, schedule generation and scheduled position. Do not create new work from reconnect, clock rollback or duplicate delivery.
3. Check preconditions and standing authority, journal intent before each effect, then verify and persist its outcome. Protect completed effects even if the summary is unavailable. Distinguish a successful check from an unmet criterion.
4. A wait releases the execution slot. Continue independent authorized work, including local checks during a provider pause. Do not count waiting as active execution. Do not poll the model for availability.
5. After restart reconcile pending intents with read-only evidence. Resume from the first unfinished safe step under current authority. If a push may have succeeded, compare the expected commit with the bound remote under existing access before any further action. Preserve ambiguity when evidence is unavailable. Never replay just to find out.
6. Show changes, decisions, pending requests and verified outcomes in the same project conversation on return. Preserve actor and source references. A cancelled task stays cancelled even after late results or restored capacity. Report any completed or uncertain effects.

| Reason work cannot proceed | What releases it |
| --- | --- |
| Outside access | A valid decision or matching standing grant, followed by revalidation |
| Missing product decision | The needed project information, without requesting broader access |
| Usage exhausted | Fresh capacity for the applicable account and application, valid authorization and reconciled prior attempts. A timer can trigger a supported check only. |
| Resource pressure | Restored headroom under [configured limits](resource-budget.md#workspace-admission) |
| Unknown outcome | Independent reconciliation. No automatic retry of the ambiguous effect. |

These are proposed reasons for a wait or interruption. They do not add states to the current task database. Preserve the existing finite schedule's missed-window behavior. A new scheduler must specify catch-up policy explicitly and default to no catch-up.

The [disposable project scheduler](project-schedules.md) covers a finite catalog check, two due windows, worker restart and a blocked independent assignment. A transient user service demonstrates independence from the submitting process. It provides no evidence of last-session persistence, a connected browser, boot or a production rollback. Verify those boundaries independently.

## Release checks

Record each result or gap using the [integrated qualification checklist](workspace-qualification.md). A session check can establish local access only. Project continuity and provider admission need independent evidence.

Use disposable projects and synthetic identities first. Each row supplements the [existing gates](mvp-contract.md#acceptance-gates). Keep exact evidence, including counts of prompts, accepted tasks, effects, duplicates and refusals, privately against the reviewed release. A design review, successful prototype or validated document cannot pass an operational gate.

| Step | Required demonstration | Gates |
| --- | --- | --- |
| 17 · Private entry | Verify [HTTPS and session isolation](linux-cli-deployment.md#private-browser-entry), listener absence by default, off-network denial, expired sessions, logout and [independent worker lifetime](linux-cli-deployment.md#disposable-service-rehearsal). Check beyond the user manager stop delay and across reboot before activation. | A01, A03, A11 |
| 18 · Repository binding | [Exercise local provisioning](resource-budget.md#git-project-checks), reject missing or substituted repositories and reconcile a partial bare origin. Verify authenticated identity and ambiguous-write recovery separately for hosted repositories. Keep legacy records usable without guessing a binding. | A03–A05, A09 |
| 19 · Local conversation | Run the [offline history fixture](resource-budget.md#conversation-checks) first. Then verify two authenticated devices recover one history without duplicate input or cross-project events. Exercise [migration and rollback](linux-cli-deployment.md#workspace-migration-and-rollback), correction, forgetting, page limits and full storage. | A01, A05–A06, A08–A09, A11–A12 |
| 20 · Provider | Exercise [project replay](resource-budget.md#project-provider-checks) and [independent recovery fixtures](resource-budget.md#provider-access-experiment) for account changes, shared exhaustion, cancellation, late settlement and loss of provider state. Prove no fallback, hidden calls or duplicate effects. Keep live access off until the [separate gates](provider-feasibility.md#before-a-live-integration) pass. | A04–A07, A13 |
| 21 · Specifications | Run the [change fixture](resource-budget.md#project-change-checks) to review exact intent, reject stale bases and check the four authorized local files. Verify task outcomes and any remote effects independently. | A02–A04, A08, A11 |
| 22 · Repository and host work | Run the [local assignment fixture](resource-budget.md#project-execution-checks) with **zero** routine prompts. Qualify actual external transport separately. Inject a new outside destination. Require **one** pending decision and **zero** outside effects before approval. Repeat across restart, denial and payload substitution. | A02–A07, A11 |
| 23 · Unattended continuity | Disconnect before dispatch, log out the last session, restart the interface and exercise worker restart and reboot separately. Verify one occurrence, no duplicate effect, bounded waits, independent progress and no revival after cancel. | A01, A05–A07, A10–A13 |
| 24 · Release | Recheck all A01–A13, the full useful-work corpus, recovery and soak, owner usability and rollback. Record failures and unknowns. | All |

## Example acceptance run

Assign an overnight catalog repair that includes a push to its bound repository. Disconnect immediately after acceptance. The worker checks local input, edits, tests and prepares the change. A missing dependency needs an unapproved external registry. The dependent step waits. A separate local check still finishes. On reconnect the owner sees one access request and the completed check. With a matching approval the worker continues safely, verifies the push and reports the result. Denial leaves the change local. An unresolved push stays interrupted. Neither branch of this scenario requires the browser to remain connected.
