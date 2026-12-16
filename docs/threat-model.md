# Security and authority

Current boundaries and target controls, not production security certification. [State](../PROJECT_STATE.md) | [Roadmap](agent-roadmap.md).

[The MVP contract](mvp-contract.md) defines approved task scope, bound external approval, privileged confinement, protected recovery and acceptance gates. No standing external grant is activated by writing it.

## Owner authority

Limit work to the current owner goal and registered scope. Keep routine authorized actions free of repeated prompts. Protect SSH, cancellation and recovery. A shell session can exceed application privileges and must never stand in for worker policy.

External effects include outbound disclosure/requests, package downloads, Git pushes, messages, purchases, remote mounts/databases and cloud changes. Require destination/effect/data/cost approval or bounded standing policy. Approved SSH transport does not authorize exporting arbitrary data to chat. Validate subprocess, DNS, redirect and privilege bypasses. Unrestricted root bypassing checks is not confinement.

## Chat and SSH boundary

Use a trusted connection to the approved OS account. The [workspace command](ssh-workspace.md) maps the OS user and private project directory to a store owner. Both Unix socket peers check kernel credentials. The caller must still select a trusted installation and private directory. Other processes with the same UID can access that user's data. Scope and key are identifiers, never independent authorization. Require bounded typed input, a current scope and an idempotency key. Never evaluate model-generated shell text as a worker command. Read-only result queries must reject foreign IDs and redact secrets and unrelated evidence.

A disconnected session cannot approve a new effect. Record ambiguity and wait. Returning evidence to chat is a disclosure. Minimize it to the approved task and do not copy vault contents, credentials, raw logs or entire graphs. Treat all retrieved text as untrusted. No inbound application endpoint or automatic model contact is required.

The [project command](project-memory.md) requires a trusted private root and the owner's non-root OS identity. The graph binding detects mistaken project selection and the scope identifies the initialized store. An owner process can bypass the command or restore old data. Keep writes exclusive to this interface and treat backup rollback separately. Key names and values are private, unverified data. Review any disclosure to a chat session separately. Never execute recalled text.

