## Why

Local peer credentials only identify local processes. The service needs proof of the hosted user's identity before sharing any selected project.

## What Changes

- Accept authenticated Streamable HTTP over a private socket.
- Bind an external OAuth grant to one enrolled subject, client, signing key, resource and read scope.
- Exercise discovery, denials and revocation offline. Keep all hosted connections gated separately.

## Capabilities

### New Capabilities

- The private-discovery proposal gains a protected HTTP transport.

### Modified Capabilities

None in the baseline.

## Impact

The optional service uses PyJWT and cryptography. A disposable test adds OAuthLib. Enrollment requires a compatible issuer. No existing command, worker or owner policy changes.
