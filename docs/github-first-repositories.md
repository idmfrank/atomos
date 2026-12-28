# GitHub-first repository provisioning (stage 1)

The [proposed change](../openspec/changes/github-first-repositories/proposal.md)
makes GitHub the source of truth for newly created hosted repositories.
The isolated provisioner in this stage is implemented and tested offline.
**It is not yet wired into AtomOS' project catalog, workspace, MCP or issue
intake.** Those paths still use their existing local-first behavior; do not
enable or advertise remote-first creation until the migration and acceptance
gates in the change are complete. No existing project is modified.

## Disposable offline tests

From the source root:

```sh
cd scripts/executor
python3 -B -m unittest -v test_github_provision.py
```

The fake GitHub transport asserts exactly one remote creation, verifies the
private main identity, simulates lost acknowledgment/reopen and conflicts, and
checks that the only persistent file is a private metadata ledger, not a
repository. No real GitHub API, credentials, model or local Git command is used.

## Operator pilot prerequisites

Do not use this pilot as an MCP or public shell endpoint. Preserve the existing
publisher and catalog grants. The trusted operator needs a separate reviewed
GitHub App user-access credential for the enrolled personal account. Check
GitHub's [Create a repository for the authenticated user](https://docs.github.com/en/rest/repos/repos#create-a-repository-for-the-authenticated-user)
permission requirements and grant only repository creation plus necessary
identity/ref read access, not broad existing repo administration. The credential
must identify the configured account with GET /user. Do not add this entitlement
to the existing publication app without a separate review. No live credential
or repo creation has been exercised by this change.

Create a private, owner-only state directory (0700) **outside any checkout**.
Provisioner state records status and identity only, not Git files. Prepare a
protected administrator-reviewed JSON policy (0400 or 0600) containing only:
```json
{"owner_login":"example-owner","owner_id":123,"enabled":false}
```
Replace the example identity with independently verified account metadata.
Keep disabled until the exact pilot slug and private repo creation have been
approved. Configure an expiring credential as its own protected file (0400
or 0600) through the operator's credential manager; never put token values
in arguments, project files or chat. The account's default branch must be
main. The first-stage CLI intentionally does not rename branches, manage
repository access or automatically change app installation grants.

The trusted local owner can invoke:
```sh
python3 -I -B /path/to/github_provision.py \
  --policy /protected/policy.json --state /private/provision-state \
  --credential /protected/credential create REQUEST_ID APPROVED_SLUG
```
Use one fresh random 32-character lowercase hex ID for the reviewed creation
intent and save it. Use the original ID with `status` (no credential required)
or `reconcile` (credential required, readback only); do not invent a new ID for
an uncertain response. Repeated create returns the saved receipt without a
new POST. A known conflict is never adopted; use explicit separate enrollment
to link an existing remote. The initial GitHub-generated README and creation
marker contain no local project data. The marker is needed if acknowledging
the POST fails. Preserve it and don't recreate that name until reconciliation.

A `verified` receipt identifies the owner/name, repository ID, private visibility,
main and observed initial commit. A `blocked`, `conflict` or `unknown` receipt is
not a verified project; stop and inspect it. Unknown creation requires
readback, not retry, local fallback or remote deletion. A disabled policy
prevents a new creation; previously claimed uncertainty may be reconciled
read-only under the same bound identity. Do not expose the credential to the
MCP resource or local task worker.
