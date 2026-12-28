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

### Requirement: Account-scoped mobile approval

A mobile enrollment SHALL require its own user permission and a current exact review for one call per plan. It SHALL enforce a fixed cumulative limit per project.

#### Scenario: Preserve earlier reservations

- **WHEN** an existing project switches to mobile approval
- **THEN** all prior reservations count against the limit and every previous task retains its own evidence

#### Scenario: Owner confirms through the client

- **WHEN** the separately authorized client attests to owner confirmation and included capacity for the exact computation within budget
- **THEN** one slot is reserved atomically and the worker can commit the checked result on a separate private branch without a typed code

#### Scenario: Refuse wider authority

- **WHEN** the budget is exhausted, confirmation is absent, or the caller supplies only the original delegation grant
- **THEN** no additional slot can be reserved and no unrelated or unconfirmed work can start

### Requirement: Distinguish examples from acceptance

The project SHALL retain its previous tasks and report private execution evidence separately from independent acceptance.

#### Scenario: Successful local checks

- **WHEN** the worker commits a program after running the private and proposed examples
- **THEN** the result gives test counts, reported usage and a commit reference without disclosing source files or publishing changes

### Requirement: Recover a lost mobile dispatch

The system SHALL preserve the original receipt and call count and permit at most one new handoff of the identical expired and unclaimed mobile reservation after a fresh owner-confirmed review.

#### Scenario: Dispatch was lost before the account worker claimed it

- **WHEN** the original deadline passed with no claim, usage, results or commit and the authorized owner confirms the unchanged review with a new request ID
- **THEN** Buzz records a separate receipt, preserves the previous deadline and uses the same reserved slot even at the ceiling

#### Scenario: No second provider attempt

- **WHEN** the worker already claimed the task, the earlier authorization is still current, the task or policy changed, or the recovery was already confirmed
- **THEN** a fresh dispatch is refused and replaying either receipt cannot wake a worker
