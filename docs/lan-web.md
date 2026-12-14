# Authenticated LAN web interface

The atomos-web Rust process serves local browser assets over HTTPS and owns the existing synthetic worker directly. It is a control plane, not a planner or privileged executor. It supports login/logout, durable submission, metadata activity, task/action inspection, cancel and conservative resume. Learning, external approvals and models remain unavailable. Explicitly configured local mode exposes bounded file actions; synthetic mode still grants no tool authority. [Contract](mvp-contract.md) | [Worker](worker-service.md) | [Security](threat-model.md).

## Linux owner authentication

The configured owner must be a local OS account matching the service's real UID. Root execution is rejected. A dedicated root-owned, non-writable-by-others /etc/pam.d/atomos-web policy must exist before startup; missing policy fails closed. The reviewed [policy template](../deploy/atomos-web.pam) uses pam_unix authentication and account validation, rejects invalid/locked/expired passwords/accounts and opens no PAM login session. It does not change passwords, supply a shell, grant sudo or read shadow itself. A wrong owner cannot authenticate through the service.

PAM runs in a short-lived instance of the same executable, under the same unprivileged UID. Credentials travel through bounded private stdin, never arguments, environment, URLs, task records or diagnostic output. Environment is cleared, output discarded, concurrency is one and the parent kills/reaps the helper after four seconds. Application-owned credential buffers are cleared on drop; this is not a claim that every library/OS/browser memory copy is erased. No owner credentials are used in automated tests.

The OS password is checked at login, followed by PAM account validation. Sessions last at most 15 minutes without refresh; an account/password change does not immediately revoke an already issued session. Logout or service restart invalidates sessions; new login uses current OS policy. Passwordless/SSH-key-only accounts need a supported OS password before this login mode works. MFA, directory accounts, password changes and multiple owners are outside this slice. Do not edit the system's common login or SSH PAM policy.

## HTTPS and browser boundaries

No HTTP listener. Certificate/key, config and task store are private files outside the repository. Install/trust a locally generated host certificate before entering OS credentials; verify its fingerprint through the existing trusted SSH session. Certificate SAN must match the browser hostname. Protect the key and plan expiry/renewal. A self-signed host certificate is supported, but no automatic browser trust, public CA service or public DNS challenge is used. Mutual TLS is not enabled; adding per-device client certificates is a separate option.

Configuration requires a numeric private/loopback bind address and port, one exact lowercase Host authority (including a nondefault port; omit port 443), and at most 16 explicit private/loopback CIDRs. Wildcards, public addresses, link-local scopes, mapped IPv6 and subnets extending into public space are rejected. One listener uses one address family; IPv6 access must be explicitly configured/tested rather than relying on a dual-stack wildcard. Peer CIDR checks occur before TLS. Forwarding headers/proxies are rejected; no public tunnel, port forwarding or implicit forwarded-address trust.

PAM login and mutations require the exact configured HTTPS Origin. All requests require the exact Host; cross-site Fetch Metadata is rejected. Protected reads/events require a valid cookie; mutations additionally require a random session CSRF token. No CORS permission is returned. Sessions are kernel-random, in-memory, capped at four (oldest evicted), and sent as __Host-atomos cookies with Secure, HttpOnly, Path=/ and SameSite=Strict. Login is limited to five attempts per rolling minute across the instance. This bounded global throttle can delay the owner after abuse; it is not per-device lockout protection or a replacement for LAN access controls.

Assets are compiled into the executable. No CDN, analytics, outbound browser requests or arbitrary HTML rendering. Strict CSP disallows inline scripts/styles and framing; responses are no-store with restrictive referrer/content-type headers. Render task/action data as text. Certificate trust, intended LAN reachability, firewall/IPv6 exposure, boot/session policy and device-load responsiveness remain deployment qualifications.

## API and reconnect

