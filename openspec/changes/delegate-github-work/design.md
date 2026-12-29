## Context

A repository can be selected independently of workspace membership. Provisioning, publishing, inbox and inference credentials are separate. Use a new disabled-by-default repository grant. A separate work issuer can reuse the existing publisher App key. Review installation-wide permissions before enabling sharing. Legacy publisher tokens remain contents-only.

## Decisions

Use a private per-enrollment SQLite journal, an authenticated Unix intake socket and a separate asynchronous worker. The enrollment pins the OAuth policy digest, private repository ID, owner and repository, permitted files, tests, grant deadline and draft authority. Keep source in disposable private directories. Journal request metadata, immutable pins, checks and outcomes. Treat GitHub text and source as untrusted. Only the reviewed instruction and bounded file may reach the account bridge.

An issue targets main. A PR targets its same-repository head, with a separate review of the base. Never modify either target ref. Use a deterministic new branch and one draft. Recheck before external effects and after publication. An interrupted or ambiguous effect is held for inspection without automatic resubmission.

## Risks and rollback

A separate account service holds vault access. Existing mobile budgets are independent. An owner confirmation is an assertion through the delegated account, not independent proof of the speaker. A call can exhaust included capacity. A draft push may trigger repository automation. Limit the pilot to a private test repository without workflows. Disable the timer and socket, remove enrollment, retain receipts and inspect incomplete effects before any replacement.

## Verification

Use synthetic GitHub and account transports, a disposable issuer and kernel-isolated tests. Prove the previous tool set remains unchanged. Require a separate phone grant and independent readback before live work.
