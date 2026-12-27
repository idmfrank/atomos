## ADDED Requirements

### Requirement: Discover an explicitly authorized workspace

The resource and reader SHALL independently agree on the workspace, active-and-new rule and deadline before disclosing names and identifiers. The rule SHALL grant no writes and SHALL leave fixed selections and inbox permissions unchanged.

#### Scenario: Create and remove projects

- **WHEN** a project is created in the authorized workspace
- **THEN** it appears on the next successful read and a subsequent move to Trash or restoration excludes it

#### Scenario: Refuse a broader or inconsistent selection

- **WHEN** the two policies disagree, an identity check fails, a result exceeds the bounds or a caller supplies selection arguments
- **THEN** neither tool returns project data

#### Scenario: Keep a fixed list

- **WHEN** another project is created while an explicit list is in force
- **THEN** the list remains unchanged
