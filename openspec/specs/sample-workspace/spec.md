# Sample workspace Specification

## Purpose

Retrieve a verified sample result across sessions while preserving the worker's fixed scope.

## Requirements

### Requirement: Restrict dispatch

The workspace SHALL restrict registered execution to the fixed sample report read.

#### Scenario: Substitution

- **WHEN** a request replaces the reviewed procedure or its resource
- **THEN** the worker refuses the substitution without a new dispatch

### Requirement: Recover a result

The workspace SHALL preserve the verified result under the original task key across client disconnect and worker restart.

#### Scenario: Lost acknowledgement

- **WHEN** a client queries a completed check with its original key after restart
- **THEN** the previous result is available with one dispatch and zero model calls

#### Scenario: Failed export

- **WHEN** the sample contains nine of twelve expected records
- **THEN** the completed check reports the failed export separately from task completion

### Requirement: Keep schedules optional

The workspace SHALL require an explicit finite schedule for repeated checks.

#### Scenario: Fresh workspace

- **WHEN** the owner checks schedule status before configuration
- **THEN** no recurring check is active

#### Scenario: Cancelled series

- **WHEN** the same authorized schedule request is replayed after cancellation
- **THEN** the series stays cancelled

### Requirement: Keep owner review separate

The workspace SHALL preserve the verified receipt independently of owner corrections and reviewed summary changes.

#### Scenario: Correction

- **WHEN** a saved assessment changes
- **THEN** the original report still describes the initial finding

#### Scenario: Rollback

- **WHEN** the owner rolls back an approved missing-count summary
- **THEN** the original summary is used without re-executing the report
