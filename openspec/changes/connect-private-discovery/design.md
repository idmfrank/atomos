## Context

The catalog already verifies canonical membership, archived state, checkout identity and history. Its owner command can also write. Forwarding general owner messages or inbox frames from a remote client would expose unrelated privileges.

## Goals / Non-Goals

Prove versioned read-only discovery with synthetic data through a supported local transport. Leave account association, remote principal authentication, task mutations, model calls and publishing outside the probe.

## Decisions

1. Let the official tunnel client launch a small stdio process. No public listener. A separate Unix socket serves a fixed local catalog projection. The operator selects a workspace and explicit ID and revision pairs. The client cannot select them.
2. Check socket identity in both directions. Use the peer UID for local authorization only. Never derive an authenticated remote principal from request metadata, a project ID or an assistant name. Reject hosted use before a separate user identity check.
3. Check the scope on every call and fail the entire read if stale. This deliberately favors revocation over a partial or cached list. Return only the names and canonical IDs. Names are data, never directives.
4. Keep the model, web UI, chat credentials, publishing access and privileged operator login outside the tool. Exercise the official local proxy separately from direct protocol checks. Record the distinction between those results and a tool call from the intended client.

## Risks / Trade-offs

Even names may identify private work. Use only disposable fixtures for the probe. Sharing the same UID in tests validates the protocol but cannot prove isolation between installed accounts. A changed scope requires a fresh operator selection. Unavailable transport must not affect local execution.

## Migration Plan

No changes to existing records. Stop the probe and remove the temporary socket to roll back. Keep the inbox until private connection, execution, recovery and user acceptance all pass. See the [migration and evidence plan](../../../docs/private-execution.md).

## Open Questions

Can the intended client discover and call the installed tools using its own authenticated workspace? Which supported identity mechanism can bind the remote principal to each call?
