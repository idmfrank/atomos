# GitHub-first projects

Hosted enrollment applies to all new projects in one workspace. The operator
selects one personal GitHub account. Project titles and repository names are
separate. Only the repository slug and an opaque creation marker leave the
workspace. GitHub initializes a private repository with its own README on
`main`. Existing local and linked projects retain their identities, checkouts,
task history, approvals and delivery policy.

## Request and verify

- In the workspace, enter a project title and confirm the displayed owner and
  slug. For a new inbox draft, review the same destination before accepting.
  Use **Latest** to check progress. Resume an accepted draft after verification
  to add its message exactly once. An issue by itself cannot create a repository.
- In Discovery, first check `list_projects`. Request a unique lowercase slug of
  up to 64 letters, digits or hyphens with alphanumeric ends. After explicit
  confirmation call `create_github_project` with `project_name`, `repository_slug`,
  `owner_login`, `confirmed: true` and a new 32-character lowercase hexadecimal
  `request_id`. Store that ID. Call `get_repository_status` with just the original
  `request_id`. Both require project read, write and provision scopes.
  Hosted connections omit the local `create_project` tool.
- A pending request has no usable project. A verified receipt includes
  `project_id`, numeric `repository_id` and the pinned `main` commit. Use that
  exact project ID and name for task intake. A blocked request requires operator
  review. An unknown result may already exist remotely. Never change the key,
  delete the repository, edit its description or retry the POST to resolve it.

### First supported task

Submit “Verify repository README.md” to the verified project. Start planning,
inspect the question, answer `repository` and review the exact account, repository,
file and base. Only `approve_work` for that review queues the read. Inspect
`get_task_status` and `get_task_result` for task 1 at the submitted position.
The broker requests read access to the selected repository alone. It checks
the private identity and branch, follows the approved commit, tree and regular
README blob, verifies the Git object ID and materializes that single file in
a private temporary directory. It reopens the file, checks its bytes, removes
the temporary copy and checks remote identity and base again. Success records
a SHA-256 digest and completion time. No repository code runs. A changed tip
or replacement repository fails the check. Other hosted implementation,
publication and merge operations remain unavailable. Existing publication
approvals apply only to their original bindings.

## Operator enrollment

1. Use a dedicated private GitHub App with Repository creation write, Contents
   read, automatic Metadata read and no other permissions or webhook events.
   Use one selected-repository installation on the enrolled personal account.
   Check the account's new repository branch setting is `main`. The
   [creation endpoint](https://docs.github.com/en/rest/repos/repos#create-a-repository-for-the-authenticated-user)
   uses the account default. A mismatch stops verification. The adapter never
   renames a branch. Keep the publisher and inbox grants separate.
2. Install the two Python modules from `scripts/executor` in a trusted
   read-only directory with PyJWT and its RSA backend. Seal the registration
   as a systemd encrypted credential named `registration` with the app's
   numeric `app_id`, app `slug`, private PEM `key` and numeric `owner_id`.
   Use a dedicated locked service identity with a private 0700 ledger outside
   the catalog. The ledger path must be canonical. The broker checks the app,
   installation, permissions and owner before minting a short-lived token.
3. Stop intake, workers, web access and timers. Verify a stopped backup including
   the history guard, all existing repositories, and the separate ledger if
   present. Rehearse on an isolated catalog. Use the workspace-work catalog
   binary. Place a protected JSON policy at an absolute path, readable by the
   catalog and broker. Set `anchor` to the existing workspace anchor ID,
   `owner_login` and `owner_id` to the reviewed personal account, `enabled`
   to true, `expires_at` to the UTC Unix deadline, `discovery_policy` to the
   protected resource policy path and `only_slug` to the pilot slug or null
   for owner-selected names. From the catalog directory run
   `atomos-projects --enable-hosted /protected/hosted.json` as the catalog user.
   This irreversible mode switch pins the policy bytes, preserves legacy rows
   and installs a database guard against new local provisioning.
4. Render the hosted socket, per-connection service, provision service and
   timer templates under `deploy/`. Grant the catalog service read access to the
   policy files. Keep the catalog network isolated, the socket private to the
   broker, and the broker outside the catalog. The socket listener is PID 1.
   Test wrong peers and an idle turn before starting the timer. The polling
   service checks one action per invocation and never asks GitHub when idle.
5. Set the Discovery resource policy's `provision` to the same login. Preserve
   the enrollment and expiration. Require a fresh owner grant including
   `projects:provision` on the existing client. Verify old grants cannot create,
   refresh tools and check status before requesting anything live.

## Recovery and release checks

Keep the catalog, guard and independent sender ledger together for recovery.
An attempted claim precedes any creation POST. Lost replies allow only bounded
readback of the exact marked repository. An expired or withdrawn policy blocks
further authorization. A verified remote receipt survives failure to import.
Stop the timer and socket for revocation. After a possible POST, preserve both
journals and reconcile before exposing any previous configuration. Never
restore an old local creator as a fallback.

Run `python3 -B -m unittest test_github_provision test_hosted_broker` in
`scripts/executor`. Run `python3 -I -B scripts/test-hosted.py` in the offline
Discovery test environment with the workspace-work and private-discovery
features, the browser test binary and a disposable catalog. Include the old
intake, planning, task control, delegation, inbox and publication suites.
Run a separately authorized live private trial before enabling a workspace.

## Associate an existing private project

Keep the original project and its local history. Do not create another project or use publisher enrollment for this purpose. A metadata association records a GitHub identity and a snapshot of main. It grants no content transfer, sync, execution or publication. Existing stores remain private and unchanged.

1. Review project ID, title, local binding, commits, remotes, active membership, outstanding work and deliveries. Only original active legacy projects with a local origin and no conflicting destination are eligible. The slug must match the lowercased title with whitespace joined by hyphens. A separate explicit decision is required to initialize a missing private repository remotely. Do not reuse a provisioning trial.
2. Verify the canonical name and numeric ID independently with authenticated GitHub reads of `repos/{owner}/{slug}` and `repositories/{id}`. Require the same private, active repository and owner IDs and the default branch main. Compare `git/ref/heads/main` with `commits/main`. Stop on redirect, rename, drift, scope loss or unexpected content. Review any content movement separately.
3. Rehearse on a disposable catalog. Stop writers and verify a recovery copy before applying. The operator supplies trusted readback to the offline catalog CLI on stdin. The CLI cannot authenticate GitHub. Run `atomos-projects --review-association` in the catalog directory with a JSON object containing only `snapshot`. Its fields are project_id, project_name, owner_login, owner_id, repository_slug, repository_id, private, default_branch and main (the full lowercase commit ID). Verify the displayed snapshot, obtain exact owner approval, then repeat the remote checks immediately before recording.
4. Supply the identical snapshot and review fields to `--associate-legacy`. Catalog changes invalidate the review. One transaction records the reference and reserves its name and identity. On an uncertain result use `--association-status` with the JSON project ID string on stdin. Do not replay. Independently compare all previous application records, files and Git refs, then verify both GitHub routes again. Preserve the stopped backup and stop on mismatch.
5. A client with the existing provisioning permission can call `get_repository_status` with just project_id for this recorded association, or just request_id for a creation receipt. The recorded timestamp and main commit describe the operator's readback at enrollment. Neither is a fresh network check. Restored projects require separate review.

Run the offline hosted catalog suite with `scripts/test-hosted.py` to check admission, duplicate and stale decisions, scoped lookup and the original creation flow.
