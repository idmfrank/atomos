# Written deliverables

## Purpose

Complete a group of related writing tasks from one reviewed draft and record the results for local review.

## Requirements

### Requirement: Review a writing assignment
The workspace SHALL try the local application first and keep the writing decision separate from provider authorization.

#### Scenario: A recognized writing plan
- **WHEN** the owner reviews and queues a saved list of writing tasks
- **THEN** one project job waits with no request authorized

#### Scenario: Duplicate submission
- **WHEN** the same assignment is submitted again
- **THEN** it returns the existing job without a second request

### Requirement: Check the draft before committing
The worker SHALL bind one draft to the saved decisions, ordered tasks, checks, prerequisites and repository base.

#### Scenario: Browser closed
- **WHEN** an approved draft contains one valid section per task
- **THEN** the worker writes numbered documents and criteria on a local branch without building software or pushing

#### Scenario: Missing section or invalid input mapping
- **WHEN** a draft omits a task or a required control mapping
- **THEN** the worker rejects the draft without a new branch or automatic retry

### Requirement: Review documents in the project conversation
The browser SHALL present the exact queued writing request and require a separate account decision before sharing it.

#### Scenario: A queued document request
- **WHEN** an owner reviews the request and approves the displayed limits
- **THEN** the account service may request one draft for that project and the local worker can process the saved result

#### Scenario: A different project or operation
- **WHEN** a browser review targets another project, a simulated authorization or a general commit operation
- **THEN** the writing channel refuses it without changing the assignment

### Requirement: Record independent task checks
The catalog SHALL accept a tested preview only from the operator channel for a matching committed writing assignment and SHALL keep the original plan and branch intact.

#### Scenario: Complete evidence
- **WHEN** a trusted runner reports positive checks for every ordered task with matching document, preview and test digests
- **THEN** a local sibling branch contains the tested files and the panel shows each checked task without claiming owner acceptance or publishing

#### Scenario: Incomplete evidence
- **WHEN** a result is missing, reordered, failed or bound to different content
- **THEN** no preview branch or task result is created

#### Scenario: Lost reply
- **WHEN** the operator submits identical evidence again
- **THEN** the same local commit is returned without a duplicate activity entry

### Requirement: Review an exact local build
The workspace SHALL isolate the reviewed application from owner controls and SHALL record at most one owner decision per project and checked commit.

#### Scenario: Preview without deciding
- **WHEN** an owner opens and closes the latest checked single-file app
- **THEN** the owner can see each criterion and check count and no decision or delivery is created

#### Scenario: Save a decision
- **WHEN** the owner accepts the current build or requests changes with feedback
- **THEN** the decision and history appear together after reconnecting without modifying the automated checks or starting a new build

#### Scenario: Reject conflicting evidence
- **WHEN** the project, ref, bytes or evidence differ or an earlier decision conflicts
- **THEN** the catalog refuses the action and preserves the earlier result

### Requirement: Separate repository linking from acceptance
The owner SHALL be able to confirm a private repository prepared by an administrator without sharing a credential or publishing the preview.

#### Scenario: One prepared connection
- **WHEN** the signed-in owner confirms an unused offer for the same project revision and local base
- **THEN** the project displays the linked repository and no historical job is queued

#### Scenario: No matching connection
- **WHEN** an offer is absent, stale, withdrawn or assigned to another project
- **THEN** the browser cannot create a binding or supply a replacement destination

### Requirement: Publish the accepted application commit
The workspace SHALL disclose the linked destination and file categories before acceptance. An eligible acceptance SHALL record the decision and queue the exact checked commit atomically. Application delivery SHALL require a private repository policy.

#### Scenario: Confirm a new branch
- **WHEN** the owner accepts the current eligible application for the displayed destination
- **THEN** the publisher can create one new task branch containing the checked source, tests, briefs and specifications without another owner action
- **AND** only matching remote readback produces a verified commit link

#### Scenario: Preserve the decision boundary
- **WHEN** the owner requests changes, closes a preview, accepts locally or links after an earlier acceptance
- **THEN** no application delivery is created

#### Scenario: Prevent stale or duplicate publication
- **WHEN** the binding or evidence changes before approval or claim
- **THEN** no push is allowed under the stale review
- **AND** a repeated acceptance or interrupted send cannot create another delivery or overwrite an existing branch

### Requirement: Retire publication authority on removal
The catalog SHALL keep a removed project's former publisher idle without renewing its authority on restore.

#### Scenario: Poll a retired binding
- **WHEN** a registered project's assigned publisher polls with its matching earlier binding after removal or restoration and no delivery is queued or sending
- **THEN** the catalog returns idle without a payload or journal change
- **AND** the publisher obtains no token and opens no remote connection

#### Scenario: Reject stale authority
- **WHEN** a publisher uses an unrelated policy or project or tries to claim or settle under a retired binding
- **THEN** the catalog rejects the request
- **AND** publication after restoration requires a fresh link

#### Scenario: Preserve pending work
- **WHEN** an owner requests removal with a queued or sending delivery
- **THEN** the project remains active and the delivery remains available for reconciliation
