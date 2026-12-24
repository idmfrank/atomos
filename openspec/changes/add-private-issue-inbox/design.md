# Private issue transport

## Installation

Default off. No token, network activity or required setup for an installation that skips it. The owner selects one dedicated private repository and enrolls numeric submitter identities for a particular instance. Persist the immutable repository ID and installation ID privately. Use a separately scoped GitHub App for issue reads and, if enabled, comments. No source writes, publisher keys, project checkout or inference credentials. Keep secrets in the host credential service. Stop on visibility, identity or permission changes. Refuse a project publication destination as the inbox. Never automatically link a new project to this repository.

## Offline boundary

The [draft validator](../../../scripts/executor/issue_intake.py) is pure and optional. With no enrollment it refuses all input. The future GitHub client must independently establish the origin, current active projects and the precise pending question for each reply. Allocate a fresh question reference for each revision and never reuse it. The adapter must persist the stable issue and comment identities alongside canonical body digests before acknowledging. The [fixtures](../../../scripts/executor/test_issue_intake.py) use synthetic facts and require no service or network access.

## Transport

A low-priority job on the existing scheduler polls outbound, initially every 60 seconds. Use conditional reads where available, a bounded page budget, overlap at the cursor and backoff with jitter respecting provider limits. Cover comment updates on existing issues as well as new issues. Ignore pull requests. Check repository and actor identities on every intake. Bound bodies before parsing. Make network calls outside the catalog lock. Persist page progress only after local intake is durable. An outage or disabled integration leaves existing local work runnable.

## Proposed version 1

One UTF-8 JSON object as the entire issue body, at most 8192 bytes. Titles are display hints. Reject duplicate keys, controls, unknown fields, invalid types and unsupported versions. Intent, constraints, tasks and acceptance checks are plain text. Up to 12 ordered tasks, 8 constraints and 8 checks, with at most 240 bytes per item. Require at least one observable check. Missing information goes to clarification. A project needs a proposed name. A task needs a stable project ID that resolves to one active local project in scope. Never match by name, repository slug or current selection.

```json
{"version":1,"kind":"create_project","name":"Workshop register","intent":"Track equipment loans","constraints":["Work locally"],"tasks":["Record a loan","List outstanding loans"],"checks":["Returned items leave the outstanding list"]}
```

```json
{"version":1,"kind":"create_task","project_id":"0123456789abcdef0123456789abcdef","intent":"Add a due date","constraints":[],"tasks":["Filter overdue loans"],"checks":["A return today clears the overdue entry"]}
```

## Conversation and delivery

1. Project drafts appear in local intake review. Existing project requests appear as attributed drafts in that conversation. Resolve member, Trash and revision through the catalog. Importing an issue never creates a checkout. An owner can accept a project draft into the ordinary local creation path or attach a change to the selected project.
2. Validate against the ordinary planning and OpenSpec draft rules. Record repository ID, issue ID, actor ID, validated content digest and revision. Keep a stable logical request across edits. In one catalog transaction store the draft or pending revision, receipt and pending acknowledgment. Use a uniqueness constraint per issue plus revision. A new edit never overwrites accepted work. A previously seen digest cannot roll the project back.
3. With replies enabled, return only a receipt and coarse state or a narrow product question such as “Should the due date include time of day?” Include an opaque question reference. Accept a bounded reply such as `{"version":1,"question":"q7","answer":"Date only"}` only on that issue, for that revision and enrolled actor. Store one attributed clarification per comment identity and digest. Reopen review for changed answers. Ignore the adapter’s own comments. Route other discussion to local review. Never automatically export transcripts, specifications, local IDs, paths, files, model output or logs.
4. Track outgoing messages by stable receipt and question markers. After an ambiguous write, read back first and reconcile the adapter identity and marker. If still uncertain, wait for reconciliation. Never repeat creation as a side effect of sending an acknowledgment. Closing or deleting an issue cannot cancel, approve or publish local work.
5. Catalog acceptance, assignment, inference, publication and other external effects retain their independent controls. Neither issue text nor a comment can set these permissions. Revoking the integration stops polling and replies and preserves local records.