| Route | Contract |
| --- | --- |
| GET /, /app.js, /app.css | Public static login shell; no owner/device inventory |
| POST /api/login | JSON username/password, exact Origin/Host; OS validation issues session/CSRF |
| GET /api/session | Authenticated CSRF and mode and local scope when configured |
| POST /api/logout | Session/Origin/CSRF protected; does not cancel work |
| POST /api/tasks | Key and goal, plus request and scope in local mode. Reusing the same submission returns the original task |
| GET /api/task/{id} | Bounded task metadata without goal/key disclosure |
| GET /api/task/{id}/actions | At most 32 action statuses, committed-effect presence and verification |
| GET /api/task/{id}/result | Authenticated inspection of a verified local output and action summary when available |
| GET /api/events?after={cursor} | At most 64 durable metadata transitions; no submission side effect |
| POST /api/task/{id}/cancel | Empty JSON object; durable cancellation, preserving completed effects |
| POST /api/task/{id}/resume | Empty JSON object; only worker-reconciled interrupted fixture work |

In synthetic mode goals remain opaque labels for one fixed counter action. A completed task verifies that fixture, not the natural-language goal. An unknown effect stays ambiguous. This interface grants no external approval or administrative authority.

In local mode, **Sample report status** accepts [declared commands](durable-local-tasks.md#sample-report-command) and hides path and content fields. The browser displays verified evidence on completion. Use **Inspect** after reload to retrieve the saved result. Other local operations use the goal as a label.

For new report tasks, submission and status responses include `report_policy` with the task ID, opaque agent ID, proposer role, policy, capability, resource, limits, decision and reason. **Inspect** presents the decision alongside the task outcome. A blocked queued read can show `dispatch_denial: binding_mismatch` alongside the original allow decision. A missing sample instead shows an attempted dispatch with no verified output. The [report binding](durable-local-tasks.md#report-identity-and-policy) stays private. Neither a session token nor an agent ID belongs in a task submission body.

### Mock report requests

Choose **Mock · Explain sample report** or **Mock · Test a different report**. Use the same supported goal, key and scope as a direct submission, with a fresh key for each new task. Only the request object changes.

```json
{"op":"mock_report","scenario":"explain"}
```

Use `substitute` for the denial case. Clients cannot provide a proposal, tool path, identity or policy. The mock request is available only in local mode. In **Inspect**, `report_policy.mock` identifies the proposed resource alongside the authorized resource. A refused substitution has reason `resource_mismatch` and zero dispatches. Only a completed mock task provides an action with `route: mock`, `model_calls: 0` and a `simulated_explanation` alongside the verified output.

### Reconnect

The browser retains one unconfirmed submission in tab-scoped sessionStorage, including the key, goal (up to 8 KiB) and any local request and scope. It saves before sending; failed responses/reload reuse that key. Never automatically resubmit on reconnect or invent a fresh key after an unconfirmed response. Accepted working context is cleared. No password, session cookie or full transcript is written to web storage. Tab-scoped pending context is still private local data; shared-browser access is outside the threat model.

The activity view rebuilds by reading durable events from zero on login/reload, keeps at most 100 visible task records and polls at most every two seconds while visible. Older tasks remain inspectable by ID. It follows pages incrementally, so large history may take time to catch up. Invalid cursors reset the read cursor, never execute work. No event expiry/compaction or bulk snapshot API is added. Closing a tab or logging out does not cancel accepted tasks. Restart requires a fresh session but keeps task identity/state.

## Configuration and operations

Use the port in host for nondefault HTTPS ports; for port 443 omit it from host, matching browser normalization.

No default listener, automatic configuration, store initialization, certificate generation or system installation. The process accepts only --config pointing to an absolute canonical owner-private regular file (0600, no symlink/hardlink). Config JSON rejects unknown fields:

```json
{
  "bind": "<PRIVATE_LISTEN_ADDRESS>:<PORT>",
  "host": "<CERTIFICATE_HOSTNAME>:<PORT>",
  "allow": ["<EXPLICIT_PRIVATE_CIDR>"],
  "owner": "<LOCAL_OS_OWNER>",
  "store": "<ABSOLUTE_PRIVATE_TASK_DIRECTORY>",
  "cert": "<ABSOLUTE_PRIVATE_CERTIFICATE_PEM>",
  "key": "<ABSOLUTE_PRIVATE_KEY_PEM>"
}
```

Paths and concrete values are private deployment information. The optional delay field (0..30000 ms, default zero) delays only the synthetic fixture for cancellation tests. Initialize a fresh store explicitly through the maintenance task process; never reset an existing store. The parsed user [service template](../deploy/atomos-web.service.in) has bounded restarts and TERM/INT shutdown. It is a template, not an installed/boot-qualified unit. Existing SSH/recovery stays separate.

Linux build dependencies include PAM development headers/library and libclang for the pinned PAM binding generator, in addition to existing Rust/SQLite tooling. Web declares Rust 1.95 and the manual deployment workflow pins that toolchain. Check tasks on 1.77 and core on 1.75 separately in development. Do not run web/workspace builds on the control client.

PAM's OS helper may rely on setgid/setuid. Do not blindly apply NoNewPrivileges/RestrictSUIDSGID or run the web process as root to work around login failure. Review and qualify the chosen PAM/supervisor arrangement before enabling real privileged tools. Same-UID/root tampering and unrestricted egress are not confined by this web process.

### Release and recovery

Use a checksum-verified build from the reviewed source. Record the prior executable, unit and configuration privately. Back up affected state consistently and test restoration on an isolated copy before switching versions. Test delayed network availability with a bounded wait for the selected address. Fail closed if the intended address is unavailable.

After activation and after an approved reboot, verify SSH, certificate trust, login, unauthorized session rejection, reconnect and retrieval of a committed task. Confirm the expected listener scope, zero idle provider traffic and no duplicated work. On failure, stop new dispatch and reconcile in-flight effects. Restore the prior compatible release and configuration. Preserve newer receipts, account identities and unresolved reservations. Review incompatible data recovery separately.

## Bounds and validation

Two async runtime threads, at most four blocking task requests, sixteen accepted connections, a sixteen-command actor channel, no implicit request retry. TLS/header/body deadlines are three seconds each; total connection lifetime is fifteen seconds and HTTP keepalive is disabled. Headers are capped at 32 with a 16 KiB parser buffer; serialized JSON bodies at 52 KiB so escaped 8 KiB goals fit. Login password is nonempty, NUL-free and at most 1024 UTF-8 bytes. Actor admission, storage limits and five-second unconfirmed reply behavior remain unchanged. No raw access logs or OS/PAM diagnostics are emitted.

```bash
bash scripts/test-web.sh
```

Server-safe fixtures cover Rust HTTPS/certificate/peer/request protection, task identity/action history/cancellation, session limits/expiry and Node browser-state replay. The only authentication substitute is compiled into the Rust unit-test executable, never a feature, environment variable or production runtime option. For affected deployments, the manual [web check](resource-budget.md#which-checks-run-when) runs on a disposable hosted runner. Its tests create a disposable Linux account/PAM policy, verify real password/account failures, IPv4/IPv6, restart and 30 HTTPS cancellation trials, then remove their fixtures. The hosted Chromium journey checks login, submission, reload, inspection, text safety, local requests, mobile layout and logout. It uses only a generated localhost certificate and synthetic data; browser ignore-certificate-errors in that fixture is not deployment advice. Screenshots contain hosted fixture UI only.

These fixtures cover parts of A05–A07 and A11. Integrated reboot, load and soak testing require separate release evidence. Keep deployment results private.

## Real tool integration boundary

The [opt-in durable local worker](durable-local-tasks.md) uses a distinct store policy and immutable scoped requests, durable intent/receipts, pinned isolated processes, independent file/recovery verification and conservative interruption. Synthetic mode is preserved. Local mode requires explicit setup and never resets or silently migrates the existing store. No natural-language planning, administration, external inference or learning is added.
