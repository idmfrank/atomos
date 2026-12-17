# Specification handoff Specification

## Purpose

Let an authorized new session distinguish selected open work, pending reviews and decisions made after selection without copying private records.

## Requirements

### Requirement: Explicit selection

The project command SHALL save only a bounded set of distinct current draft revisions and optional open work revisions under the selected project, separately from the existing handoff.

#### Scenario: Unselected project

- **WHEN** no specification selection exists
- **THEN** report unset and preserve the independent project briefing

#### Scenario: Invalid replacement

- **WHEN** a selection is stale, oversized, duplicated, foreign or includes closed work
- **THEN** refuse the write and preserve the prior selection

### Requirement: Current disclosure

The read SHALL check the project binding, saved selection revision and explicit disclosure list on every request, returning only authorized current entries.

#### Scenario: New session

- **WHEN** a selected draft is still pending and selected work remains open
- **THEN** distinguish the pending decision from open work without returning source text or review targets

#### Scenario: Changed decision

- **WHEN** a selected draft is approved or rejected after selection
- **THEN** show the current decision and flag its change without conveying execution permission

#### Scenario: Stale entry

- **WHEN** a selected entry is edited, closed, forgotten or recreated
- **THEN** withhold the entry and never substitute its replacement

#### Scenario: Reduced authorization

- **WHEN** the caller withholds an entry or loses its binding
- **THEN** withhold the entry or refuse the operation without exposing its content

### Requirement: Recovery and withdrawal

The project SHALL preserve valid references across verified recovery and support revision-checked clearing of the selection history.

#### Scenario: Cleared selection

- **WHEN** the owner clears a selection
- **THEN** a new session cannot use that selection and the underlying records survive

#### Scenario: Restored selection

- **WHEN** a reconciled snapshot is restored under the original binding
- **THEN** resolve only the current authorized revisions without using a cached briefing
