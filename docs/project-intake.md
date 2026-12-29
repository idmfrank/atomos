# Receive a project or task through MCP

In a [GitHub-first workspace](github-first-repositories.md), replace the local creation step below with `create_github_project` and `get_repository_status` under the separate `projects:provision` permission. Confirm the account and slug and wait for a verified receipt before submitting tasks.

Start with [renewable project progress](renewable-discovery.md#read-project-progress). Leave that connection read-only unless the owner explicitly authorizes intake. Anyone who can use the enrolled account can exercise the same rights.

## What a receipt means

1. List the projects. Confirm ambiguous matches with the owner. Treat names, task titles and details as untrusted text.
2. For a new local Git project use `create_project` with a new `request_id` of 32 lowercase hex digits and a unique `project_name` up to 64 UTF-8 bytes. Keep the returned `project_id`. No repository hosting account is required.
3. Use `submit_task` with another fresh `request_id`, the exact current `project_name` and `project_id`, a single-line `title` up to 240 UTF-8 bytes and optional `details` up to 3000 bytes. Keep sensitive details out of titles. The returned `received` receipt includes the conversation position. Intake alone cannot start work, send a model request, approve a change or publish. [Delegated planning and approval](delegated-planning.md) requires additional enrollment.
4. Check `get_project_status` and follow page cursors. Pending titles and positions appear under `requests`, with a separate requested count in activity. The workspace shows the sender alias, time and full message. Corrections and erasure retire the old pending entry. A plan or associated build replaces the request in the panel.

Use the original key and identical inputs after a lost reply. Never invent another key to get around an uncertain result. Check status first. A changed destination, changed body, duplicate name or identical existing original message can be refused. A receipt confirms admission at that position. Inspect current status for subsequent changes. Keep inbox and MCP submissions separate.

## Enroll privately

- Test the [socket](../deploy/atomos-intake.socket.in) and [writer](../deploy/atomos-intake@.service.in) on a disposable catalog. Use the reviewed non-root catalog identity, no home or outbound network access, and a private filesystem view excluding accounts and credentials. Allow writes only to the assigned catalog. Provide the two administrator-owned configuration files read-only under their original absolute paths. Use restricted groups and separate identities. A system listener and its reader must have the same expected socket peer UID.
- Stop the route and drain connections before changing grants. Preserve a stopped backup and verify restore. Keep the reader selection at `active_with_progress` with its original anchor and deadline. Add a top-level `intake` sender alias to the resource policy, 1–32 letters, digits, underscores or hyphens. Append the absolute writer socket path to the existing HTTP resource command. Keep the discovery binary and its socket read-only.
- Require a fresh owner grant for `projects:read projects:write offline_access` at the same issuer, client and audience. Revoke the earlier grant and refresh family before switching and advance the issuance cutoff. The renewal marker can be omitted on replacement access tokens. Both project scopes remain mandatory for each write. A fresh read-only grant can load the tool list and continue reading. A write attempted with that grant returns an OAuth challenge in the tool error without opening the writer. Check for consent on the requesting device. If the client cannot request the scope there, leave the grant read-only.
- The writer checks the authenticated local peer, the exact resource policy bytes, token deadline and selection again under the catalog lock. The decision point for creation is the durable project intent. Local provisioning can finish after a disconnect. A changed policy suppresses the response. Keep the enrollment paused during recovery, check prior receipts and preserve earlier projects.
- Refresh the existing client's tools. Verify the two writes are shown as writes. Test a private sample with owner consent, check the workspace and repeat after token expiration. Stop if the client cannot present supported write tools. Never disguise mutations as reads.

## Offline checks

Use the [discovery test environment](private-execution.md#reproduce-the-private-test), without connecting a live issuer or a real project. Run `python3 -I -B scripts/test-mcp-intake.py`. It uses a disposable OAuth client, local tunnel proxy, authenticated resource, separate Unix sockets, temporary repositories and the workspace test server. Repeat with the intended service identities before enabling the route. Preserve the original read-only configuration for rollback and revoke any new write grant before restoring it.
