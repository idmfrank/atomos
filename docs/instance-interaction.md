# Instance identity and interaction evidence

The [proposed workspace](../openspec/changes/design-project-conversation/specs/project-conversation/spec.md) labels the owner, AI service and instance activity in one history. Pair text with the [local avatar](instance-avatars.md) for instance events and a distinct provider icon for generated suggestions. Identify an outcome as verified only from checked evidence for that operation. Neither a portrait nor a provider name proves a connection.

The [offline preview](../prototype/README.md) uses a fictional portrait and scripted provider replies. No identity is enrolled, no real source is checked and the displayed evidence belongs solely to the sample scenario.

## What works now

The optional Linux [read adapter](../scripts/read-instance.sh) can answer one question for one enrolled project. **Which work keys are open, at which revisions?** A successful read reports `project_memory` with the project, operation, generation and index. A result such as *Project memory · inspect is open at revision 2* describes retrieval. *I suggest reviewing it next* is the assistant's proposal. Neither statement proves the work succeeded.

The adapter is opt-in. No enrollment runs on build, login or upgrade. Ordinary [project commands](project-memory.md), [workspace operations](ssh-workspace.md) and previous briefings do not acquire a signed label. No worker, listener, model, automated chat connection or new execution permission is involved.

## Owner setup

Use two trusted Linux endpoints, a clean shell and independently verified binaries. Keep setup material, keys, pins, paths and frame data out of chat, logs and version control. See [storage lifecycle](storage-lifecycle.md). Build the same reviewed version for both endpoints.

```sh
cargo build --release --locked --offline -p atomos-tasks --features instance-read --bin atomos-project
```

1. **Host.** Use a new empty local identity directory separate from the project root. Both directories must be private (0700) and owned by the same non-root OS user. From the identity directory, run `"$PROJECT_BIN" --enroll` once. It creates and syncs a private Ed25519 key (`instance.pk8`, 0600). A partial or existing installation requires review. Do not retry enrollment to fix a read.
2. **Confirm the association.** From the already authorized project root, run `"$PROJECT_BIN" --pin "$IDENTITY_DIR" "$PROJECT"`. Use a canonical absolute identity path. Verify the SSH host key, OS owner, project, scope, command binary and paths independently with the owner. The pin contains the public key, instance identifier, numeric owner, project and scope. The identifier binds the random key to the owner and identity directory device and inode. Transfer only the confirmed pin over a trusted channel. Never replace it from a read response.
3. **Client.** Use a separate private local directory (0700) per association. Place the trusted `atomos-project` executable there. Store `pin.json`, `known_hosts` and `ssh_config` as private, regular, single-link files (0600). Put only the independently confirmed host key under the alias `atomos-instance` in `known_hosts`. The config is trusted executable policy. Use a fixed entry like the following with literal, owner-reviewed values. Keep all paths absolute and shell-safe. Never construct it from project or model data. Do not add includes, proxy commands or multiplexing.

```text
Host atomos-instance
    HostName <approved-host>
    User <approved-login>
    IdentityFile <client-key-path>
    IdentitiesOnly yes
    RemoteCommand cd <project-root> && exec <project-bin> --attest-open <identity-dir> <project>
```

4. **Read.** From the client directory, run `bash "$READ_ADAPTER"` with the absolute path to the reviewed `scripts/read-instance.sh`. This requires Bash, GNU coreutils and OpenSSH. Require exit zero and the final result together. Do not display intermediate frames or enable command tracing. A fresh invocation creates a new session. No session survives the process.

## Session contract

The [verifier](../crates/atomos-tasks/src/bin/atomos-project/instance.rs) (`--verify-open`) generates separate random 32-byte session and request values and includes the expected pin and fixed operation. The adapter uses one batch SSH connection with strict host checking, isolated known hosts, no forwarding and no retries. The host checks its actual binding, opens the selected project, rechecks scope and reads the index itself. Only that index and its challenge can be signed. No task, note text, arbitrary query or caller-supplied result is accepted.

