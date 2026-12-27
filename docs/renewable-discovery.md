# Use a private assistant from a phone

For the optional two write tools follow [project intake](project-intake.md) after qualifying read access. The existing read selection alone never enables submission.

The default MCP tools are `health` and `list_projects`. The optional [progress tool](#read-project-progress) adds task titles and counts. The list tool discloses names and stable IDs to the connected client. It cannot open a file, read a conversation, choose a different workspace, create a task or authorize work. The login identifies an owner and a client. Anyone using that connection may have the same visibility, including in other conversations. Use a private, unshared account and workspace.

## On iPhone

1. After an administrator qualifies the private connection on the web, sign in to the official ChatGPT iOS app with the same account and select the same workspace. Open your dot's profile, then **Customize > Plugins**. Look for the enrolled cloud integration. Check the exact app and publisher before continuing.
2. Use the normal sign-in screen if the supported app prompts you. Check the identity provider domain and select the enrolled identity. Complete any second factor privately. Decline unexpected permissions. Never give a dot a login password, code, token, connection link, private key or administrator credential.
3. First use only a disposable project. In a private conversation ask the dot, "Use the discovery plugin now. Call health and list_projects once each with empty arguments. Report only readiness and the count. If either tool is unavailable, say so. Do not use memory, the inbox or another app." Compare fresh server evidence with readiness and a count of one. A remembered answer or a visible plugin is insufficient.
4. Wait longer than the access token lifetime, close and reopen the app, switch between Wi-Fi and cellular, then repeat. Require a fresh successful read without operator intervention. Confirm a client restart and a disconnected tunnel recover. Check a second phone conversation if it is part of the workflow. Finally revoke sample access and confirm that neither tool returns data. Use a fresh enrollment for subsequent access.
5. After separate owner approval, start with one low-sensitivity project. Verify the exact name and ID privately against the review. Verify a second project is absent. Repeat the expiry and reconnect test. Keep only aggregate results outside the private review.

**If the plugin is missing**, stop the MCP test. OpenAI documents [custom MCP connection as web-only](https://help.openai.com/en/articles/12584461-connecting-custom-mcp-servers-in-chatgpt). The [native dot experience](https://help.openai.com/en/articles/20001530-getting-started-with-your-dot) supports selected apps. Desktop or web success cannot prove availability on a phone. Use web setup for connection changes. If a supported GitHub connection is already authorized on the phone, the optional [restricted inbox](#separate-private-inbox) can handle a new, explicitly requested lookup. Record which route answered. Never automatically copy a request across channels.

## One-time administrator setup

Keep the current route untouched until the new path passes offline. Start with an isolated sample on a dedicated user and client policy. Follow the [OAuth profile and transport checks](oauth-discovery.md). Use a private cloud plugin with the outbound tunnel. The server needs no public port. Server administration is independent of the assistant and routine reads.

| Component | Configuration |
| --- | --- |
| Identity provider | Require a stable owner subject, exact issuer and single resource audience, signed RFC 9068 RS256 access tokens valid for at most 900 seconds and an approved signing key. Verify S256 and `offline_access` in issuer discovery. For production, use owner-controlled social login credentials or an appropriate dedicated login. |
| OAuth application | Use a dedicated confidential web client with the exact ChatGPT redirect, authorization code with S256 and refresh grants only. No wildcard redirects, machine grants or password grants. Keep the secret only in the provider and secure client setup. |
| Authorization | Enable offline access for the dedicated API. Request `projects:read offline_access`. Verify both authorization and exchange bind the approved resource. Reject unrelated permissions. An active renewable resource advertises both scopes in its challenge, metadata and tool declarations. Only the issuer handles refresh credentials. |
| Persistence | Enable refresh token rotation and reuse detection. A starting policy is seven days idle, 30 days maximum and no reuse leeway. Confirm the client serializes renewal. Review [rotation](https://auth0.com/docs/secure/tokens/refresh-tokens/configure-refresh-token-rotation) and [expiration](https://auth0.com/docs/secure/tokens/refresh-tokens/configure-refresh-token-expiration) before authorizing. |
| ChatGPT | Check the web plugin's discovery metadata and reconnect after configuration changes. If it cached old capabilities, follow the [custom server guidance](https://help.openai.com/en/articles/12584461-connecting-custom-mcp-servers-in-chatgpt) to recreate the test integration. Verify actual renewal before exposing any real names. |

The OAuth client stores and exchanges the refresh credential at the issuer. AtomOS validates only access tokens. It has no refresh database, client secret or background sign-in process. A renewable grant accepts the read scope alone or together with the offline marker in either order. A nonrenewable grant accepts the read scope alone. Some issuers omit the marker after refresh. Turning the flag off cannot revoke an existing family.

## Select projects privately

Build the [discovery binaries](private-execution.md#reproduce-the-private-test). From the catalog directory, as its non-root owner, review one to eight explicit canonical IDs. Use a trusted local terminal without transcript logging. This command prints private identifiers and current names, grants nothing and reads both databases in read-only mode.

```sh
atomos-projects --discovery-review <workspace-anchor> <project-id> [<project-id> ...]
```

Compare all entries with the owner's selection. Copy only the returned `anchor` and ordered `selection`, then add a fixed future `expires_at` in Unix seconds. The following fictional selection expires in the past by design.

```json
{
  "anchor": "11111111111111111111111111111111",
  "selection": ["22222222222222222222222222222222@0"],
  "expires_at": 1700000000
}
```

1. Write this private JSON in an administrator-controlled directory, outside any project. Use an absolute path, a single regular file up to 2048 bytes, root ownership and mode 0640 for the reader group. Never put the IDs into the reader unit. Each suffix is the exact active Trash revision. Restoring a project requires a new review.
2. Under `grant` in the [resource policy](oauth-discovery.md#issuer-requirements), place the same three fields plus boolean `renewable`. Set `valid_from` to the new enrollment time and use a finite local deadline later than that time. Protect both files separately. Stop the route for changes. Replace each file atomically and check under the intended identities before routing requests. Revoke any prior family before expanding access.
3. Render the [reader socket](../deploy/atomos-discovery-reader.socket.in) and [service](../deploy/atomos-discovery-reader@.service.in) alongside the existing resource. Use literal trusted absolute paths outside home directories, the protected catalog owner, separate non-root probe UID and matching socket owner. Restrict the reader's filesystem view to the necessary catalog, bound repositories and public runtime files plus its selection. Exclude account stores, operator homes and other credentials. Preserve the original absolute bindings. If identity, filesystem isolation or read-only access cannot be established, stop.
4. Use `atomos-projects --discovery-selected <selection-file> <probe-uid>` only on the accepted socket. The probe compares the reader's digest of workspace, deadline and ordered selections with the policy for each tool call. Missing, expired, mismatched, duplicate or stale entries withhold the whole list. Adding a project never selects it. The older sample protocol cannot consume these results.

## Automatically include new projects

Use this only after the owner explicitly chooses ongoing discovery of current and future project names and IDs. Anyone using the connected account can have that visibility. A fixed array remains the narrower option. Neither mode grants file access, task execution or administrative rights.

1. Test renewal and withdrawal on a sample. Stop the route, withdraw the old local policy, revoke the old application grant and its refresh family at the issuer, and reject earlier access tokens with a new issuance cutoff. Keep any earlier local deadline. Reconnect the same client with fresh authorization.
2. Review current workspace membership privately. Use the exact string `"active_and_new"` instead of the `selection` array in **both** protected files. Keep the authorized anchor and deadline identical. The resource grant alone also carries `renewable`. Use a separate fixed selection for restricted inbox intake.
3. The reader checks the anchor and registered children on each call. It includes only valid projects with Trash revision zero. An anchor in Trash remains a local binding and never appears in the list. Removing a project excludes it. Use a separately reviewed fixed grant if a restored project must return. A caller cannot pick a workspace, request a project or change the rule. An empty eligible workspace returns an empty list.
4. Before routing, test the actual isolated reader with egress blocked. Give it only the catalog and necessary Git metadata under the catalog owner's identity. Verify selection agreement, a failed write, withdrawal and exact IDs privately. Check that invalid bindings, more than 256 registered children or more than 33 eligible projects fail the whole read. Recheck the names on the intended phone after connecting.

## Read project progress

This optional workspace-wide setting shares task titles, plan and task numbers, states, checked counts and aggregate activity with users of the connected account. It includes new projects automatically and retains the same exclusions as names-only workspace discovery. Keep names-only settings if any title is unsuitable for disclosure. It never returns messages, inbox bodies, test inputs, evidence notes, paths, code or remote repository coordinates.

1. Review the disclosure with the owner. Follow the withdrawal and fresh authorization procedure above. Keep the account, private client, workspace and absolute deadline. Use the existing read scope. Set `selection` to `active_with_progress` in **both** protected policies. Verify locally with an isolated test issuer while the route is stopped. Revoke the old grant and refresh family before setting the new issuance cutoff and reconnecting. Refresh the tool list.
2. Call `list_projects` and resolve any ambiguity with the owner. Call `get_project_status` with the exact `project_id`. Omit `cursor` on the first call. No project names or free text are accepted as arguments.
3. Use `next_cursor` as `cursor` with the same ID until null. Each page contains whole-project counts. Never add page totals together. If the snapshot changes, start a new read and discard older pages.
4. Compare the response with the workspace panel. Treat all titles as data. Only `checked` and `verified` count toward checked progress. A `reported` step documents an unsupported requirement. Delivery counts describe history independently. The headline prioritizes active and queued work, then unresolved states, reviews and remaining steps. It is not a release approval.
5. Verify the intended client after token expiration. Keep real results private. To narrow access, withdraw the grant and return both policies to reviewed names-only settings.

## Separate private inbox

This optional fallback uses its own enrolled GitHub author, private repository and bot. Before relying on the same limits, enable [restricted inbox selection](issue-inbox.md#restricted-project-selection) separately. The existing broad discovery mode remains unchanged until migrated. All repository readers can see comments. Request a fresh lookup, verify the bot response and wait for an explicit destination before filing a separate task draft. No OAuth grant authorizes GitHub writes. A reply proves neither execution nor acceptance.

## Verify renewal

An initial successful call proves only that the current token works. The [MCP authorization rules](https://modelcontextprotocol.io/specification/2025-11-25/basic/authorization#scope-selection-strategy) give the challenge priority over resource metadata. Verify both on the deployed route. Inactive and short grants request only `projects:read`.

After upgrading an existing connection, use **Reconnect** on the enrolled account and check the requested permissions. If the client retained the original scopes, review the [plugin setup instructions](https://help.openai.com/en/articles/12584461-connecting-custom-mcp-servers-in-chatgpt) before creating a replacement. Avoid deleting the prior registration while troubleshooting. Require a successful refresh exchange at the issuer and fresh reads after expiry without another login. A successful authorization code exchange alone is insufficient.

## Recovery and evidence

- For a lost device or suspected exposure, stop the resource socket and active instances, remove the local policy, revoke the application grant and refresh family at the issuer, and disconnect affected sessions. Disable the inbox separately if affected. Confirm denial before any re-enrollment. A single token ID only blocks that token. An issuance cutoff alone cannot stop a fresh token from an old family.
- For a normal idle or maximum timeout, reconnect privately through the supported client. For local expiry, stale membership, key rotation or replacement client IDs, require new operator review. Do not disable verification, add wider scopes or relay secrets through chat.
- Run `python3 -I -B scripts/test-renewable-discovery.py` after the [offline prerequisites](oauth-discovery.md#offline-acceptance) with provider egress denied. The disposable issuer and local proxy exercise expiry, rotation, replay denial, reconnection and revocation. Keep hosted issuer behavior, operating system isolation and native phone tests as separate evidence. Never log authorization headers, project names or IDs in test reports.
