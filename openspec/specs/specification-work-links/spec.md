# Specification work links Specification

## Purpose

Trace which open project work the owner intends to address a particular requirement, independently of review, execution and verified outcomes.

## Requirements

### Requirement: Explicit revision binding

The selected project command SHALL bind an exact current open work record to an exact current draft on explicit instruction, checking each endpoint's scope, key and revision and the project generation.

#### Scenario: Several relationships

- **WHEN** the owner links distinct pairs that share an endpoint
- **THEN** each link has a distinct revision and neither endpoint nor its decision is changed

#### Scenario: Conflicting write

- **WHEN** either endpoint is foreign, stale, closed or missing, the generation differs, the pair already exists or the index is full
- **THEN** refuse the write without replacing an existing link

### Requirement: Resolve current work

The command SHALL provide a bounded private index with current revision pairs and separate stale link identifiers, without disclosing record content or granting authority.

#### Scenario: Later review

- **WHEN** the owner reviews an unchanged draft
- **THEN** the relationship remains current without closing work, authorizing dispatch or verifying the requirement

#### Scenario: Replaced endpoint

- **WHEN** either endpoint changes, is forgotten or is recreated, including when work closes and reopens
- **THEN** exclude the pair from current results and never follow a replacement

### Requirement: Independent withdrawal and recovery

The command SHALL remove only the specified link on a matching generation and link revision, preserve valid selections across recovery and reject malformed link data.

#### Scenario: Unlink

- **WHEN** the owner removes a current or stale relationship
- **THEN** both endpoint histories and unrelated links survive and replay cannot remove a new link

#### Scenario: Restore

- **WHEN** a checked snapshot is restored under its original binding
- **THEN** resolve the same current and stale relationships from the restored records
