# Owner authentication

The owner-run Node utility manages official authorization, account continuity and model discovery. It does not send inference or expose obsolete qualification commands. Credentials are separate from AMG and task state. [Inference](inference-architecture.md) | [Security](threat-model.md).

## Existing utility

```text
node scripts/auth/atomos-auth.mjs status ABSOLUTE_PRIVATE_DIR
node scripts/auth/atomos-auth.mjs sign-in ABSOLUTE_PRIVATE_DIR --confirm-eligible-auth-only
node scripts/auth/atomos-auth.mjs refresh ABSOLUTE_PRIVATE_DIR --confirm-eligible-auth-only
node scripts/auth/atomos-auth.mjs models ABSOLUTE_PRIVATE_DIR --confirm-eligible-auth-only
node scripts/auth/atomos-auth.mjs sign-out ABSOLUTE_PRIVATE_DIR --confirm-eligible-auth-only
```

These are owner-operated commands, not authorization for an agent to run them. Use only the reviewed existing store; a new host enrollment needs its own review. The absolute canonical Linux directory must already exist, be owned by the user and private (0700). Do not put tokens or passphrases in arguments, environment, screenshots or logs. The utility prompts through systemd-ask-password on an interactive terminal; passphrase length is at least 20 bytes. New vault creation requires confirmation. The browser authorization callback is loopback-only and separate from the LAN agent interface.

Each encrypted profile binds an issued registration to a stable host identity. A missing host can be initialized only in an otherwise empty store; unknown files are preserved and block identity replacement. Read/write ownership, mode, symlink, size and writer-lock checks remain enforced. Do not delete locks or state to retry an ambiguous operation.

Refresh persists unusable pending state before requesting rotation; an uncertain outcome blocks use of old credentials. Sign-out reports whether remote revocation was confirmed; local success alone does not prove remote disconnection. Model catalog visibility is not proof of inference/spending eligibility. Never register another account/host to bypass outstanding usage. There is no credential handoff to the runtime or unattended unlock.

Offline tests cover signed identity, callback/PKCE, refresh/revocation forms, encrypted storage, model catalog, removed-command rejection before vault interaction and preservation of unrecognized state. Tests use synthetic credentials only.

## Offline qualification review

Run `node scripts/auth/qualification-review.mjs preview` to see the fixed [qualification proposal](inference-architecture.md#proposed-qualification-sequence) and SHA-256 digests. No directory, token, model discovery or user text is needed. The command accepts no overrides. Its output identifies the unsupported generation limit on the plan route.

An owner with prior unresolved usage can check the original, idle Linux store with `node scripts/auth/qualification-review.mjs retained ABSOLUTE_PRIVATE_DIR`. Use the original location. Do not copy a profile or create another registration. The checker reads only the three linked reservation markers in the supported format. It checks file safety, common binding and request hashes, ordering, hash links and cumulative charges. It never opens the profile or host record. It reports only counts, retained planning units and fixed status fields. Keep this output private.

A consistent chain does not authenticate the account or prove provider consumption. A missing, busy, unsafe, incomplete or unrecognized chain returns `review_unavailable`. Preserve all records and investigate privately. Never delete a lock or infer a zero balance. Both commands always report zero authorized requests. Exit success means the requested review ran. Neither command writes state, unlocks credentials or grants permission to send.

## Returning account on a new host

Use only after reviewing both installations. Follow the [registration rules](https://developers.openai.com/siwc/token-sharing-open-source/sign-in) for the same account and workspace. Keep one issued client ID and a distinct stable ID per host. This path supports the linked unresolved chain recognized by offline review.

1. On the original machine, use the existing store and an unused absolute file path outside it in a private mode-0700 directory.

   `node scripts/auth/registration.mjs prepare SOURCE_DIR NEW_FILE --confirm-offline-continuity`

   Unlock locally and choose a different, strong destination vault passphrase. The locked check compares all linked records to the original host, client and subject. It refuses pending or unrecognized state. Only the client ID, subject, reservation summary, chain digest and creation time enter the encrypted file. Tokens, email, host ID and original ledger stay on the source.

2. Transfer the file privately over an authenticated channel. Keep mode 0600 under a private directory. On the destination, specify an absent absolute store path under a mode-0700 parent. Use the destination passphrase within 15 minutes.

   `node scripts/auth/registration.mjs accept NEW_DIR PRIVATE_FILE --confirm-offline-continuity`

   Confirm signed-out state with the existing status command. Remove both transfer copies after verification. Never delete the source records. Stop on conflicts or partial installation and inspect privately. Offline transfer does not authenticate a session.

3. For a separately approved returning login, forward loopback port 1455 to the same loopback port on the destination over SSH when browsing remotely. Keep both ends private.

   `node scripts/auth/atomos-auth.mjs sign-in-existing NEW_DIR --confirm-eligible-auth-only`

   Open the emitted local link and select the original account. This command requires the imported profile and never falls back to new registration. Verify active status and plan scope separately. The usage hold survives sign-in, refresh and sign-out. Preserve the source for reconciliation. Do not infer a zero balance, send inference or enroll another account.
