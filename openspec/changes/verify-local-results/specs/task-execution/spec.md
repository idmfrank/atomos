## ADDED Requirements

### Requirement: Independent local verification
The worker SHALL recheck eligible private task results once against the reviewed plan, current project generation, pinned Git source and actual output, preserving the initial evidence.

#### Scenario: A previous release left a guide waiting
- **WHEN** an assigned guide can be verified from the original sources and private tree
- **THEN** record a durable verification and display the verified result without a new assignment, provider call, commit or push

#### Scenario: Changed or insufficient evidence
- **WHEN** a source, plan, output or required observation is missing or inconsistent
- **THEN** withhold completion and expose the unresolved work without repeating the original assignment

### Requirement: Explicit alternative outcomes
The system SHALL distinguish an evidenced unsupported result accepted by the original request from a runtime success.

#### Scenario: A documented limitation is sufficient
- **WHEN** the original check allows an unsupported result with evidence, no supported save flow is identified and all other required checks pass
- **THEN** complete the reporting request and retain the unsupported outcome without counting it as a successful restart test

#### Scenario: A mandatory runtime check
- **WHEN** the request requires persistence or the implementation suggests a possible save path
- **THEN** do not complete that request based on static inspection

### Requirement: Private issue reconciliation
An enrolled adapter SHALL consider a verified local result only for the exact active request under its existing closure policy.

#### Scenario: Original private request
- **WHEN** an eligible unchanged request has a current verified delivery and no outstanding requirements
- **THEN** return the existing completion proof without exposing project content or initiating publication
