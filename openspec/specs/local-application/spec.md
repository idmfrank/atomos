# Local application assignment

## Purpose

Turn a reviewed project plan into one locally tested application on a new Git branch without requiring an open browser or a model request.

## Requirements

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
