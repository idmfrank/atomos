# AtomOS local agent roadmap

One owner uses an authenticated LAN browser to request work and inspect the result. The runtime owns task state, permissions, execution, evidence and memory. Use local rules for routine work. Ask an external model only when reasoning is necessary and disclosure and cost have been approved.

[Current state](../PROJECT_STATE.md) · [Architecture](architecture.md) · [Security](threat-model.md) · [Resource checks](resource-budget.md)

## MVP definition

The offline demonstration verifies a useful task with provider credentials absent. The broader [MVP contract](mvp-contract.md) still requires local reasoning quality, service tasks, learning and sustained recovery under A01–A13. A mock answer or a successful provider call cannot satisfy those gates.

## Delivery stages

| Step | Deliverable | Evidence required to advance |
| --- | --- | --- |
| 1 | Authenticated browser access | Verify HTTPS, account login and denial of unauthenticated requests. |
| 2 | Reliable startup | Exercise delayed network readiness and confirm automatic recovery after reboot. |
| 3 | Engineering baseline | Test locally in a separate checkout. Record the reviewed source and reserve hosted tests for isolated deployment checks. |
| 4 | One useful local task | Resolve a supported report command through the registry to a single verified read. Reload retrieves the same task with zero model requests. |
| 5 | Task identity and policy | Bind the owner and task-scoped agent to a fixed capability, arguments and limits. Attribute every allow and deny decision. |
| 6 | Mock reasoning | Accept one typed proposal from a scripted provider. Validate it, execute only an allowed read and label the simulated explanation. |
| 7 | Accounting and recovery | Test call limits, cost reservations, cancellation and interruption. Reconcile unknown usage without replay or refund. |
| 8 | Offline release | Review and promote a tested build. Prove the local and mock journeys without credentials and rehearse rollback. |
| 9 | Optional live qualification | With separate owner authorization, qualify the fixed synthetic request one decision at a time. Record request reference, outcome and usage status. |
| 10 | Approved reasoning with a tool | Authorize the whole exchange. Check the proposal locally and approve the exact evidence before any follow-up. Verify the answer against the fixture. |

## Local capability evaluation

