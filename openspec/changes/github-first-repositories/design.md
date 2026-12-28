# Design

## Authority and lifecycle

An operator enrolls exactly one GitHub personal account by canonical login and
numeric owner ID; no caller-supplied target account, organization, hostname,
arbitrary JSON API path, or credential. The creation adapter receives only a
normalized repo slug and exact approved idempotency key. Display labels can
remain independent of the stable repository name. Validate names, show the
chosen slug if ambiguous, default private, initialize on GitHub with main
and the generated initial README. No content from the local project or task
history is sent.

Use the GitHub REST endpoint POST /user/repos and explicit private/auto_init
parameters. Verify the credential's owner with GET /user, require the separate
repository-creation entitlement and read permissions needed for identity and
the initial ref. Use a scoped, expiring GitHub App user-access token supported
by the endpoint, enrolled separately from the publisher. Do not assume the
current per-repository installation token can provision. Store credentials
only in protected local/systemd credential storage, never in the catalog,
project, worktree, command arguments, MCP output, or logs. If the token lacks
a required permission, fail closed rather than broadening existing grants.
The account's default branch setting must be main; hold on a mismatch rather
than rename it or create a replacement repository automatically.

A private creation ledger binds a request ID to owner, slug and deterministic
remote correlation marker; name conflicts never attach. Commit an attempted
claim before sending, issue exactly one POST, and on ambiguous response
permit readback only. Confirm the response and independent readback of owner
ID, repository ID, canonical owner/name, marker, private visibility, and main
commit. The marker is stored as the description of the new private repository
for safe recovery; don't alter it or recreate a name while reconciliation
is pending. Do not send the raw request ID, project brief or other private
content. A known 201 repository ID is pinned across subsequent reads.
No automatic delete, rename, retry, publish or reassignment.
The first stage implements this local operator-invoked adapter and tests it
with an offline fake; it does not change existing MCP intake or grant authority
to run the adapter remotely.

## Catalog integration (next stage)

1. Add remote-backed creation state/version with durable request intent, pending
   provision and remote identity records. Keep the old schema and ID unchanged
   for legacy records. Do not pretend a remote identity is a verified local
   checkout or write placeholders into local Git fields. Catalog commands need
   explicit support for a remote project even when no checkout exists.
2. Network-isolated intake writes one pending creation request and returns a
   durable receipt. A separately enrolled outbound broker claims only approved
   requests and calls the adapter. No inbox/MCP text is authority. Its bounded
   result is imported under the catalog lock only if policy, owner, request,
   slug and receipt still match. Verify request scope at the durable claim and
   again before recording a result; expired/revoked requests cannot create a
   new repository. Allow read-only reconciliation of an already sent request.
   Keep task submission/planning blocked until verification is recorded.
3. Route all new hosted projects from workspace, MCP and issue inbox through
   this same state machine. Expose pending/verified/blocked/unknown separately
   in status. Preserve display name and identity selection. If no credential
   or remote access, do not fall back to local create. Audit every transition.
4. For a verified hosted project, a worker may fetch a pinned commit to a
   private disposable worktree only after the task review permits it. Protect
   filesystem and process isolation, never expose provider or creation tokens
   to that checkout, and validate repo ID, visibility, exact base and policy
   independently. Any remote drift requires a fresh review. Delete only
   worker-owned disposable artifacts after terminal evidence has been retained.
   No permanent bare origin, implicit git init, shared credential/helper,
   unreviewed push or merge.
5. Keep branch delivery and merge evidence in the existing separate publication
   pipeline; extend it for hosted starting points rather than weakening its
   base/lease, approval or scope checks. Treat a failed or stale remote access
   as blocked. Don't change existing local projects or link automatically.

## Rollout and recovery

Use a stopped backup including current catalog and repository objects. Test new
schema in a disposable copy and roll back by restoring compatible binaries and
the matching saved catalog, preserving out-of-band creation receipts for
reconciliation. Never delete a remote repository during rollback. Revoke
the provisioner independently. Test no-credential, denied permission,
conflicting existing slug, duplicate requests, lost POST acknowledgment,
restart, changed owner/repo identity, public visibility, default-branch error,
and independent branch readback.

The release gate is a fresh owner-approved private remote-only acceptance:
one creation, zero local Git directories during creation, exact GitHub
repository ID and main commit, reopen project metadata, then one separately
authorized bounded task fetch in a disposable checkout. Preserve all
existing local projects and verify no implicit publication or inference.
