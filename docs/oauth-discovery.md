# Private OAuth discovery

These read profiles remain the default. [Project intake](project-intake.md) requires separate configuration and a new grant including `projects:write`.

A separate [progress policy](renewable-discovery.md#read-project-progress) uses the same read scope and requires renewed authorization. Existing settings keep their original read tools.

The original sample profile below requires only `projects:read`. See [renewable access and project selection](renewable-discovery.md) for the optional grant, private reader and native phone tests.

In sample mode an owner can authorize two read tools. The discovery resource accepts a short-lived OAuth access token on each request. It returns only the existing `health` and `list_projects` results for a fixed local selection. Authentication identifies the enrolled user and OAuth application. It cannot establish which assistant thread is running. Verify the intended assistant's own inventory separately.

## Boundary

1. A separate authorization server authenticates the owner and handles authorization code, S256 PKCE, consent and any refresh. Register a dedicated client restricted to this owner and grant. Do not allow service credentials, impersonation or arbitrary client registration for that client ID. Use the exact callback from the private plugin and require exact resource binding.
2. The outbound tunnel client forwards HTTP over a private Unix socket. It has no access to the reader socket or project store. The connection must come from its configured non-root UID. Never inject a fixed Authorization header. A tunnel API key can only establish transport.
3. [The resource](../scripts/executor/mcp_resource.py) serves an accepted socket as the unprivileged probe user. It authenticates every MCP POST including initialize and tools/list. Only protected-resource metadata is public to the transport. A missing or invalid token returns 401 with a metadata challenge. A mismatched scope returns 403. There are no cookies or shared sessions.
4. A fresh local [probe](private-execution.md#discovery-v1) receives fixed protocol frames without credentials, caller metadata or arbitrary arguments. Only the reader can touch its selected catalog. The adapter rechecks the policy and token before returning a result. A token grants neither administration nor work assignment.

## Issuer requirements

Use an approved OAuth issuer with HTTPS discovery, S256, and a dedicated access token profile. Use a canonical HTTPS resource identifier ending in `/mcp` and request exactly `projects:read`. The resource need not listen publicly. Use the platform's predefined OAuth client option. Confirm that authorization **and** token exchange bind the same resource. Keep the OAuth client secret in the client registration channel only. The resource never needs it.

The issuer must issue signed [JWT access tokens](https://www.rfc-editor.org/rfc/rfc9068.html) with RS256, one pinned RSA public key, and precisely the headers `typ` (at+jwt or application/at+jwt), `alg` and `kid`. Require an exact issuer, a single string audience equal to the registered resource, stable subject, dedicated client_id, jti, iat, exp and exact scope. Times are integer seconds, no clock grace, maximum lifetime 900 seconds. Honor nbf if present. Keep both clocks synchronized. ID tokens, opaque tokens and provider-specific substitutes for these claims are unsupported. Verify compatibility before issuing a grant.

The following illustrates the private policy schema. Replace every placeholder privately. The issuer and resource have lowercase DNS origins, with an optional simple issuer path. The subject is the issuer's stable user identifier, independent of both the Linux login and assistant display name.

```json
{
  "issuer": "https://identity.example.org",
  "resource": "https://resource.example.org/mcp",
  "subject": "enrolled-subject",
  "client_id": "dedicated-client",
  "kid": "approved-key-id",
  "public_key": "REPLACE_WITH_THE_ISSUER_RSA_PUBLIC_KEY_IN_PEM",
  "valid_from": 1,
  "revoked": []
}
```

Place the policy in a trusted directory outside all projects, owned by the administrator, mode 0640 with a read-only probe group. Use the actual enrollment epoch for valid_from. Independently verify the issuer's public key (2048–4096 bits). No key retrieval or URL follows token content. Replace the entire policy atomically when rotating pins. Unrecognized keys fail closed. Allow at most 128 revoked token IDs and 16 KiB total. Removing the policy blocks reads. To revoke a grant, remove access locally first, revoke the grant including refresh at the issuer and invalidate outstanding tokens before reenabling. Issuer-side revocation alone may take up to the remaining token lifetime. A copied bearer can be replayed within that window. Do not record headers, tokens or raw requests.

## Offline acceptance

Use the [disposable discovery prerequisites](private-execution.md#reproduce-the-private-test) including the official tunnel client. Install distribution-maintained PyJWT with cryptography for the service and OAuthLib for tests only. Use isolated Python with no user site and deny provider egress.

```sh
python3 -I -B scripts/test-private-discovery.py
python3 -I -B scripts/test-oauth-discovery.py
```

The second test runs an in-memory authorization code exchange with a disposable signing key. It tests incorrect proof, consumed code, wrong identity, signature, audience, client, time, privilege, malformed framing, stale selection, changing policy during a read and unchanged catalog bytes. It starts the real HTTP adapter and Rust binaries and tests authenticated reads through the official development proxy using Unix sockets. It does not log in to a real issuer, verify its network discovery, install a plugin, authenticate a hosted user or test distinct system users.

## Deployment gates

- Keep the existing fallback and the empty remote catalog during qualification. First verify the issuer profile, its HTTPS metadata and exact OAuth redirect. Confirm any issuer permissions with the owner. Use [OpenAI authentication](https://developers.openai.com/apps-sdk/build/auth/) and [tunnel configuration](https://github.com/openai/tunnel-client/blob/master/docs/configuration.md).
- Render [the socket](../deploy/atomos-discovery.socket.in) and [the service](../deploy/atomos-discovery@.service.in) privately. Supply absolute paths in root-controlled directories. LIB holds the reviewed adapter and probe. Set the tunnel user and matching numeric UID, distinct probe user, reader socket and its listener UID. Keep the catalog reader separate and restricted to one disposable project. Retain installation hashes and previous configuration for rollback. Test under the actual service identities before connecting.
- Route the main channel with `--mcp.server-url=channel=main,url=http://localhost/mcp,unix-socket=<private-socket>`. This is a logical URL with no TCP listener. Keep OAuth discovery enabled. Set `--mcp.oauth-trusted-origin` to the exact issuer origin only. The internal challenge points to the same logical origin as the socket. Verify hosted discovery rewrites it and preserves the configured canonical HTTPS audience. Stop on mismatch. The client must never receive a loopback callback.
- With approval, select Tunnel and OAuth in the intended private plugin. Recheck a successful control-plane poll, client-specific discovery, read-only calls, denial for another account and actual revocation. Retain the [handoff gates](private-execution.md#connection-and-handoff-gates). For rollback stop the resource socket and active instances, revoke the grant, restore the closed transport and confirm no remote tools remain. Keep the inbox and operator account separate.
