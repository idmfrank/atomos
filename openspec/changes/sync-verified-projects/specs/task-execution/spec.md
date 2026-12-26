## ADDED Requirements

### Requirement: Continue from verified default history
An enrolled project SHALL use the verified default tip for subsequent supported assignments while preserving the physical checkout and existing evidence.

#### Scenario: Two successive changes
- **WHEN** a verified change advances the enrolled default and the owner assigns another rule
- **THEN** the new task tests against the new base, preserves inherited files and publishes only if the named default still matches

#### Scenario: Existing reviewed merge
- **WHEN** the operator reconciles an earlier delivery with an exact two-parent merge
- **THEN** only the identical commit with the tested tree and ordered parents becomes a private base and historical checks remain readable

#### Scenario: Divergence or stale assignment
- **WHEN** the default moves independently or a reviewed base changes
- **THEN** the system must not rebase, replace owner files or advance the default from stale evidence
