## ADDED Requirements

### Requirement: Associate an existing private project without granting delivery
The operator SHALL verify the active project, canonical private owner and repository by stable IDs and initialized main tip before recording an exact reviewed association. The catalog SHALL preserve project identity, existing histories, files, permissions and reservations.

#### Scenario: Matching independent readback
- **WHEN** the operator confirms an unchanged review and a fresh GitHub lookup
- **THEN** the association is readable by project ID with no project insert, Git mutation, task, inference or publication

#### Scenario: Conflicting or stale identity
- **WHEN** a review changes, a target conflicts, the project is restored or the private default branch cannot be verified
- **THEN** the operation fails closed without local provisioning

#### Scenario: Lost acknowledgement
- **WHEN** the operator reads after an interrupted response
- **THEN** at most one association exists and no retry can replace its identity