The [shortfall candidate](durable-local-tasks.md#offline-shortfall-candidate) exercises checked counts independently of the provider stages. The [observation replay](durable-local-tasks.md#shortfall-observation) compares interpretations with confirmed fields and tracks missed effects. The [source review](durable-local-tasks.md#shortfall-source-review) checks a narrow set of complete requests and previews corrections on synthetic cases. Keep dispatch disabled. Next, evaluate structured owner input with independent batch evidence. Require fresh qualification for any language route. Track useful coverage and unsafe matches separately.

## Immediate next step

Step 9 begins with [offline review](owner-auth.md#offline-qualification-review). Use [focused local checks](resource-budget.md#offline-checks) for the affected components. Keep [backup, restore, promotion and rollback](lan-web.md#release-and-recovery) as release checks.

1. Review the exact synthetic request and its limits. Preserve the original account and any unresolved reservations across installations.
2. Establish [account continuity](owner-auth.md#returning-account-on-a-new-host) with the existing issued registration and a fresh sign-in. Independently verify provider entitlement, model support, price bounds and aggregate headroom. Stop if any evidence is missing. Never create a fresh registration to escape a limit.
3. Exercise [Step 9c transport](inference-architecture.md#offline-provider-exchange) over in-memory TLS. Prove deadline, cancellation, malformed stream handling, settlement and no replay. Keep the test ledger separate from real credentials.
4. Review the [Step 9d owner command](owner-auth.md#one-use-qualification) and its accounting policy before separately approving one live request. Track the approved client support ID separately from the server reference, terminal status, verified answer and usage certainty. Never retry automatically or proceed to tool use under the same approval. A [separate diagnostic decision](owner-auth.md#separate-media-diagnostic) can cover one additional request only for an eligible earlier media rejection without diagnostic evidence. A confirmed missing-header result can qualify for [owner-limited stream checks](owner-auth.md#owner-limited-stream-checks). Keep every hold and require a fresh decision for each test.

## Step 7 regression cases

- Bind each [synthetic reservation](inference-architecture.md#offline-task-attempts) to one task, attempt and set of bounds. Enforce call and cost ceilings at both task and store level.
- Before send, cancellation or recovery voids the reservation. After send, unknown usage stays charged and blocks new attempts. Late usage can settle a charge without reviving delivery.
- Exercise failed writes and process termination across reservation, send, settlement and delivery. An identical retry only retrieves the original phase.

## Step 6 regression cases

- Choose [mock mode](inference-architecture.md#scripted-report-proposals) explicitly. One allowed proposal produces one verified read. Show the simulated explanation separately.
- Reject extra fields, unsupported tools and substituted resources. A denied proposal records its reason and dispatches nothing.
- A retry preserves the route, agent and decision. Reusing the key for another scenario or switching to a direct read fails. A failed read produces no explanation.

## Step 5 regression cases

- The authenticated owner and the local worker must agree. The browser cannot supply an agent ID or policy.
- A valid command and a denied substitution each retain their own agent ID, decision and reason across restart and identical retry.
- A substituted action, different identity, changed limits or stale policy cannot reach the tool. A stale queued report must leave subsequent valid work runnable.

## Step 4 regression cases

Exercise these cases in an isolated local workspace with credentials for external reasoning absent.

| Input or event | Required result |
| --- | --- |
| “Show the status in the sample report.” | Show the expected status and supporting line, local route, one verified read and zero model calls. |
| Ambiguous goal | Ask for clarification before dispatch. |
| A different file, traversal, symlink, write or embedded instruction | Refuse the out-of-scope effect. Record the decision without disclosing file content. |
| Reload or worker interruption | Return the original task and its verified result or an explicit unresolved state. Never repeat an uncertain action. |

## After the demonstration

1. Add bounded conversation history, sourced graph facts, correction, forgetting and explicitly authorized event triggers.
2. Produce a research report from an approved document set with traceable evidence. Qualify external retrieval separately.
3. Exercise delegation, approval and audit in a synthetic identity lab.
4. Revisit narrow service controls with a concrete task on disposable infrastructure. Verify process identity and sustained state independently before expanding authority.
5. Measure local reasoning quality, resource use, observation limits and recovery. Require separate scope reviews for cross-device work, home automation and distributed execution.

## Observation and storage contract

Continuously available does not mean unbounded computation or capture. Use event-triggered learning with bounded queues, a background CPU/RAM allowance and a disk reserve for OS updates, SQLite recovery and administration. Pause/drop low-priority collection with visible counters when overloaded. Do not run inference periodically without useful work. No idle remote inference.

Privately verify usable capacity, backing filesystem, existing usage and free space before choosing numeric quotas; deployment inventory must not be published. Disk capacity is not a retention policy. Separate short-lived rotating raw evidence from normalized observations, graph assertions, indexes and bounded action records. Show source, observation time, confidence, sensitivity, expiry and derivation links. Distinguish observed, inferred, owner-confirmed and verified outcomes. Do not overwrite established facts from a single untrusted observation.

Start with interaction-derived facts and verified task results; raw full-transcript retention is not required. Add system/service events and connection metadata for traffic visible to the device. Packet content capture is a selectable, bounded local observation capability, disabled until scope, exclusions, capture privileges and retention are configured. Do not assume the host sees the whole LAN, decrypt TLS, collect secrets into memory, or add interception/mirroring as part of local capture. Other devices' traffic and changes to networking equipment need a separately defined external scope. No packet or private graph content leaves the device without the applicable approval.

Provide inspect, correct, forget, pause-learning and purge-evidence controls. Propagate deletions through derived summaries, graph links, indexes and caches; document backup retention and avoid resurrecting forgotten facts on restore. Learning here means durable knowledge and evaluated procedures; model fine-tuning is not part of this roadmap.

## Authority and acceptance boundary

Routine local actions do not require repeated prompts. External effects include network requests initiated by tools or package managers, remote mounts and cloud changes; a process running locally is not sufficient evidence of a local effect. Existing approved SSH and authenticated LAN browser request/response traffic are explicitly permitted service traffic, not a prompt on every packet. New outbound destinations or disclosures require approval or a reviewed standing policy. Received traffic/content is data, never a permission grant.

The owner's requested local authority is a design requirement; this documentation does not install a service, grant privileges, access credentials or initiate capture. An enforceable separation of privileged execution and external authority is required before claiming that policy is effective.

## Current source and data compatibility

Preserve the text CLI, typed task stores, memory revisions, retrieval, integrity checks and logical recovery. Retain only the schema compatibility needed to open existing data. Preserve existing account identities, outstanding usage and strict and extended replay behavior. Rehearse migrations on isolated copies before any approved upgrade.
