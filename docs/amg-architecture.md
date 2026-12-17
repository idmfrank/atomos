# AtomOS Memory Graph

Local temporal knowledge graph backed by SQLite/FTS5 through typed Rust interfaces. [Roadmap](agent-roadmap.md) | [Architecture](architecture.md).

## Implemented

Owner-scoped identity, entities, typed facts/relationships, source IDs, revision history, exact recall, scoped graph/FTS retrieval and ranked bounded context. Transactional correction/forgetting, integrity checks, explicit migrations, logical export/restore and search rebuild. The maintenance conversation remains read-only. The [project command](project-memory.md) uses one graph per project for notes, decisions, work and a selected handoff. The [sample workspace](ssh-workspace.md#project-memory) keeps its report assessment and reviewed summary rule in a separate graph. Neither command imports chat history or automatically consolidates records.

Keep values on stdin, not shell arguments. Parameterized SQL, application-controlled queries, bounded traversal and short transactions. Never hold a transaction across inference or external actions. Models cannot author SQL or gain tool permissions through facts.

## Project notes

The [project command](project-memory.md) opens a separate graph per project. It uses a project entity and one text assertion per key. The read-only field index reads the current keys, revisions and insertion generation in one transaction. The generation uses the assertion sequence and survives deletion. Creating a note checks the generation again inside the write transaction. Corrections and deletion compare the selected revision in their own transactions. No schema change is needed.

The [structured record commands](project-memory.md#decisions-and-unfinished-work) store decisions and work under separate graph subjects. Each current value is one validated JSON text assertion. Older stores gain each subject on its first insertion. An empty subject after an interruption is safe to reuse. The note index stays separate. One project generation protects insertions across all subjects. Lists validate record types and revisions under the project command lock before returning keys. Sources are owner references, separate from the graph's local source IDs and verified task evidence.

## Private specification drafts

[Selected project operations](project-specifications.md) use the `specifications` subject. One versioned JSON assertion stores source and draft within 1024 bytes. The project lock protects selection, quota and scope checks. An empty subject can survive an interrupted first insert. A schema migration is unnecessary. Correction and forgetting check the project assertion sequence and current revision in the write transaction. Forgetting preserves the sequence while removing the selected history, unshared provenance and search entries. The next insertion gets a new revision.

The logical export includes retained history and sequence values. Recovery rebuilds current search entries and verifies the graph and draft index before publishing. An old export can retain forgotten facts. Reconcile it separately. [Owner review](conversation-review.md) uses a separate `spec-reviews` subject with the same key. A decision compares the full basis fact, insertion generation and previous review revision in the write transaction. The review digest also covers the private scope and complete document. A later edit makes the previous decision historical. Only the review command projects a decision onto a current revision. Raw search hits can refer to earlier decisions. Forgetting the draft removes both histories in one transaction. Future work links must also observe revision changes and deletion. No draft supplies execution authority.

## Draft interchange and archive

The [interchange command](draft-interchange.md) follows at most 32 predecessor references using exact owner, subject, predicate and assertion ID. Missing, archived or out-of-order ancestors invalidate the base. Preview creates no graph staging records. Apply checks the private target and uses the existing generation and revision guard. An archived draft uses version 2 of the same document shape. Reactivation writes a fresh version 1. The graph schema is unchanged. Review history remains on its original revisions until explicit forgetting.

## Specification work links

[Work links](specification-work-links.md) occupy a dedicated `spec-work-links` subject. Each unique pair uses a predicate derived from the work and draft revisions and a canonical JSON value containing those two numbers. A link has its own assertion revision. The project lock protects endpoint checks through insertion. Graph writes compare generation and absence or the exact link revision. Reads resolve both indexes and check open state. Forgetting an endpoint leaves a stale numeric reference until explicit unlink. Backup and recovery validate link structure and preserve stale references.

## Criterion evidence

Each [sample evidence link](criterion-evidence.md) is an immutable assertion under `criterion-evidence`. The predicate hashes the canonical record with a version prefix. The value binds a draft revision and digest of the scoped, versioned document to a worker proof. That proof includes a digest of the private source identifiers, task ID, times, verifier, receipt binding and fixed observations. Neither the original key nor the draft text is copied. A changed draft leaves a stale reference. Forgetting a draft does not withdraw its separate evidence record. Reconcile these links and backups independently. Logical recovery checks structure and current document bindings offline. Only an explicit worker recheck confirms a result.

## Session selection

The optional [specification handoff](specification-handoff.md) stores only draft and open work revision numbers in `spec-handoff` under `selection`. Saving and clearing compare generation and selection revision. The read intersects those references with the caller's disclosure list before reporting changes. A later decision can be shown for the same draft. Editing or forgetting a draft leaves an unresolved number until the owner replaces or clears the selection. Recovery validates the selection and retains its revision baseline.

A dedicated graph subject stores one selection using only decision and work revision numbers and the proposed next revision. The [handoff](project-memory.md#session-handoff) resolves those numbers against the current per-subject indexes under the project command lock. It reads no history. A correction or deletion removes the old revision from the current index. No saved copy of a key, source or record body can reappear through this selection. Numeric references may remain until the selection history is cleared. A stale backup could restore both a record and a selection. Review them before reuse.

## Reviewed improvement

The [sample outcome proposal](ssh-workspace.md#learning-from-a-verified-outcome) occupies its own predicate on the sample subject. An empty slot uses the graph generation. Subsequent transitions and deletion require the current revision. The source is a verified procedure receipt, independent of the owner assessment. Forgetting either property does not delete the other. The project handoff cannot reference or approve this rule.

## Project assessment

Each new sample workspace initializes its own graph. One subject and predicate hold a typed record with a task reference, verification times, project binding and assessment. The graph records each explicit write as a local source. The response distinguishes a verified observation from an owner correction. No task key or transcript is stored in the graph.

The assertion sequence supplies an empty-store generation. A guarded save checks it and the absence of a current fact within the same write transaction. Correction and deletion require the current revision. Deletion removes all revisions for the property and uses the existing search and source cleanup triggers. The sequence survives deletion, so an earlier save cannot silently repopulate memory. This protection assumes the current store. Restoring a stale backup can roll back the sequence and remains outside the guarantee.

## Learning target

Start with explicit, project-scoped assertions and verified outcomes. Keep a task reference, owner, timestamp, confidence, sensitivity, expiry and derivation for each candidate. Retrieve only facts relevant to the current goal. Repetition cannot promote content into instructions.

Memory classes: identity/configuration, bounded working state, selected episodes, semantic assertions, evaluated procedures and commitments. These are targets, not a claim that every class is implemented. New observations can corroborate/propose facts; conflicts and uncertainty remain visible, with no silent permission grants.

The [MVP contract](mvp-contract.md#learning-observation-and-retention) specifies candidate/confirmed evidence, default retention, pause/purge/forget behavior and test gates A08 and A09. These automatic-learning controls are requirements, not current AMG functionality.

## Retention and correction

Provide inspect/correct/forget, pause-learning and purge-evidence. Propagate deletion through derived summaries, graph links, indexes and caches. Define backup retention/restore so forgotten facts do not silently return. Logical deletion is not forensic SSD/backup erasure.

Exclude credentials and unrelated payloads; no automatic full-transcript or unrelated data archive. Verify deployment capacity/free space privately before quotas; keep the inventory out of public artifacts. Reserve recovery headroom; pause ingestion under contention/disk pressure.

## Compatibility and disclosure

Keep required schema/migration/integrity code for existing stores. Legacy grant tables and retirement triggers are internal compatibility state. Do not rewrite owner stores during cleanup. Private graph data needs explicit disclosure policy and complete request binding before egress. [Resources](resource-budget.md), [security](threat-model.md).
