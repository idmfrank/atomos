# Security and authority

Current boundaries and target controls, not production security certification. [State](../PROJECT_STATE.md) | [Roadmap](agent-roadmap.md).

[The MVP contract](mvp-contract.md) defines approved task scope, bound external approval, privileged confinement, protected recovery and acceptance gates. No standing external grant is activated by writing it.

## Owner authority

Standing authority covers local files, processes, services and administration on the dedicated device. Routine authorized work should not prompt repeatedly. Mediate administration through a narrow executor; web must not run as root. Protect SSH, cancel and recovery. Content/model output cannot expand permissions.

External effects include outbound disclosure/requests, package downloads, Git pushes, messages, purchases, remote mounts/databases and cloud changes. Require destination/effect/data/cost approval or bounded standing policy. Approved SSH and configured authenticated LAN browser traffic need no per-packet prompts. Validate subprocess, DNS, redirect and privilege bypasses. Unrestricted root bypassing checks is not confinement.

## LAN browser implementation and deployment gates

Explicit LAN address/subnet restrictions verified for IPv4/IPv6; no public forwarding, tunnel or reverse proxy. HTTPS with trusted local certificate arrangement, owner login, protected sessions/cookies, CSRF and Host/Origin checks. Authorize streams/mutations; render output as untrusted text. No secrets in URLs/logs. Reconnect must not duplicate actions.

The [HTTPS/PAM implementation](lan-web.md) enforces explicit peers, Host/Origin, bounded owner authentication, protected sessions and CSRF. It runs as the configured local OS owner and grants no sudo/administrative authority; opt-in file tools use their separate scoped executor. Existing sessions expire within 15 minutes; account changes apply at the next login. PAM helper privileges, trusted host certificates, actual firewall exposure and boot/session operation require device qualification. Mutual TLS is not enabled. No owner password is used by automated tests.

## Learning and observation target

Separate untrusted evidence, inferred assertions and confirmed knowledge. Preserve provenance/confidence/derivation and correction. Bound capture buffers/queues/CPU/disk/privileges, expose drops and pause on pressure. Configure packet scope/exclusions; no credentials, TLS interception or assumed whole-LAN visibility. Other-device/network changes require external authorization.

Deletion accounts for derived knowledge, indexes, caches and backups. Restore cannot silently resurrect forgotten facts. Memory does not grant execution/export authority. Private observations stay local unless approved for disclosure.

## Implemented boundaries and limits

