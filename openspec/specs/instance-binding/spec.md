# Instance binding Specification

## Purpose

Attribute one project memory read to an explicitly enrolled instance through a trusted owner channel.

## Requirements

### Requirement: Separate enrollment

The host SHALL create a private signing identity only by explicit enrollment and refuse to overwrite, follow or silently repair an existing identity.

#### Scenario: Recovery

- **WHEN** the original identity file is restored to its original private directory and the project binding is unchanged
- **THEN** the owner can confirm the original pin with a fresh read

#### Scenario: Replacement

- **WHEN** a copied directory or new enrollment is substituted
- **THEN** the old association cannot produce a trusted read

### Requirement: Correlated read

The adapter SHALL use authenticated SSH and accept at most one signed open-work index matching the local instance key, owner, project, scope, operation, fresh session and request within the deadline.

#### Scenario: Live list

- **WHEN** the trusted command reads the selected project and all checks pass
- **THEN** return only the current index as project memory without writing to the store

#### Scenario: Substitution

- **WHEN** the response is changed, unsolicited, duplicated, replayed or for a different binding
- **THEN** withhold the index and require review

#### Scenario: Connection loss

- **WHEN** the connection fails or the response expires
- **THEN** report unavailability without retry or cached fallback

### Requirement: Limited presentation

The client SHALL separate ordinary reasoning, saved context and proposals from current evidence and reserve verified results for independently checked task receipts.

#### Scenario: Optional display

- **WHEN** the owner chooses a valid compact display preference
- **THEN** include it only with the successful read and never derive authority from it

#### Scenario: Failed read

- **WHEN** the binding cannot be confirmed
- **THEN** emit no instance display or project content
