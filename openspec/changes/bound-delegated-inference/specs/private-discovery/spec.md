## ADDED Requirements

### Requirement: Review before reserving inference

The service SHALL prefer existing local checks, require a separate delegation grant and only admit the exact reviewed request within the enrolled project budget.

#### Scenario: Local verification

- **WHEN** a supported local check is approved
- **THEN** it runs without a provider reservation

#### Scenario: One approved computation

- **WHEN** a current eligible computation has an exact review and matching owner confirmation
- **THEN** the receiver durably reserves at most one included call and sends only a wake key to the private account service

#### Scenario: Delayed or unavailable notification

- **WHEN** the receiver confirms a durable reservation but the private worker is slow or unavailable
- **THEN** the adapter returns the reservation without claiming execution, disclosing the wake key or retrying the notification
- **AND** the caller checks status and results separately

#### Scenario: Changed or repeated request

- **WHEN** approval is stale, a limit changes or the reservation already exists
- **THEN** no new inference is started

### Requirement: Distinguish examples from acceptance

The project SHALL retain its previous tasks and report private execution evidence separately from independent acceptance.

#### Scenario: Successful local checks

- **WHEN** the worker commits a program after running the private and proposed examples
- **THEN** the result gives test counts, reported usage and a commit reference without disclosing source files or publishing changes
