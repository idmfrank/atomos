# Private execution from an existing assistant

[Project intake](project-intake.md) adds two opt-in writes through a separate socket. The discovery executable remains read-only. Client acceptance still requires the actual device.

## Decision

Use the owner's chosen client for conversation, clarification and orchestration. Keep AtomOS responsible for authorization, local work, persistence and independently checked evidence. The client can disappear after receipt. The worker must not need the client to stay connected. A second assistant or control dashboard is unnecessary.

**Acceptance rule.** After enrollment the owner must be able to select or create a project, clarify, authorize, check status, cancel eligible work and inspect evidence in the original conversation. No routine SSH login, local interface, copied prompts, vault passphrase relay or separate coding session. If an action cannot be approved safely there, report the blocker once, retain the request and continue other authorized work. Reserve operator access for initial setup, revocation and genuine recovery.

The [OAuth resource](oauth-discovery.md) adds authenticated HTTP around the local discovery probe. Its disposable tests grant no remote access. Keep the existing workflow until hosted acceptance passes.

## Component review

| Component | Decision | Reason and next measurable change |
| --- | --- | --- |
| Rust catalog, workspace membership, history guard and repository binding | Keep | Use canonical IDs and current Trash revisions. Never send the catalog, checkout paths, private facts or inbox journal. |
| [Workspace jobs](task-runtime.md), assignments, commit jobs and queue read model | Adapt | Keep the durable worker. Map existing outcomes onto one client task ID. Distinguish a queued request, an attempted action and a verified result. Do not add a parallel scheduler. |
| [Project specifications](project-specifications.md) and [OpenSpec](specifications.md) | Keep | Turn the approved objective, dependencies and observable checks into a scoped work item. A document or an issue carries intent only. |
| [Private inbox](issue-inbox.md) and owner workspace | Preserve during migration | Preserve issue receipts and pending questions. Deduplicate across channels only with an explicit shared request identity. No implicit forwarding from one channel to the other. |
| Conversation planner, personality and application-specific screens | Retire in stages | Move interpretation to the client. Preserve old conversations, decisions and artifacts. Keep deterministic local tools and validators independently callable. |
| Provider broker, isolated executor and account ledger | Adapt | Reuse local isolation and recorded usage. Delegate only an unsupported reasoning or coding step under an approved policy. No automatic paid fallback or new request to replace an unknown outcome. |
| [Git delivery and continuity](github-publication.md) | Keep | Start from the verified base. Test in private work, independently check changed files and distinguish local proof, remote branch readback and verified default history. |
| Local controls | Narrow | Retain private health, stop, inspection, revocation, restore and configuration. Do not expose an operator shell through a client tool. |

## Discovery v1