Bounded local/mock CLI; local-only history. The separate [synthetic task store](task-runtime.md) has owner/policy binding, an OS-released exclusive SQLite lease, bounded state inspection, explicit recovery before mutation and fail-closed persistence errors. It grants no real tool or external authority. The worker supplies monotonic-anchored time, bounded commands, quiescent shutdown and fixed-recipe continuation checks; underlying Runtime caller timestamps remain rollback-checked but not authenticated. AMG owner scope, typed queries, private directories, explicit writes and migration/integrity checks. Offline admission conservatively retains unknown usage. The owner unlocks the encrypted vault. [Registration continuity](owner-auth.md#returning-account-on-a-new-host) requires private authenticated transport and trusted endpoints. The short-lived encrypted file contains sensitive account identifiers. Its holder with the destination passphrase could replay it into another new directory before expiry. It conveys no session tokens or spending authority. Keep the original ledger authoritative, refuse mismatched identity, and verify current usage separately. The [transport rehearsal](inference-architecture.md#offline-provider-exchange) accepts only an in-memory peer, never a URL or credential. Test certificate roots and placeholder authorization are confined to this fixture. Peer text, headers and errors are untrusted. The adapter emits typed results, counts and a hashed reference. The separate [owner command](owner-auth.md#one-use-qualification) trusts a reviewed local installation and clean interactive shell. Only its fixed HTTPS operation receives the access token. The Rust decoder receives bounded response bytes on stdin with an empty environment. Approval is local to one returning store. Other installations, restored snapshots, account type, provider settings and allowance are outside its enforcement. Stop if those checks are uncertain. Preserve the complete journal and any stale lock for private recovery. Treat an untyped response as untrusted bytes. Only the bounded, model-bound decoder can release an outcome and counts. Project inspection, decoder failure and header checks into a fixed vocabulary before persistence or display. Bound event counts, discard unrecognized labels and omit payload bytes, process errors and provider text. Never use a format hint or end marker as proof of completion. Generate a fresh unrelated support UUID for each owner review. Never derive it from the host, identity or prompt, or count it as provider evidence. Omit unrecognized diagnostic fields and never echo header values. The [optional diagnostic](owner-auth.md#separate-media-diagnostic) uses separate authenticated records. Neither approval can be reused for the other. [Stream checks](inference-architecture.md#stream-check-policy) bind the closed history and a fixed local ceiling to each single-use decision. A missing receipt after consumption blocks further tests. Keep all journals together through recovery. A local limit cannot detect wholesale rollback or a cloned store. Never restore a snapshot to gain another attempt.

Trusted filesystem/process ownership is assumed. Same-UID/root tampering, rollback and physical access are not solved. Private-memory encryption/key recovery and aggregate quota remain unqualified. Hosted fixtures exercise browser security. Device-load execution, administration, learning/capture, provider controls and full deployment acceptance remain unqualified. No credentials, private prompts/facts, payloads or raw provider errors in logs.

## Tests

Denied/duplicate/stale actions, poisoned observations, unsafe paths/mounts, egress/privilege bypass, browser protections, cancellation, crash reconciliation, disk pressure, corruption, deletion and recovery. Use disposable hosts/synthetic data; no private vault or live inference in CI.

## Local tool candidate

The [bounded executor](local-tools.md#kernel-boundary) enforces per-process filesystem and syscall authority. It rejects inherited capabilities/root, unsafe stdio/extra descriptors, remote filesystems, special files and scope-crossing paths. Hosted privileged fixtures use isolated mount namespaces and disposable data. Kernel enforcement is mandatory; no sandbox fallback exists. Its direct library is not a security boundary.

[Opt-in task/web integration](durable-local-tasks.md) commits scoped intent, pins the admitted executable, drops child capabilities/inherited handles, supervises cancellation and independently verifies real effects before completion. Scope mismatches, missing receipts and uncertain state never authorize replay. Actual deployment remains separately reviewed. Tool replies are data and cannot authorize another action. Advisory leases and hashes do not solve same-UID/root tampering or concurrent external writers. Administrative and external approval enforcement remain unimplemented.

Local workspace registration rejects owner-home/standard SSH scopes and overlap with task storage, web configuration, certificates/keys and tool/web executables. A registered file workspace cannot rewrite the coordinator lease, execution configuration or protected release files through its typed operations. This does not replace trusted operator configuration or same-UID/root assumptions.

## Command boundary and planned provider checks

The [shortfall fixture](durable-local-tasks.md#offline-shortfall-candidate) tests arithmetic on synthetic counts. It relies on separately supplied batch evidence. A correct sum cannot establish record identity or authorize a read, write or send. The worker accepts no count operation. The observation replay compares untrusted suggestions against a fixed synthetic key. Only the key supplies calculator arguments. Neither a matching suggestion nor a replay fingerprint is evidence of owner authorization.

The [sample report command](durable-local-tasks.md#sample-report-command) accepts no caller-supplied file arguments. The coordinator checks the whole goal against the worker’s fixed registry entry before dispatch. No browser or scripted input can add an entry or widen the read. The isolated tool pins a fixed workspace file and requires an exact match with the synthetic report before returning evidence. Unknown contents cannot supply instructions or appear in the report output. Other explicitly selected workspace actions remain available to the authenticated owner.

The local worker binds each report decision to the store owner, task, agent, command, workspace, executable, policy and limits. The browser cannot assert an identity or grant. An agent ID is an audit label with no independent login or bearer authority. A stale or substituted grant cannot authorize a new read. The [private binding](durable-local-tasks.md#report-identity-and-policy) relies on the existing store and process trust boundary. Its digest does not authenticate a database against a same-UID writer. No owner name, private scope, submission key, prompt or file contents appear in the policy projection.

The [scripted provider](inference-architecture.md#scripted-report-proposals) receives a fixed scenario and has no tool handle. A typed proposal alone grants no authority. The worker checks the declared command, proposed resource and task binding before executing the fixed sample read. An invalid proposal or a substituted resource cannot fall back to a direct action. Simulation text never establishes verification.

The [accounting exercise](inference-architecture.md#offline-task-attempts) trusts synthetic terminal counts supplied by its test driver. Browser content and model output cannot supply that evidence. The simulation does not open private replay journals or authorize any external action. Live settlement must verify the account and provider request identity before releasing a hold.

A model proposal cannot expand the task scope. Revalidate the exact destination, payload, expiry and remaining allowance before a follow-up request. A permission to read locally cannot authorize sending the result externally. See [inference controls](inference-architecture.md).
