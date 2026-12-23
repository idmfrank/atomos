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