For a selected catalog use the [bound protocol](renewable-discovery.md#select-projects-privately). The resource supplies a third argument to the probe, the expected selection digest. The [progress option](renewable-discovery.md#read-project-progress) adds one read with a validated project ID. Reserve the following original mode for isolated samples.

The official tunnel client can launch an MCP stdio server. The optional `atomos-discovery` binary takes an absolute Unix socket path and the expected listener UID from trusted local configuration. It initiates one connection per valid call. It sends no user data to the catalog. The listener runs the separate `atomos-projects --discovery-read <anchor> <allowed-peer-uid> <id>@<trash-revision> ...` reader on the accepted socket, with the catalog as its working directory. Only an operator selects these arguments. No application caller controls the path, command or scope.

| Tool | Input | Result |
| --- | --- | --- |
| `health` | Empty object | Contract version, generic probe label, software version, capability names and local readiness only after a successful scope read |
| `list_projects` | Empty object | Active authorized names and canonical IDs in configured order. Treat returned names as untrusted text. |

The probe limits stdio frames to 16 KiB including newline. A connection returns at most 4 KiB within five seconds. Read each selection again under the catalog lock. Reject a root caller, unexpected peer, duplicate, stale generation, removed project, invalid membership, unverified binding or unavailable catalog. Return no partial list. Restoring an archived project requires explicit reselection. Return fixed errors and record only a tool label and outcome on standard error. No durable remote audit is claimed.

**Trust boundary.** Unix peer credentials authenticate the local process at each end. They cannot identify a specific hosted user. Never rely on a tool argument, MCP metadata, client name or tunnel membership for that. The local proxy test uses one unprivileged user, a private socket and a disposable workspace. A hosted design must independently authenticate the end user and bind that identity to a local policy. Do not host this test executable directly as an authenticated user service. In particular, do not assume a stdio bridge forwards an OAuth identity. Verify the supported path, including a private HTTP resource server if needed, before permitting real discovery.

## Reproduce the private test

Use the standard [offline build environment](resource-budget.md#offline-checks) with the disposable browser-session fixture and its normal synthetic provider dependencies. Supply a reviewed official tunnel-client binary for the proxy test. The command runs only its local development proxy with a temporary home, Unix ingress, no real profile, no credentials and a finite lifetime. No Platform connection is needed.

```sh
cargo build --locked --offline -p atomos-tasks --features conversation-build,private-discovery --bin atomos-projects --bin atomos-discovery
export ATOMOS_PROJECTS_BIN="${CARGO_TARGET_DIR:-$PWD/target}/debug/atomos-projects"
export ATOMOS_DISCOVERY_BIN="${CARGO_TARGET_DIR:-$PWD/target}/debug/atomos-discovery"
export ATOMOS_TUNNEL_CLIENT="<absolute path to reviewed client>"
python3 -I -B scripts/test-private-discovery.py
```

Require both the official local proxy and disposable workspace pass lines for a transport claim. Omitting the client runs only the direct tests. The fixture uses its existing web setup to create synthetic records. Discovery calls require no browser. Check exact tool results, disallowed writes, invalid arguments, peer mismatch, checkout change, reconnect, Trash, restore and byte-identical catalog and guard before intentional fixture mutations. Stop the proxy and remove its private socket on exit. Neither a local pass nor a merge proves hosted readiness.

## Connection and handoff gates

1. Verify the intended personal Platform organization, tunnel management and use permissions, association to the intended ChatGPT workspace, custom plugin permissions and the actual client's tool surface. Keep the inbox active if any check is unavailable. Follow the official [Secure MCP Tunnel](https://developers.openai.com/api/docs/guides/secure-mcp-tunnels) and [custom MCP server](https://developers.openai.com/api/docs/guides/custom-mcp-server) guides.
2. Use separate unprivileged identities and protected local credentials for the tunnel and catalog reader. Isolate the worker and operator login. Keep the tunnel outbound only. No public listener, inbound firewall change, general proxy, unauthenticated fallback or shared administrator credential. Confirm owner authentication, denial for a different principal, narrow scope and revocation before disclosing any project.
3. Deploy a reviewed revision to a disposable scope. Compare installed binaries, check tunnel readiness and confirm the private plugin is installed in the correct workspace. Verify both tools are available **in the intended assistant's own session** through its tool inventory or a harmless preflight. Another session's tool list does not count. If inventory is unavailable, request an inventory check through the owner. Leave readiness pending.
4. Only then send the agreed PR conversation readiness signal under the authorized account. Include the deployed source revision, approved public plugin label, tools, harmless expected result and sanitized test outcomes. Exclude account and infrastructure details, actual project names, IDs, endpoints, secrets and logs. Record the client's independent calls separately. If either fails, keep the fallback and report the verified blocker.

## Subsequent changes and acceptance

Each row is a separate release gate. None of these mutations is registered by this probe.

| Stage | Required evidence |
| --- | --- |
| Authorization and stop | Bind an authenticated principal to a project generation, allowed operations and paths, base, limits and expiry. Revoke a running session and reject a stale request. Keep a local emergency stop independent of the tunnel. |
| Remote tasks | Implement `create_project`, `submit_task`, `get_task_status`, `get_task_result` and `cancel_task`. Return a durable ID immediately. For an ambiguous target return only eligible choices. Skip reselection for a verified target. Bind a stable idempotency key to principal and payload. Replay returns the same receipt and conflicting reuse fails. |
| Durable execution | Run one deterministic change with zero inference. Disconnect the tunnel and restart the worker mid-task. Reconnect to retrieve exactly one outcome. Distinguish received, queued, running, awaiting approval, blocked, unsupported, failed, canceled and verified complete. Record actual tests, artifact digests and base. Verify cancellation cannot turn an unknown external effect into success. |
| Delegated coding | Under a scoped time, resource and included-usage budget, launch and monitor one supported coding task. Validate an approved steering change and restart recovery. Preserve holds across interruption. Return a minimal diff and independent test results. Prove budget exhaustion pauses with no duplicate send. |
| Delivery | Separate branch creation, pull request and merge authority. Check a private remote branch, deny a stale parent, verify the merged result and resume the next task there. Continue local work with no repository link. |
| Administrative decisions | Keep a password-required operator account separate from service identities. Never put a password in the conversation. For any future elevation, require a trusted owner gesture bound to an exact operation, target, expiry and single-use receipt. Deny replay and record the actual outcome. Until that exists, block elevation. |
| Cutover | Exercise the entire journey in the original conversation with the owner away during execution. Reconcile IDs, files, approvals, task state, pending questions, issue receipts and history before and after a tested rollback. Retire obsolete interface paths only after equivalent operations and recovery are verified. |
