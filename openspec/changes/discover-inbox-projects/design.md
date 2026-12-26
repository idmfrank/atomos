## Context

Keep the unresolved task at the requester. The catalog is authoritative for active membership. Neither the inbox adapter nor the requester maintains a second project database.

## Decisions

- Use a fresh open issue with exactly version 1 and kind list_projects. Reject duplicate fields, comments, pull requests and other versions. Use strict numeric identities, the selected private installation and an independent deployment flag on the catalog socket. The adapter needs replies and an explicit discovery policy tied to the workspace and an issue-number cutoff. No upgrade migration or automatic responses to earlier issues.
- The catalog limit is 32 projects. Return a single consistent read of eligible members including the anchor and unlinked projects. Sort by the 32-character lowercase hex ID and group in pages of eight. Return one empty page when empty. Fail closed on overflow. Return only name (1 to 64 UTF-8 bytes) and ID per member. The private RPC limit is 8192 bytes.
- Deliver all pages together in one ASCII JSON code block under 16384 bytes, with version, kind project_list, issue identity, exact body revision digest, receipt, total and pages. Escape markup and handles. Check the authenticated issue and private enrollment again immediately before a single attempted write. Store only receipt and digest evidence in the adapter journal. On uncertain delivery reconcile the exact bot comment on that issue, never repost. Require operator review if it cannot be found.
- The requester keeps the unchanged task fields. Only a trusted, already verified ID can skip discovery. Otherwise correlate the response and require a human choice from the returned IDs. Submit a fresh v1 create_task. Membership and Trash generation remain authoritative at adoption. A list confers no grant.

## Rollout

Ship disabled. Exercise synthetic catalogs, poll recovery and old envelope tests, then verify delivery with fictional data before enabling a real workspace. An owner-approved trial may reuse the enrolled private inbox and app with an isolated journal, a single pinned test issue and no access to the real catalog. Exclude the trial issue at enrollment. Reverse both switches to disable and retain prior delivery receipts.
