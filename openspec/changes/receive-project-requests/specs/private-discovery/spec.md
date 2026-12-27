## ADDED Requirements

### Requirement: Receive owner project requests separately from execution

For writes the resource SHALL require explicit intake enrollment, both project permissions and a matching active workspace. Submission SHALL NOT authorize execution or delivery.

#### Scenario: Create a local project

- **WHEN** the owner requests a new name and a fresh request key
- **THEN** the project has a local Git binding and a retry with the same intent returns its original identifier

#### Scenario: Save a task

- **WHEN** the owner supplies a matching name and identifier and valid task text
- **THEN** the workspace saves one conversation request with sender and receipt and lists its title separately until planned

#### Scenario: Refuse unauthorized or conflicting activity

- **WHEN** scope, local identity, time, selection or replay checks fail or the target is removed or restored
- **THEN** the service refuses admission without assigning work or returning private project data

#### Scenario: Upgrade an existing connection

- **WHEN** a valid renewed read-only session lists tools and attempts a write after intake enrollment
- **THEN** read access continues, the two write tools advertise both project permissions, and the attempted write returns a consent challenge without contacting the writer
