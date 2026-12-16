# Project continuity Specification

## Purpose

Let an authorized owner recover selected context without replaying the conversation or submitting a task.

## Requirements

### Requirement: Protect revisions

The project command SHALL bind requests to the selected project and check insertion generations and update revisions.

#### Scenario: Stale correction

- **WHEN** a correction names an earlier revision
- **THEN** the command refuses it and preserves the current record

#### Scenario: Foreign scope

- **WHEN** a record request carries another project's scope
- **THEN** the command refuses the request

### Requirement: Preserve owner intent

The project command SHALL keep decisions, reasons and sources separate from explicit work transitions.

#### Scenario: Close an open item

- **WHEN** the owner supplies its current revision, reason and source
- **THEN** the item moves to the closed list without dispatching a task

### Requirement: Resolve a selected handoff

The project command SHALL resolve only selected current revisions on each read.

#### Scenario: New work

- **WHEN** another item is added after a handoff was saved
- **THEN** the full open list includes it and the selection remains unchanged

#### Scenario: Changed selection

- **WHEN** a selected work item is closed or forgotten
- **THEN** the handoff reports stale, omits that revision and withholds the next action
