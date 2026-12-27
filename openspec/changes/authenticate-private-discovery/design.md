## Context

The tunnel client can carry a bearer header to an HTTP origin. A local stdio session cannot establish a hosted user.

## Goals / Non-Goals

Authenticate the grant on every read and keep the catalog offline. Exclude remote mutations, a new identity provider, raw task access and administration.

## Decisions

Use a stateless resource with a fixed local executable, listener and scope. Preconfigure the issuer key and dedicated OAuth client. Keep authorization and refresh at the issuer. Check the current grant before dispatch and before returning data. Restrict the tunnel identity to a separate Unix socket.

## Risks / Trade-offs

Pinned keys require rotation. A stolen bearer remains useful until rejection or expiry. Local policy withdrawal blocks new requests. Per-request processes cost startup time but isolate state and bound lifetime. Separate hosted tests must cover login, audience selection, forwarding and revocation.

## Migration Plan

Use only an isolated disposable selection first. Verify client availability before any announcement. Restore the previous empty tool catalog and revoke the grant on failure. Keep the inbox available.