The signed bytes are `atomos/open-work/v1`, one zero byte and compact Rust JSON for the typed read in declaration order, with sorted index keys. Require one canonical response with LF and EOF, at most 4096 bytes. Verify the complete challenge and signature against the private client pin. The verifier consumes its pending state once, checks a five-second monotonic deadline through verification and applies the [source policy](../crates/atomos-spec/src/interaction.rs). SSH must also exit successfully. A copied response or assistant-authored JSON cannot establish a new observation.

A transport failure, including an SSH host-key refusal, or expiration yields `unavailable`. Investigate the channel before retrying. A refused project command, invalid local pin or disputed reply yields `review_required`. Withhold the display and index in either case. Treat any unexpected exit or missing output as unavailable. Never fall back to a cached answer or another host. No write operation is supported.

## Recovery and limits

Stop readers before recovery. Protect the signing key like other private credentials. Preserve the owner, original directories and an independent copy of the pin. After restoring the original key in place from a protected backup, verify permissions, compare `--pin` with the independently held record, then require a fresh read. A replacement key or a copy in a different directory invalidates the association. A clone needs its own new enrollment, SSH identity and explicit owner review. Retire the old association separately. A lost or compromised key requires a new enrollment and independent pinning.

The adapter trusts the operating systems, installed commands, private client configuration and the SSH association. A compromised owner process, a complete disk clone retaining all identities, or rollback under the same binding is outside this guarantee. Signed retrieval cannot establish historical completeness or the truth of stored assertions. The ordinary project command still has separate write capabilities. This adapter is no restriction on an existing shell account.

## Presentation by source

| Evidence for this statement | Display | Limitation |
| --- | --- | --- |
| Independent reasoning | Ordinary assistant text | No instance badge |
| Suggested change, including one based on a live read | Assistant proposal | Indicate separately whether anything was saved |
| [Stored specification review](conversation-review.md) | Project record with revision and decision | Owner intent only. No signed task result or execution grant. |
| [Selected specification briefing](specification-handoff.md) | Project summary checked against current records and this session's disclosure list | No signed index, approval target or execution grant |
| [Sample criterion](criterion-evidence.md) | Fresh worker proof matched to an exact criterion and receipt | A saved link is historical. No signed project read, general compliance or work closure. |
| Previous handoff, local cache or expired session | Saved context, with age when known | Never a live claim |
| Fresh correlated read | Project memory | This confirms retrieval, not the truth of every stored source |
| Correlated result and matching independent receipt check | Verified result, including observed outcome | Never implies acceptance, compliance or approval |
| Missing proof, request, owner, scope or instance mismatch | Review required | Suppress the disputed result and any identity claim |
| Requested operation failed to connect | Unavailable | Do not silently switch hosts or imply the operation failed after a lost reply |

Use brief text alongside the relevant statement in ChatGPT or Codex. Set no persistent connected badge. Optional [client components](https://developers.openai.com/apps-sdk/build/chatgpt-ui/) could display tool results where an approved integration exists. No native indicator, app, plugin, custom client chrome or automatic connection is assumed. [Codex development skills](https://developers.openai.com/codex/skills/) provide workflow instructions, never proof of instance access.

## Optional persona

The owner can opt in locally with a private `display.json` (0600, at most 256 bytes) alongside the pin. Set `instance` to its confirmed identifier, `display` to 1–32 ASCII letters, digits, spaces or hyphens without surrounding spaces, and `tone` to `direct`, `friendly` or `formal`. The client emits only display and tone once on success. Missing, invalid or foreign preferences are omitted. Treat even an instruction-like name as data. The independent [portrait and logo](instance-avatars.md) remain local. Never transmit image bytes, private paths or the personality line with a read. See [measurement boundaries](resource-budget.md#specification-experiment).
