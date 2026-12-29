## ADDED Requirements

### Requirement: GitHub-first hosted repository
A new hosted project SHALL create its source repository directly in the
explicitly enrolled GitHub account. It SHALL be private by default, initialize
a main branch remotely, verify its numeric owner/repository identities and
initial commit, and register it only after verification. Creation SHALL NOT
initialize any local checkout, permanent bare origin or fallback Git repository.

#### Scenario: Successful remote-only creation
- **WHEN** the enrolled owner approves an exact new repository slug
- **THEN** an isolated adapter creates exactly one private repository in that account
- **AND** verifies its main branch and stable numeric IDs
- **AND** the catalog stores a durable identity without creating local Git objects.

#### Scenario: No remote access
- **WHEN** a configured hosted creation lacks access, receives a conflict, or cannot be verified
- **THEN** the request remains blocked or requires readback
- **AND** no local repository is created or unrelated remote repository adopted.

### Requirement: Idempotent remote effect
The creation authority SHALL be distinct from task execution and publication.
The exact request intent SHALL be durably bound to its key before the first
external effect. An uncertain send SHALL permit readback only.

#### Scenario: Acknowledgment lost
- **WHEN** a creation POST completes but confirmation is lost
- **THEN** repeating the same request does not issue another POST
- **AND** reconciliation only verifies a matching private repository with the original correlation and pinned identity.

#### Scenario: Conflict
- **WHEN** the same key has different input, a name is already reserved, or the remote owner differs
- **THEN** the operation is refused and no existing repo is linked, deleted or modified.

### Requirement: Disposable execution and legacy safety
A hosted project SHALL be viewable without any local Git repository. An
approved execution may fetch a pinned remote base to a private disposable
working copy. It SHALL NOT create a permanent independent local origin.
Publication and merge SHALL retain separate review and authorization.

#### Scenario: Reopen
- **WHEN** the workspace is closed and reopened with no working copy
- **THEN** the project's identity, conversation and receipts are restored from catalog metadata.

#### Scenario: Start approved work
- **WHEN** a verified project task requires source files
- **THEN** fetch only the authorized repository and base in a disposable workspace
- **AND** refuse unexpected remote drift and retain independent test evidence.

#### Scenario: Upgrade existing projects
- **WHEN** GitHub-first mode is enabled for new hosted projects
- **THEN** existing project identities, checkouts, history, permissions, and receipts remain intact
- **AND** no prior local files are sent or removed.

### Requirement: Explicit hosted request scope

The workspace SHALL require the exact destination on a new hosted project.
The resource SHALL require separate project provisioning permission for both
creation and receipt inspection. A saved approval for unrelated local work
SHALL NOT authorize a hosted fetch.

#### Scenario: Permission withdrawn
- **WHEN** the authorizing policy changes while a request is pending
- **THEN** the broker cannot claim the original approval to create a repository.

#### Scenario: Read task
- **WHEN** the approved task specifies the exact repository, main commit and README
- **THEN** check the pinned regular file and report its digest after cleanup
- **AND** withhold publication, execution of repository code and merge rights.
