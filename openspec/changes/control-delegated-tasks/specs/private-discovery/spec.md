## ADDED Requirements

### Requirement: Inspect one eligible task

The resource SHALL require explicit results access for individual status and evidence and SHALL limit returned facts to the selected project, plan and task.

#### Scenario: Inspect a completed local check

- **WHEN** the enrolled reader requests the result after worker completion
- **THEN** the resource returns the recorded outcome, check type, completion time and matching digest for success without exposing any file or free-form evidence

#### Scenario: Missing evidence

- **WHEN** no supported evidence exists
- **THEN** the result identifies the state with null evidence

### Requirement: Cancel eligible work once

The resource SHALL require cancellation, results and intake access, the exact project and a current review from the enrolled sender.

#### Scenario: Cancel before work starts

- **WHEN** cancellation wins the catalog lock before planning or before a queued local check begins
- **THEN** the panel records one cancellation and an identical retry returns the receipt without assigning work

#### Scenario: Reject stale or unrelated actions

- **WHEN** a task has finished, its review changed, the project was removed or restored, or the required rights are missing
- **THEN** the request cannot change any task
