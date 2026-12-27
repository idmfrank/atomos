## Why

A read-only client needs to continue across token expiry without sharing a host password. Moving beyond one sample also needs explicit owner selection that cannot silently widen after restore, renewal or fallback.

## What changes

- Keep refresh credentials with the OAuth client and issuer. Opt in to a bounded local grant for one owner and client, independently of access token lifetime.
- Bind discovery to a verified workspace and explicitly selected active project generations. Add a private local review command and a separate optional inbox restriction.
- Qualify renewal and withdrawal offline. Gate any real selection on a separate owner decision and independent client tests, including mobile.

## Impact

Changes private discovery, its reader and optional inbox configuration. Existing sample and inbox configurations remain compatible. No new remote tool or execution permission.
