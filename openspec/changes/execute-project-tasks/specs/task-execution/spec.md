## ADDED Requirements

### Requirement: Scoped assignment
The workspace SHALL select local operations for supported maintenance plans and bind execution to the reviewed project, generation, source and task list.

#### Scenario: An earlier design is waiting
- **WHEN** a matching saved maintenance request has an untouched design waiting for review
- **THEN** the owner can replace that design with a local assignment without sending it or modifying earlier results

#### Scenario: The selection changed
- **WHEN** the reviewed source or plan has changed
- **THEN** execution stops without applying the change to another selection

### Requirement: Evidence per task
The worker SHALL resolve prerequisites, distinguish unavailable checks from passes and preserve results independently of browser lifetime.

#### Scenario: No supported save path
- **WHEN** the inspected application exposes no identified way to save an item
- **THEN** the report explains what was inspected and which runtime steps could not run without claiming persistence passed

#### Scenario: Unknown operation
- **WHEN** an assigned operation has no supported tool
- **THEN** it remains unresolved and dependent actions wait while independent checks may proceed

#### Scenario: Documentation delivery
- **WHEN** a permitted root guide is generated
- **THEN** the worker checks the changed paths and content against the pinned source and retains the private result without changing the checkout, committing, pushing or closing an issue
