# Assisted application builds

## Purpose

Turn saved tasks into a local application while keeping provider access and file creation under separate controls.

## Requirements

### Requirement: Project assignment

The workspace SHALL prefer supported local implementations and bind each assisted assignment to one current saved plan and repository.

#### Scenario: Owner queues a design
- **WHEN** the owner accepts a current assisted review twice
- **THEN** the catalog records one waiting job and authorizes zero requests

#### Scenario: Project mismatch
- **WHEN** the selected project differs from the assignment
- **THEN** the service withholds the prompt

### Requirement: Controlled design

The broker SHALL require an independent disclosure decision for a single design using only the reviewed requirements, dependencies and decisions.

#### Scenario: No waiting design
- **WHEN** the selected project has no eligible design
- **THEN** the launcher returns without account access

### Requirement: Local assembly

The worker SHALL build from validated data and embedded components only and check examples before committing.

#### Scenario: Failed design
- **WHEN** an answer has an unknown field or an example fails
- **THEN** no branch is created

#### Scenario: Accepted design
- **WHEN** the assignment is current and the design passes local checks
- **THEN** one local branch contains the app, tests and a specification for every task and the conversation records the result without deployment or push
