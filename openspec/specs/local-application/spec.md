# Local application assignment

## Purpose

Turn a reviewed project plan into one locally tested application on a new Git branch without requiring an open browser or a model request.

## Requirements

### Requirement: Direct local collection assignment
The workspace SHALL offer the supported fields and behavior for a matching current message in a new local project and require a separate assignment before generating files.

#### Scenario: Adopted request
- **WHEN** the owner adopts a compatible private issue
- **THEN** the message can offer the same local build as a direct note without starting work

#### Scenario: Assigned once
- **WHEN** the owner selects the current offer and closes the browser
- **THEN** the worker checks the collection, records four task results and writes a private branch without provider traffic, hosting or remote publication

#### Scenario: Changed input
- **WHEN** the conversation changes before the worker runs
- **THEN** the worker blocks that job without committing the stale proposal

#### Scenario: Local storage failure
- **WHEN** saving a change fails or the saved version has changed in another tab
- **THEN** the application preserves the prior stored data and tells the owner that the change was not saved

### Requirement: Separate assignment
The workspace SHALL keep saving and assigning a plan separate.

#### Scenario: Owner reviews the local option
- **WHEN** a saved expense tracker discussion has compatible decisions, checks and prerequisites
- **THEN** the owner can review the local implementation and assign the full set once

#### Scenario: Incompatible decisions
- **WHEN** a requested interface is unsupported
- **THEN** review leaves work idle without a model request

### Requirement: Verify the package before committing
The worker SHALL bind the saved proposal, ordered tasks, answers, scope and candidate to one local job.

#### Scenario: Browser closed
- **WHEN** the accepted job runs without a browser and all checks pass
- **THEN** it records one local branch, the five checks and a commit in project activity without queuing a push

#### Scenario: A saved check changes or the test suite fails
- **WHEN** the worker cannot reproduce and verify the assigned work
- **THEN** it stops before creating a new branch

#### Scenario: Receipt interrupted
- **WHEN** a restart finds the identical deterministic branch for the job
- **THEN** recovery records its commit without creating a second commit