Only the compiled [sample procedure](ssh-workspace.md#reusable-procedure) is callable. Reject unknown selectors, input changes, extra authority and reuse of a direct submission key. Check the current owner, scope, policy, limits and tool binding before execution. Changing an assessment cannot alter these checks or enqueue work. A verified receipt describes the completed read, even if the source later changes.

A [scheduled authorization](ssh-workspace.md#scheduled-checks) binds one generation, owner, workspace, executable, capability policy, limits, procedure and timing. Only the worker clock can trigger an occurrence. No request can backdate a new schedule or supply a shell command. Changed authority stops the series. Treat clock changes, rollback and cloned stores as recovery events. Never operate two copies of an active schedule.

Treat a [review draft](ssh-workspace.md#review-before-sharing) as private to the owner. Select exactly one source and recheck the project, stored authority and applicable evidence. Use fixed wording and closed assessment labels. Never echo identifiers, timestamps, requests, paths, tool output or raw graph records. Reject destination, message and approval fields. Returning a draft to a chat-connected caller requires prior owner authorization for that disclosure.

The [project assessment](ssh-workspace.md#project-memory) accepts a closed set of labels. Reject extra fields in requests and saved records. Never interpret a retrieved value as a command. Recheck the original direct or procedure task, current project binding, verified action, completion time and exact sample receipt before recall or correction. Allow deletion by current revision even if a source is lost. Keep the memory directory outside the file tool's root.

## Learning and observation target

Separate untrusted evidence, inferred assertions and confirmed knowledge. Preserve provenance/confidence/derivation and correction. Bound ingestion and storage. Pause under pressure. Keep unrelated content out of memory.

Deletion accounts for derived knowledge, indexes, caches and backups. Restore cannot silently resurrect forgotten facts. Memory does not grant execution/export authority. Private observations stay local unless approved for disclosure.

## Implemented boundaries and limits

Bounded local/mock CLI; local-only history. The separate [synthetic task store](task-runtime.md) has owner/policy binding, an OS-released exclusive SQLite lease, bounded state inspection, explicit recovery before mutation and fail-closed persistence errors. It grants no real tool or external authority. The worker supplies monotonic-anchored time, bounded commands, quiescent shutdown and fixed-recipe continuation checks; underlying Runtime caller timestamps remain rollback-checked but not authenticated. AMG owner scope, typed queries, private directories, explicit writes and migration/integrity checks. Offline admission conservatively retains unknown usage. The owner unlocks the encrypted vault. [Registration continuity](owner-auth.md#returning-account-on-a-new-host) requires private authenticated transport and trusted endpoints. The short-lived encrypted file contains sensitive account identifiers. Its holder with the destination passphrase could replay it into another new directory before expiry. It conveys no session tokens or spending authority. Keep the original ledger authoritative, refuse mismatched identity, and verify current usage separately. The [transport rehearsal](inference-architecture.md#offline-provider-exchange) accepts only an in-memory peer, never a URL or credential. Test certificate roots and placeholder authorization are confined to this fixture. Peer text, headers and errors are untrusted. The adapter emits typed results, counts and a hashed reference. The separate [owner command](owner-auth.md#one-use-qualification) trusts a reviewed local installation and clean interactive shell. Only its fixed HTTPS operation receives the access token. The Rust decoder receives bounded response bytes on stdin with an empty environment. Approval is local to one returning store. Other installations, restored snapshots, account type, provider settings and allowance are outside its enforcement. Stop if those checks are uncertain. Preserve the complete journal and any stale lock for private recovery. Treat an untyped response as untrusted bytes. Only the bounded, model-bound decoder can release an outcome and counts. Project inspection, decoder failure and header checks into a fixed vocabulary before persistence or display. Bound event counts, discard unrecognized labels and omit payload bytes, process errors and provider text. Never use a format hint or end marker as proof of completion. Generate a fresh unrelated support UUID for each owner review. Never derive it from the host, identity or prompt, or count it as provider evidence. Omit unrecognized diagnostic fields and never echo header values. The [optional diagnostic](owner-auth.md#separate-media-diagnostic) uses separate authenticated records. Neither approval can be reused for the other. [Stream checks](inference-architecture.md#stream-check-policy) bind the closed history and a fixed local ceiling to each single-use decision. A missing receipt after consumption blocks further tests. Keep all journals together through recovery. A local limit cannot detect wholesale rollback or a cloned store. Never restore a snapshot to gain another attempt.

Trusted filesystem/process ownership is assumed. Same-UID/root tampering, rollback and physical access are not solved. Private-memory encryption/key recovery and aggregate quota remain unqualified. Device-load execution, administration, learning, provider controls and full deployment acceptance remain unqualified. No credentials, private prompts/facts, payloads or raw provider errors in logs.

## Tests

Denied/duplicate/stale actions, poisoned observations, unsafe paths/mounts, egress/privilege bypass, session isolation, cancellation, crash reconciliation, disk pressure, corruption, deletion and recovery. Use disposable hosts/synthetic data; no private vault or live inference in CI.

## Local tool candidate

The [bounded executor](local-tools.md#kernel-boundary) enforces per-process filesystem and syscall authority. It rejects inherited capabilities/root, unsafe stdio/extra descriptors, remote filesystems, special files and scope-crossing paths. Hosted privileged fixtures use isolated mount namespaces and disposable data. Kernel enforcement is mandatory; no sandbox fallback exists. Its direct library is not a security boundary.

[Opt-in task integration](durable-local-tasks.md) commits scoped intent, pins the admitted executable, drops child capabilities/inherited handles, supervises cancellation and independently verifies real effects before completion. Scope mismatches, missing receipts and uncertain state never authorize replay. Actual deployment remains separately reviewed. Tool replies are data and cannot authorize another action. Advisory leases and hashes do not solve same-UID/root tampering or concurrent external writers. Administrative and external approval enforcement remain unimplemented.

Enforce disjoint workspaces and control data. Keep home, SSH, protected releases, stores, secrets and deployment configuration outside registered roots. Validate these paths in the trusted caller as well as the tool. Same-UID or root compromise remains outside this guarantee.

## Command boundary and planned provider checks

The [shortfall fixture](durable-local-tasks.md#offline-shortfall-candidate) tests arithmetic on synthetic counts. It relies on separately supplied batch evidence. A correct sum cannot establish record identity or authorize a read, write or send. The worker accepts no count operation. The observation replay compares untrusted suggestions against a fixed synthetic key. Only the key supplies calculator arguments. Neither a matching suggestion nor a replay fingerprint is evidence of owner authorization.

The [sample report command](durable-local-tasks.md#sample-report-command) accepts no caller-supplied file arguments. The coordinator checks the whole goal against the worker’s fixed registry entry before dispatch. No client or scripted input can add an entry or widen the read. The isolated tool pins a fixed workspace file and requires an exact match with the synthetic report before returning evidence. Unknown contents cannot supply instructions or appear in the report output. Other explicitly selected workspace actions remain available to the authenticated owner.

The local worker binds each report decision to the store owner, task, agent, command, workspace, executable, policy and limits. Callers must never accept identity or grant fields from a proposal. An agent ID is an audit label with no independent login or bearer authority. A stale or substituted grant cannot authorize a new read. The [private binding](durable-local-tasks.md#report-identity-and-policy) relies on the existing store and process trust boundary. Its digest does not authenticate a database against a same-UID writer. No owner name, private scope, submission key, prompt or file contents appear in the policy projection.

The [scripted provider](inference-architecture.md#scripted-report-proposals) receives a fixed scenario and has no tool handle. A typed proposal alone grants no authority. The worker checks the declared command, proposed resource and task binding before executing the fixed sample read. An invalid proposal or a substituted resource cannot fall back to a direct action. Simulation text never establishes verification.

The [accounting exercise](inference-architecture.md#offline-task-attempts) trusts synthetic terminal counts supplied by its test driver. Client content and model output cannot supply that evidence. The simulation does not open private replay journals or authorize any external action. Live settlement must verify the account and provider request identity before releasing a hold.

A model proposal cannot expand the task scope. Revalidate the exact destination, payload, expiry and remaining allowance before a follow-up request. A permission to read locally cannot authorize sending the result externally. See [inference controls](inference-architecture.md).
