# Project conversation

## Purpose

Give an owner one durable place to discuss, review and recover work on a Git project across sessions.

## ADDED Requirements

### Requirement: Bind the project before activation

AtomOS SHALL require a verified existing or newly created Git repository for every new workspace project and SHALL preserve the project identity across ordinary branch and display name changes.

#### Scenario: Provisioning fails
- **WHEN** the repository cannot be created or verified
- **THEN** no active project or runnable job is exposed and any partial effect is reconciled before retry

#### Scenario: Existing records have no binding
- **WHEN** a legacy project is encountered
- **THEN** its existing access remains intact and no repository is inferred or modified

### Requirement: Keep one continuous conversation

Each project SHALL have exactly one locally stored conversation. The primary view SHALL present project selection, that conversation and one composer. Search, milestones and task details SHALL navigate within the project without creating additional conversations.

#### Scenario: Return after disconnect
- **WHEN** the owner selects a project after a restart, device change or provider change
- **THEN** the same history resumes with unread activity identifiable and no thread selection or resubmission

#### Scenario: Two clients submit concurrently
- **WHEN** two authorized clients submit different entries and one repeats its submission after a lost acknowledgement
- **THEN** both see the same committed order with one entry per submission and conflicting key reuse is refused

#### Scenario: Search older work
- **WHEN** the owner follows a search result or milestone beyond the current context window
- **THEN** the view opens the original retained entry and can return to the latest position without creating a fork

### Requirement: Attribute and protect interactions

AtomOS SHALL retain owner-visible messages, decisions, proposals, activity, interruptions and outcomes locally under project access and retention rules. It SHALL distinguish the owner, named AI service, instance activity and verified results with text and appropriate icons or the configured avatar. Only independently checked evidence SHALL support a verified result.

#### Scenario: A model claims success
- **WHEN** generated text says a task succeeded but the receipt is missing
- **THEN** the text remains attributed to the provider, verification is unknown and no instance completion is fabricated

#### Scenario: A client changes projects during streaming
- **WHEN** a late event arrives for the previous project
- **THEN** only the authorized original project can display it and a foreign cursor cannot read that event

#### Scenario: Rebuild after forgetting
- **WHEN** authorized content is forgotten and a summary, search index or backup is restored
- **THEN** the forgotten content stays unavailable after reconciliation and required outstanding accounting survives

### Requirement: Explain the next decision

A return summary SHALL reconcile authorized saved selections with fresh open work and relevant evidence. It SHALL identify changes, pending decisions, reasons, options, consequences and missing evidence, distinguishing recommendations from owner decisions.

#### Scenario: Later work is outside the current selection
- **WHEN** a new item requires a decision after the briefing was saved
- **THEN** the owner can see that choice, its known trade-offs and a way to inspect the sources without repeating earlier context or implying that a choice has been made

### Requirement: Develop specifications through conversation

AtomOS SHALL support OpenSpec change proposals, requirement scenarios, design and tasks linked to reviewed project revisions. It SHALL withhold private conversation content from Git and require authority for each effect.

#### Scenario: Reviewed change is ready
- **WHEN** the owner confirms a specific revision and publication of its selected engineering content is authorized
- **THEN** only validated artifacts for that revision may be written to the bound repository and their links are retained in the project

#### Scenario: Base changed during review
- **WHEN** the draft or repository base changes before application
- **THEN** the pending write stops for reconciliation without overwriting current work or inheriting the earlier decision

### Requirement: Reconcile local workspace identity

The workspace SHALL publish a verified Git binding and one initial history event together. It SHALL distinguish creation intent, stable project ID, owner, policy version and local repository identities from mutable labels and branch names.

#### Scenario: Remote directory created before interruption
- **WHEN** a local bare origin has already been initialized but its checkpoint or project publication failed
- **THEN** no pending project is available for work and the same request can reuse a verified origin without another initialization or history entry

#### Scenario: Binding substituted
- **WHEN** an owner opens a project whose checkout, Git directory or local origin has disappeared or been replaced
- **THEN** opening fails without adopting the replacement, recreating the repository or granting execution

#### Scenario: Rename and retry
- **WHEN** a branch or display name changes and the original creation request is repeated after a lost reply
- **THEN** the project keeps its ID and current name, the first event remains unique and conflicting reuse of the creation key is refused

### Requirement: Recover private messages without replay

The local command SHALL recheck the project binding on each request, order entries by committed position, bound navigation and preserve receipts across correction and forgetting.

#### Scenario: An acknowledgement arrives late
- **WHEN** an older read position arrives after a newer one
- **THEN** the reader keeps its newer position and other readers remain unchanged

#### Scenario: An owner corrects or forgets an entry
- **WHEN** the owner submits a change against the current revision
- **THEN** the original cursor reflects the change, search excludes the prior body and a stale retry cannot restore it

#### Scenario: Intake reaches capacity
- **WHEN** a new message exceeds a configured intake limit
- **THEN** the command reports capacity without consuming its submission key or evicting earlier history

#### Scenario: A restored database disagrees with the recovery file
- **WHEN** a conversation request encounters a missing or mismatched recovery file after upgrade
- **THEN** access stops without disclosing history or replacing the recovery file

### Requirement: Separate intent from local change publication

The catalog SHALL bind a private draft to an owner message revision and require a separate authorized request for the exact reviewed files in the bound checkout.

#### Scenario: The owner approves the requirement
- **WHEN** the owner decides on the current review
- **THEN** the decision is recorded without creating engineering files or running a task

#### Scenario: The source or projection changes
- **WHEN** an approved draft, source revision, Git reference or destination changes before publication
- **THEN** the earlier approval cannot authorize changed content or overwrite existing files

#### Scenario: A local write is interrupted
- **WHEN** the reviewed directory was installed but the final receipt is missing
- **THEN** recovery accepts only the original directory identity and exact contents without repeating the write

#### Scenario: Local files match
- **WHEN** a fresh read verifies all authorized local artifacts
- **THEN** the result identifies the change and base commit without asserting task completion or remote publication

### Requirement: Select a private Git project

The owner SHALL be able to create a local Git project and switch between saved conversations through one composer.

#### Scenario: Select a different project
- **WHEN** the owner selects a workspace member after reconnecting
- **THEN** only its verified history and controls appear and no message is submitted

#### Scenario: Return to a saved selection
- **WHEN** the owner reopens the workspace in the same browser after selecting or creating a project
- **THEN** the last successfully opened choice is resolved against the authenticated list without sending a message or moving a grant

#### Scenario: Browser preference is missing or unusable
- **WHEN** storage is unavailable or the remembered project is absent from the authenticated list
- **THEN** the active project or the original project opens without requesting an unlisted conversation

### Requirement: Recover removed workspace projects

The work-enabled workspace SHALL require explicit confirmation of the selected project name to move it to Trash. It SHALL preserve repository identity, history and accounting and refuse stale lifecycle revisions, the original account project, an open provider session or outstanding work.

#### Scenario: Restore a project after restart

- **WHEN** the owner moves an idle workspace member to Trash and reconnects after restart
- **THEN** the active list and workspace operations exclude the member until the owner restores the same project with its original files and conversation

#### Scenario: Delayed confirmation

- **WHEN** a second tab resubmits an older deletion after the project has been restored
- **THEN** the workspace refuses the stale revision without changing the restored project

#### Scenario: Work remains in progress

- **WHEN** an owner attempts to delete a project with a queued assignment
- **THEN** the project stays active and the assignment is preserved
