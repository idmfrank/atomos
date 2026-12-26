## ADDED Requirements

### Requirement: Close only finished private requests

An enrolled inbox SHALL close only eligible issues after verifying the exact request and its outcome.

#### Scenario: A project list arrives
- **WHEN** the adapter confirms its exact project list on the original private issue
- **THEN** it may close the lookup without affecting the separate task

#### Scenario: An owner saves a task
- **WHEN** an owner accepts a task request into a conversation
- **THEN** the workspace SHALL list the unplanned request once with its issue number and time until the corresponding plan or build replaces it
- **AND** intake alone SHALL NOT schedule work

#### Scenario: Work remains outstanding
- **WHEN** a draft awaits review, a question is outstanding or the requested work remains unverified
- **THEN** the issue remains open

#### Scenario: Issue changes or a close is interrupted
- **WHEN** the source changes, delivery becomes uncertain or a close attempt loses its response
- **THEN** the adapter must avoid another write and retain the outcome for reconciliation
