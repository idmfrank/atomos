# Instance identity and interaction evidence

## What works now

A session with authorized SSH access can run the [project command](project-memory.md) or query [the workspace](ssh-workspace.md). The [profile and portrait](instance-avatars.md) are independent display assets. The [Rust classifier](../crates/atomos-spec/src/interaction.rs) models attribution on synthetic inputs. It has no key storage, SSH adapter, clock, session state, receipt verifier or client integration. No new identity is installed. The classifier cannot authenticate a caller.

In ordinary chat, say which operation actually happened and what came back. Identify saved facts and suggestions separately. For example, *I read the open list. The restore check is still open. I suggest reviewing it next.* Only the first two sentences concern the live read. If using a previous briefing, say so. A chat that has no current host access must not claim a connection.

## Proposed session contract

1. **Enroll explicitly.** Generate an opaque random instance identifier on the host, separate from the login, DNS name, machine ID, graph identity and visual profile. Pin it privately alongside the approved SSH host key, OS owner and trusted command location. Establish the first association through a separately verified owner action. No automatic enrollment on mismatch. Define how a clone gets a new identity and how a restored original is re-enrolled.
2. **Bind one authorized session.** Use the existing authenticated SSH channel with host-key checking. The future client supplies a fresh challenge, expected instance and authorized project. Confirm the actual owner and scope through the pinned command. Use a fresh session value and per-request correlation value. Limit session lifetime and invalidate it after disconnect, expiry, owner, project or host change. Issue no transferable credentials. A label returned by an untrusted shell is insufficient.
3. **Bind the response.** Derive the expected binding from the trusted client state. Correlate instance, owner, session, project, unique request, operation and selected object. Enforce freshness, consume each pending request once and discard late replies before classification. Recheck the exact task, policy and receipt with the independent verifier before passing a checked digest to the classifier. A current lookup of an old observation must preserve the observation time.
4. **Handle failure.** On timeout or disconnect, mark the operation unavailable and explicitly distinguish any previous context. A lost write reply can leave an unknown outcome. Query the original key or revision after reconnecting. Never replay a write to establish attribution. Refuse foreign or replayed evidence, clear the displayed identity and require owner review before rebinding.

The reference classifier compares five opaque identifiers and, for receipts, the digest. It assumes an adapter has already validated the channel, request contents, freshness and proof. Its inputs are internal Rust values, never deserialized response fields. Equal values from a compromised process or a malicious same-user program do not prove authenticity. Evidence collected here is scoped to the trusted session. Portable evidence across clients would require a separate trust and key-management design.

## Presentation by source

| Evidence for this statement | Display | Limitation |
| --- | --- | --- |
| Independent reasoning | Ordinary assistant text | No instance badge |
| Suggested change, including one based on a live read | Assistant proposal | Indicate separately whether anything was saved |
| Previous handoff, local cache or expired session | Saved context, with age when known | Never a live claim |
| Fresh correlated read | Project memory | This confirms retrieval, not the truth of every stored source |
| Correlated result and matching independent receipt check | Verified result, including observed outcome | Never implies acceptance, compliance or approval |
| Missing proof, request, owner, scope or instance mismatch | Review required | Suppress the disputed result and any identity claim |
| Requested operation failed to connect | Unavailable | Do not silently switch hosts or imply the operation failed after a lost reply |

Use brief text alongside the relevant statement in ChatGPT or Codex. Set no persistent connected badge. A future client may show a short-lived status for an authenticated operation. Optional [client components](https://developers.openai.com/apps-sdk/build/chatgpt-ui/) could display tool results where an approved integration exists. No native indicator, app, plugin, custom client chrome or automatic connection is assumed. [Codex development skills](https://developers.openai.com/codex/skills/) provide workflow instructions, never proof of instance access.

## Optional persona

Keep the public product mark independent of the owner’s portrait, personal logo and display name. The existing card accepts a single local image. It can show a portrait or emblem. A separate logo slot and conversational persona settings remain proposed. The experiment emits only an optional short ASCII display name and an explicitly chosen tone (`direct`, `friendly` or `formal`). A display name may still look like an instruction. Keep it in a data field and ignore it for policy.

After owner consent, a future client may retrieve the projection once per authorized session. Key its private cache by verified identity, session, scope and profile revision. Invalidate on change or loss of binding. Resolve visuals locally. Never include the raw personality line, image bytes, private paths or a transcript in routine model context. Omit presentation on unsupported values, uncertain disclosure or token budget overflow. Target fewer than 100 measured model tokens for the initial hint. See [measurement boundaries](resource-budget.md#specification-experiment).
