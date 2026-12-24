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
