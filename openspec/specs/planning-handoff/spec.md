# Planning handoff

## Purpose

Use assistance for an unfamiliar project request while preserving local work and owner control.

## Requirements

### Requirement: Show current project status

The workspace SHALL distinguish pending jobs, saved plan tasks, local checks and decisions. Recognized local status questions SHALL use an authenticated project read without saving a planning turn, changing the active source or contacting a provider.

#### Scenario: Status during a question

- **WHEN** the owner asks what is running during a local question
- **THEN** the workspace shows current job status and keeps the current question available for a reply

#### Scenario: Earlier request remains unplanned

- **WHEN** prior messages on the page need assistance and a status detour follows a catalog check
- **THEN** the workspace labels the check, explains the blocked handoff and never authorizes planning from that context

### Requirement: Select a planning turn

An armed planner SHALL select only the latest eligible original request in its assigned project and SHALL require the owner's disclosure decision before sending it.

#### Scenario: Local capability

- **WHEN** the local planner can propose a rule or ask a local question
- **THEN** the worker starts no Codex turn and consumes no provider allowance

#### Scenario: Compound request

- **WHEN** the latest saved message needs assistance and the owner approves the disclosure
- **THEN** the broker sends only the fixed planning contract and original request once

### Requirement: Preserve one result

The worker SHALL claim the source before sending and SHALL attach only validated proposals from completed turns with reported usage.

#### Scenario: Proposal received

- **WHEN** the result covers the original request and the selection is current
- **THEN** the project displays a proposal for review without assigning work or changing files

#### Scenario: Lost reply

- **WHEN** the worker loses confirmation after claiming a source
- **THEN** reload and restart cannot send the source again
