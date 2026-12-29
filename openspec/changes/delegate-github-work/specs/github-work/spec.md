## ADDED Requirements

### Requirement: Scoped GitHub delegation
The service SHALL require a dedicated delegated permission, a protected enrollment and a fresh exact review before changing a selected private repository.

#### Scenario: Stale pull request
- **WHEN** an approved pull request head changes
- **THEN** the worker stops without publishing the stale candidate

#### Scenario: Existing account
- **WHEN** a caller has only project creation and task permissions
- **THEN** the caller cannot submit GitHub work

### Requirement: Local first with bounded inference
The worker SHALL check the selected file locally before requesting a single separately confirmed included inference reservation.

#### Scenario: Local success
- **WHEN** an exact replacement passes the reviewed checks
- **THEN** the worker records the evidence without requesting inference

#### Scenario: Unknown inference result
- **WHEN** a reserved inference loses its reply
- **THEN** the worker retains the reservation without retrying or publishing

### Requirement: Verifiable delivery and notifications
The worker SHALL keep durable status, test evidence and ordered notifications and independently verify any requested draft before reporting success.

#### Scenario: Test failure
- **WHEN** an independent check fails
- **THEN** no GitHub write occurs and the failure is visible to the connected assistant

#### Scenario: Completed work
- **WHEN** a tested candidate is published
- **THEN** the readback must match the private repository, base, branch, tested content and draft state and the resulting notification survives a restart
