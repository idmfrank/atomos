# Conversation review Specification

## Purpose

Turn selected owner intent into a bounded proposal and keep decisions separate from execution.

## Requirements

### Requirement: Clarify without saving

The client SHALL select only the relevant intent. The project command SHALL return the proposed fields, source and outstanding questions without storing them.

#### Scenario: Incomplete intent

- **WHEN** a constraint, source or acceptance observation is missing or ambiguous
- **THEN** ask for clarification without inferring an answer or generating a review target

#### Scenario: Complete intent

- **WHEN** one named draft fits the storage limits with no outstanding questions
- **THEN** show the document for an explicit save without changing the project

### Requirement: Review the stored revision

The owner decision path SHALL require the current project, scope, key, revision, generation and review digest covering the full stored document including its source.

#### Scenario: Separate decision

- **WHEN** a draft is saved or reviewed
- **THEN** no approval, rejection or execution occurs

#### Scenario: Stale review

- **WHEN** the selected revision, source, scope, generation or digest differs
- **THEN** refuse the decision without a partial write

#### Scenario: Owner decision

- **WHEN** the owner explicitly approves or rejects the displayed revision with a reason
- **THEN** record one decision for that exact revision, with no execution grant or change to work status

### Requirement: Keep decisions current

The command SHALL distinguish old decisions from current ones and remove associated review history when forgetting a draft.

#### Scenario: Changed draft

- **WHEN** a reviewed draft is replaced, even by identical text
- **THEN** the new revision requires a fresh review

#### Scenario: Lost reply

- **WHEN** a recorded decision is submitted again
- **THEN** refuse the replay and permit a read of the recorded outcome

#### Scenario: Recovery

- **WHEN** a reconciled backup is restored after forgetting a reviewed draft
- **THEN** neither the draft nor its review history returns
