## ADDED Requirements

### Requirement: Authorized automatic merging
The system SHALL require a separate project binding decision before updating a private default branch.

#### Scenario: Existing binding
- **WHEN** an existing project receives an upgrade
- **THEN** prior work and branch-only permissions remain unchanged

#### Scenario: Scope changed
- **WHEN** the operator changes merge enrollment after a publication preview
- **THEN** the old publication decision cannot authorize the new scope

### Requirement: Verified fast-forward
The publisher SHALL update only the named default branch from the tested parent to the verified single child and SHALL independently verify the resulting tip.

#### Scenario: Tested branch still current
- **WHEN** the private destination, symbolic default, current base and reconstructed task commit match
- **THEN** one claimed fast-forward may proceed and completion waits for fresh readback

#### Scenario: Default moves
- **WHEN** another commit reaches the target before the update
- **THEN** the competing commit is preserved and no conflicting merge is reported as successful

#### Scenario: Missing acknowledgment
- **WHEN** a previous publisher claimed a merge and lost the reply
- **THEN** the next publisher may only reconcile by reading the repository

#### Scenario: Historical merge
- **WHEN** a read-only comparison finds the tested child or a merge of precisely that parent and child with the same tree
- **THEN** the catalog may record verification without recreating a branch or issuing another update
