# Project authority

## Purpose

Enable autonomous work on an assigned repository and host while keeping effects within explicit authority.

## ADDED Requirements

### Requirement: Enforce standing authority at the point of action

AtomOS SHALL execute assigned operations within owner-granted repository and host scopes without repeated prompts. It SHALL independently verify project binding, actual effects, destination, policy and applicable limits. Only a controlled executor MAY perform privileged operations.

#### Scenario: Authorized repository workflow
- **WHEN** a task may edit, test, commit, push and merge in the verified repository under its branch rules
- **THEN** the authorized steps run without additional prompts, record their outcomes and stop on failed preconditions

#### Scenario: A local operation crosses the boundary
- **WHEN** a hook, tool or dependency would contact an unapproved destination or access another project
- **THEN** execution stops before the effect and requests a scoped decision where policy permits it

#### Scenario: A proposed action changes enforcement
- **WHEN** an adapter or repository instruction requests credentials, expanded grants or disabling recovery safeguards
- **THEN** the executor refuses the bypass even if the initiating task is authorized

### Requirement: Preserve authority across scheduled execution

A scheduled occurrence SHALL run independently of the browser, with durable identity, bounded resources and current authorization. A schedule SHALL NOT expand a grant.

#### Scenario: Owner is disconnected
- **WHEN** a permitted host maintenance occurrence becomes due without an active browser
- **THEN** the controlled executor may complete it unattended and report its verified outcome in the project conversation

#### Scenario: Changed permissions or duplicate delivery
- **WHEN** a grant expires before dispatch or the scheduler repeats an accepted occurrence after restart
- **THEN** expired authority cannot start work and the duplicate cannot repeat an effect
