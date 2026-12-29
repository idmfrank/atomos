# Publish verified project branches

An owner can give one project standing permission to publish future branch tasks assigned with **Start work** to one GitHub repository. This is an optional operator setup. This legacy path requires an existing local project. [GitHub-first projects](github-first-repositories.md) initialize remotely. A metadata association alone cannot enqueue delivery. Review the installation-wide implications of [sharing the issuer](github-work.md#operator-enrollment) before opting in. The local worker keeps its network isolation. An independent [publisher](../scripts/executor/github_publish.py) checks one delivery at a time after the browser closes. Neither prompts nor provider responses grant GitHub access.

## Verified README delivery

Choose **Run and publish README** when assigning a new guide to a linked private repository. That decision covers one task, its current source, the linked repository and its current publishing policy. It allows the verified root file, including its source excerpts and reported limitations, to reach repository readers. A push can trigger GitHub workflows. Use **Keep results local** if the project contains sensitive information or the request excludes publication. Linking, importing an issue and upgrading the service never release a private file.

For an earlier local assignment, use **Review delivery** in the project conversation. Review the displayed text and destination. Only **Publish README** authorizes this separate delivery. Cancel leaves all branches untouched. A new guide must pass independent verification. A missing file, existing guide with prose, uncertain evidence or unrelated changes prevent delivery.

The worker creates an immutable child commit on a separate local task branch. The private publisher requires the exact configured base or the application previously delivered under the same binding, with that parent at remote HEAD and no existing README. It reconstructs the commit with only README.md added and creates a new `atomos-<task>` ref. An existing different ref is a conflict. By default, the task branch is the only destination. To see the file, open **View README on GitHub** from the conversation. Automatic merging requires a separate project setting.

A fresh temporary Git repository fetches the remote branch and checks its commit, root file mode, full file digest and branch tip. The catalog checks the current local proof again before recording the readback. Lost confirmation after a send allows readback only. A held, cancelled, conflicting or unknown delivery leaves the issue open. Preserve the receipts and inspect both branches before taking any further action.

Pause the inbox and publishing timers and check for outstanding sends. Back up the stopped catalog, repository objects, journal and previous programs. Update the worker and workspace catalog, inbox catalog reader, web entry and publisher script together. Verify local-only results still lack a grant before restoring timers. Keep the new catalog and receipts on rollback. An older inbox reader lacks this delivery requirement, so keep closure off until the compatible reader is restored.

## Automatic merging

A private project can advance its default branch to a verified rule, accepted application or README commit. Enable this once for future assignments. Linking alone leaves it off. The GitHub panel and assignment reviews show the configured destination. Closing the browser leaves queued work running.

Use an existing private repository with a default branch at the exact publication base. Check the name in GitHub, including any generated prefix. Review workflow effects and branch rules. The GitHub App needs no extra permissions. Repositories requiring pull requests or rejecting direct updates may hold the merge. Keep those protections in place.

Pause polling and publishing before upgrading. Confirm the queue is idle and save a stopped recovery copy. Update both catalog binaries, web entry and publisher together. As the catalog owner in the protected workspace, authorize the reviewed policy and exact branch.

```sh
python3 -I -B "$PUBLISHER_SCRIPT" enable-merge "$POLICY" "$DEFAULT_BRANCH" |
  "$PROJECTS_BINARY" --publication-admin "$ANCHOR"
```

Restore the timers. The first cycle verifies the task branch. A later cycle checks the default name, tested parent and exact child commit on the task branch. The publisher reconstructs the approved files before a fast-forward. An explicit Git lease requires the previous tip to equal the tested parent at update time. No history rewrite, merge commit, branch deletion or rebase is requested. The publisher checks the result in a fresh object store. A README is compared byte for byte. Inbox completion for this delivery waits until **Default branch verified**.

Enrollment never sends a historical publication. To check one that someone has already merged, supply its recorded task ID and task commit, even if GitHub deleted the task branch.

```sh
python3 -I -B "$PUBLISHER_SCRIPT" check-default "$POLICY" "$DEFAULT_BRANCH" "$TASK" "$TASK_COMMIT" |
  "$PROJECTS_BINARY" --publication-admin "$ANCHOR"
```

This queues a read-only comparison. The default tip must be the original child or a two-parent merge with the tested base first, that child second and exactly the same tree. A later descendant, squash, different tree or absent parent needs manual review. The default name is checked again after fetching. The receipt records the observed tip at verification time.

To disable future merges while idle, use the same pipeline with `disable-merge "$POLICY"` and no branch argument. Reopen stale assignment reviews. Unlinking clears enrollment. A restored project needs a fresh binding.

After a lost confirmation a claimed update permits only readback. For a hold, inspect both GitHub refs and the saved commit before any new action. Never clear a claim to force another update. Keep closure and publishing paused if rolling back to older programs. The original checkout and static policy stay unchanged.

## Continuing from a verified merge

With automatic merging enabled, confirmation also saves the verified tip as a private starting point. The GitHub panel shows the most recently synchronized commit. Inspection, new local maintenance plans, new rule commits and records assignments can use those files. Each new assignment still needs its own review and tests. A second rule adds only its own specification, implementation and tests. The original README is inherited. Conflicting paths and arbitrary source rewrites need separate review.

The publisher still checks the actual default name and parent before creating a new branch and again before advancing the default. Independent changes, renamed branches and changed checkout identity can block publication. Compare the saved tip and both branches before starting a fresh review. The project does not pull unrelated commits, execute upstream files, resolve conflicts or rebase old jobs. Disabling enrollment or revoking the link removes the current starting point. Historical assignments retain their own source references.

### Upgrading an existing verified delivery

Pause polling, publishing and assignments, save a stopped recovery copy including the project Git objects, then update both catalog readers, web entry and publisher together. For an already verified project, independently confirm the current private default matches the latest merged receipt under this enrollment. As the catalog owner, import that receipt once. Use the exact raw commit from an independently fetched two-parent merge. Supply an empty input file for a fast-forward.

```sh
python3 -I -B "$PUBLISHER_SCRIPT" sync-default "$POLICY" "$TASK" "$TIP" < "$COMMIT_INPUT" |
  "$PROJECTS_BINARY" --publication-admin "$ANCHOR"
```

The result must say `synchronized` with the expected tip. Check the project file list and previous inbox evidence before resuming services. This upgrade operation makes no remote request. Never substitute another tip or delete a receipt to force a match. Restore the saved catalog and its matching repositories together if the upgrade fails. Future enrolled merges record their own starting point automatically.

## Accepted applications

Open **Preview app** and check the repository shown next to **Accept and publish**. That single decision queues the checked commit on a new `atomos-<task>` branch. It includes `index.html`, `tests.cjs`, the task briefs, their specifications and any generated [README](git-projects.md#project-documentation) and reviewed screenshot. Review these materials for sensitive information. Feedback and conversation records stay local. GitHub workflows may run. In an empty repository the first branch may become the default. The publisher never updates an existing branch or merges into main.

Only a checked single-file preview from an eligible writing task with a recorded live response can use this path. A private repository policy is required for delivery. A simulation or an unlinked review stays local. Linking later never publishes earlier acceptances. An open review with a different destination or policy must be reopened. Requesting changes and dismissing the preview queue nothing.

Upgrade the web entry, catalog and publisher script together with publishing paused. Verify the stopped backup, pending deliveries and existing bindings before switching. Keep the issuer and project-specific policies separate. A previous publisher cannot handle an application package. Preserve the current catalog when rolling back and reconcile any outstanding delivery before restarting timers.

After acceptance, use **Latest** to see progress. A queued decision survives closing the browser. A held delivery requires checking the local build and policy. Inspect the remote branch after a conflict or uncertain delivery. Follow [recovery and revocation](#recovery-and-revocation) before changing a link.

## Before linking

- Review the destination, repository visibility, branch rules and workflows triggered by pushes, including any secrets those workflows can access. Use a dedicated private repository for initial verification. For rule tasks the grant discloses the four approved OpenSpec files, the generated Python function, its tests, any generated README and Git metadata. Examples can contain private data. The worker does not export messages, local uncommitted files or provider credentials.
- Start from a local project whose current Git base is already the exact default commit on GitHub. A new project with no parent may instead target a completely empty repository with the explicit `empty` policy. Its first task branch may become the default. Subsequent deliveries require a matching base. Importing an unrelated history, rebasing branches, changing the default branch name, combining divergent histories, pushing tags and synchronizing a changed checkout are outside this release.
- Register a **private GitHub App** for the owning account. Disable webhooks. Grant repository Contents read and write plus the required Metadata read. Grant no other permissions. Install with **Only select repositories**. Add projects to this installation as needed. Confirm the app ID, installation ID, repository ID, canonical owner/name and visibility independently in GitHub. The private app setting is an operator check. The issuer rejects all-repository installations, suspended installations, unexpected permissions and repository mismatches.
- Keep the app signing key in a protected administrator-only file outside the catalog, release and repositories. Only the isolated issuer receives that key through systemd. It requests a [short-lived installation token](https://docs.github.com/en/apps/creating-github-apps/authenticating-with-a-github-app/generating-an-installation-access-token-for-a-github-app) for exactly one numeric repository ID. Before releasing it the issuer checks the accessible repository list, ID, owner/name, visibility and availability. Git uses a private temporary HTTPS configuration scoped to that repository. Neither users nor workers need a personal access token, an account SSH key or an interactive login for each push.

## Workspace linking

Select the GitHub status under the project name. **GitHub · Local only** means this project has no active connection. Add the destination to the private app's selected repositories in GitHub, then have the administrator complete the checks below and prepare the project services and policy. Do not enter a key in chat.

For browser confirmation, replace the direct link command in step 3 below with the following command. Run it as the catalog owner in the private catalog directory. Only offer a verified private repository. The offer stores one inactive choice for this project. No remote discovery or verification takes place in the browser.

```sh
python3 -I -B "$PUBLISHER_SCRIPT" offer "$POLICY" |
  "$PROJECTS_BINARY" --publication-admin "$ANCHOR"
```

Choose **Latest** and **Link GitHub repository**. Check the project, exact destination and future disclosure before choosing **Link repository**. The server consumes one ticket for the current project revision after rechecking the local base. A link queues no existing work. Confirm the name after reconnecting, then complete step 4. The displayed name indicates a saved binding. Verify remote delivery separately.

To cancel an unused offer, use the same command with `withdraw` in place of `offer`. Withdraw stale offers before reconfiguring a project. After a completed link use the existing revocation process. A moved base, different project, replacement ticket or Trash cycle invalidates an open confirmation.

## Private configuration

An operator prepares the private GitHub App and per-project policy. The owner can then confirm that specific repository in the browser. Provision a root-owned JSON policy at an absolute path under protected parent directories. Limit read access to the operator, catalog owner, issuer and publisher. Replace the sample identifiers and use the exact case of the GitHub name.

```json
{
  "project": "<32 lowercase hex project id>",
  "repository": "example/assembly",
  "repository_id": 30,
  "visibility": "private",
  "app_id": 10,
  "installation_id": 20,
  "base": "<40 lowercase hex shared base commit or empty>"
}
```

1. Test a stopped recovery copy. Use matching web and catalog builds with `browser-session` and `workspace-work`. Enable local commits first. Install the reviewed script and programs under administrator control. Use separate unprivileged publisher and issuer identities for each project. Keep the catalog, account and other projects inaccessible to both. Install Python 3.11 or newer, Git, OpenSSL and system CA certificates.
2. Render the following units. Replace PROJECT and each matching placeholder with the reviewed project ID, workspace anchor, accounts, absolute release paths, catalog, policy and signing key path. Use paths without spaces or unit specifiers. Keep both private sockets exclusive to the project publisher. Verify unit syntax, filesystem restrictions and socket access on an isolated installation. Limit network access to necessary DNS and HTTPS for the GitHub API on the issuer and GitHub Git transport on the publisher. Merging enables no units.

| Templates | Installed names |
| --- | --- |
| [Catalog socket](../deploy/github-catalog.socket.in) and [service](../deploy/github-catalog@.service.in) | `atomos-github-PROJECT.socket` and `atomos-github-PROJECT@.service` |
| [Issuer socket](../deploy/github-issuer.socket.in) and [service](../deploy/github-issuer@.service.in) | `atomos-issuer-PROJECT.socket` and `atomos-issuer-PROJECT@.service` |
| [Publisher](../deploy/github-publish.service.in) and [timer](../deploy/github-publish.timer.in) | `atomos-publish-PROJECT.service` and `atomos-publish-PROJECT.timer` |

3. As the catalog owner in its private directory, review the exact policy and authorize future publication once. The first command emits a control frame without opening the key or contacting GitHub. The second stores the binding in the guarded catalog. No browser route accepts this control frame.

```sh
python3 -I -B "$PUBLISHER_SCRIPT" link "$POLICY" |
  "$PROJECTS_BINARY" --publication-admin "$ANCHOR"
```

4. Only after authorization, start both sockets and the timer. The first run checks after 30 seconds, then every two minutes after completion. Without eligible work the publisher requests no token and opens no network connection. Routine deliveries require no further approval, provider session or open browser. Confirm the destination on **Assign and publish**. A changed policy invalidates an outstanding preview. Unlinked projects remain local. Linking never queues existing assignments. Failed checks and simulated Codex responses cannot publish.
5. The conversation reports a local commit separately from remote verification. **View verified commit on GitHub** appears only after exact branch readback. This is a delivery receipt at that moment. It does not certify later branch contents or hosted test results.

## Recovery and revocation

For rule tasks the catalog records the policy at assignment and queues a delivery in the transaction that saves the successful commit. It rechecks the assigned checkout, task, published revision, generated content and exact local branch before permitting the write. A rule adds six approved implementation and specification files. An accepted application adds the HTML and test suite plus one task brief and specification pair per task. New branches also get a generated README unless the base already has one. A checked application may include one reviewed preview.png. The publisher reconstructs exactly what the recorded commit contains, including older results without these additions. Both paths use a fresh temporary Git repository. If a parent is required, the publisher fetches only the pinned default tip with depth one. It reconstructs the Git commit and compares its ID with the local receipt. No project Git configuration, hooks, source checkout or arbitrary refspec is used for transport.

The publisher claims one delivery before a single creation attempt. An empty expected old value in the [Git lease](https://git-scm.com/docs/git-push) requires the task branch to be absent at update time. A matching branch needs no push. A conflicting branch stays intact. After a lost response or process restart, a sending task permits readback only. Unavailable readback leaves it pending. A missing branch after a claim, conflict or failed preflight requires operator review. There is no automatic resend. Never delete a conflicting remote branch or reset the journal to retry. Verify the repository, ref and commit independently before approving new work.

## Trash and restore

Moving a project to Trash advances its revision. A correctly scoped poll for the former binding returns idle while in Trash and after restore. The publisher obtains no token and makes no remote request. Unknown policies still fail. Queued and sending work blocks the move. Reconcile those deliveries before proceeding.

A timer can still wake for a local check. For a long-lived removal, verify the project ID, Trash state and empty queue, then stop and disable only its publisher timer. Inspect earlier failures before clearing the failed state of that publisher and any corresponding per-connection catalog units. Leave other projects alone. Trash does not revoke the GitHub App installation.

After restore, keep the timer stopped. Reconcile old receipts and revoke the stale binding using the original policy. Prepare a new link, confirm the destination and verify an idle poll before enabling the timer. Only new eligible work can publish. If rolling back to an older catalog, disable retired timers first to avoid repeated refusals.

## Unlinking

To unlink, stop the timer, allow in-flight work to finish and reconcile any pending claim first. Repeat the control pipeline with `revoke` in place of `link`, then retire both sockets and remove this repository from the GitHub App installation. Unsent assignments are cancelled for publication only. A restored project needs a fresh binding. Stop publication before changing the installation, visibility, base, name or ownership. For suspected compromise, suspend access on GitHub immediately and rotate the signing key. No local work or GitHub branch is erased.

Run [offline checks](resource-budget.md#github-publication-checks) before deployment. A local Git fixture cannot establish GitHub authentication, repository rules or real network reachability.
