## ADDED Requirements

### Requirement: Scoped README delivery
The worker SHALL release only a verified README covered by an explicit assignment or a separate publication decision for the linked repository.

#### Scenario: A private result already exists
- **WHEN** a user links a repository or cancels a delivery review
- **THEN** the verified file stays private and no branch is sent

#### Scenario: Publication authorized
- **WHEN** the assignment includes delivery and local evidence passes
- **THEN** the worker creates a task branch adding only the root README to the authorized parent and leaves the default branch unchanged

### Requirement: Verified remote completion
The system SHALL require a matching remote commit and file receipt before a README assignment can qualify for automatic issue closure.

#### Scenario: Independent readback succeeds
- **WHEN** the publisher fetches the expected task branch into a fresh object store and verifies the commit and README bytes
- **THEN** the conversation links to the checked file and an otherwise eligible request can complete

#### Scenario: Uncertain delivery
- **WHEN** a send may have succeeded but readback failed
- **THEN** the issue stays open and recovery checks the remote branch without another push

#### Scenario: Evidence changes
- **WHEN** local evidence, the repository binding or the delivery proof no longer matches the assignment
- **THEN** the inbox reader withholds completion
