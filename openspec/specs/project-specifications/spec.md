# Project specifications Specification

## Purpose

Keep private, revisioned owner drafts inside one recoverable project without granting execution or approval.

## Requirements

### Requirement: Stable selection

The opt-in command SHALL require a private selection with a canonical project root, name and existing scope independent of release location.

#### Scenario: Upgrade and rollback

- **WHEN** the owner changes a trusted executable and then selects the earlier one
- **THEN** the same project, notes and handoff remain readable

#### Scenario: Substitution

- **WHEN** the root or saved identity changes
- **THEN** refuse the selection without initializing or rebinding a store

### Requirement: Recover without replacement

The recovery command SHALL require a matching independently retained digest and project binding and publish only a verified logical restore to a missing project.

#### Scenario: Interrupted restore

- **WHEN** a stage exists or an export is truncated
- **THEN** stop without promoting incomplete state or replacing an existing project

#### Scenario: Recovered deletion

- **WHEN** a project is restored from a reconciled export after forgetting a draft
- **THEN** retain the generation, omit forgotten content and reject stale revisions

### Requirement: Separate draft revisions

A write SHALL check the selected scope, project generation and current revision or absence, keep bounded source and content together, and grant no execution or approval.

#### Scenario: Concurrent edits

- **WHEN** two writers present the same snapshot
- **THEN** at most one commits and a stale retry cannot replace the winner

#### Scenario: Interrupted edit

- **WHEN** the transaction fails before commit
- **THEN** the prior draft, index and source survive together

#### Scenario: Disclosure

- **WHEN** a caller lists drafts
- **THEN** return only the project generation and current keys and revisions

#### Scenario: Forget

- **WHEN** the owner forgets the current revision
- **THEN** remove the entire selected history and its search entries without affecting other subjects
