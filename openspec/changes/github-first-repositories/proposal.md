# GitHub-first repository creation

## Why

New project creation currently initializes both a permanent checkout and a bare
origin in the local catalog. A later GitHub attachment introduces a second
authority and requires an explicit publication/linking step. The desired
hosted workflow creates the repository in the enrolled GitHub account first.
There must be no locally initialized Git repository or fallback local origin
when creating a new hosted project.

## Scope

- Add a separate, least-privilege remote repository provisioner. It creates
  private repositories directly in the enrolled GitHub personal account,
  initializes the default main branch on GitHub, verifies immutable repository
  and owner IDs, and returns a durable receipt. Never run git init or clone
  during repository creation.
- Add an explicit remote-backed catalog state independent of local checkout
  verification. Local persistent state is metadata, project history, approvals,
  task receipts and local-only private context, not a separate authoritative Git
  origin. A worktree is an on-demand disposable execution cache from a verified
  remote commit. GitHub remains the source of truth for source and releases.
- Switch new project entry points (workspace, MCP intake and issue intake) to
  the remote-first route under the reviewed GitHub-first policy. When unavailable,
  return a recoverable blocked state; never silently create a local repository.
- Preserve existing project IDs, local-only projects, history, receipts and
  settings. No implicit migration, deletion, re-link or publication. Existing
  local-first behavior can remain as an explicitly isolated legacy/test path,
  not a fallback for one configured GitHub-first project.
- Keep approval, review and publication separate. Creation authorizes an empty
  private initialized remote only, not publishing project descriptions, files,
  conversations, examples, secrets, requesting model inference, executing code,
  or merging future changes.

## Impact

The current Rust catalog requires locally verified checkout identity in
`open`, and numerous work paths assume it. Remote provisioning needs an
isolated outbound adapter; the catalog writer must remain network-isolated.
The existing limited publication credential must not be broadened to create
repositories. This proposal deliberately splits the change into testable
vertical stages and requires a live private acceptance before enabling the new
default.
