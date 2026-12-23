# Planning handoff

## Purpose

Use assistance for an unfamiliar project request while preserving local work and owner control.

## Requirements

### Requirement: Optional server vault for workspace reviews

The workspace SHALL support manual entry by default. An explicitly configured broker MAY use a protected service credential for chat or planning only behind the authenticated owner entry. Unlock SHALL NOT authorize a model request.

#### Scenario: Review with server credential

- **WHEN** the owner selects server unlock for a current review
- **THEN** the account worker reads the credential privately, the browser receives no secret and a separate decision remains necessary for sending

#### Scenario: Invalid configuration or expired review

- **WHEN** a saved request lacks a configured credential or a decision is stale, canceled or bound to a different login
- **THEN** no model request is authorized and there is no automatic retry or silent fallback

### Requirement: Show current project status

The workspace SHALL distinguish pending jobs, saved plan tasks, local checks and decisions. Recognized local status questions SHALL use an authenticated project read without saving a planning turn, changing the active source or contacting a provider.

#### Scenario: Status during a question

- **WHEN** the owner asks what is running during a local question
- **THEN** the workspace shows current job status and keeps the current question available for a reply

#### Scenario: Recover the current request

- **WHEN** a local check or recognized status question follows a pending request
- **THEN** the workspace restores the applicable question, draft or planning status without repeating the request or spending a send

### Requirement: Inspect project tasks

The workspace SHALL show the active project's queued work, recorded job states and planned steps. Each planned step SHALL retain its prerequisites and observable check. A whole-build result SHALL remain distinct from acceptance of each step.

#### Scenario: A plan and a job coexist

- **WHEN** the owner opens a project with saved steps and a running job
- **THEN** the job appears before the steps and inspecting a check does not start work or contact a provider

### Requirement: Review one plan in the browser

The optional private planning service SHALL let the authenticated owner inspect the exact selected prompt locally and approve a single proposal separately from account discovery and chat access.

#### Scenario: Cancel the local preview

- **WHEN** the owner closes the preview before unlocking
- **THEN** the account stays locked and the project and provider receive no changes

#### Scenario: Approve a current request

- **WHEN** the same login approves the current selection within its review window
- **THEN** the worker may claim one request and return a validated proposal without assigning tasks or opening chat

#### Scenario: Reject another decision

- **WHEN** the selection changes, the approval is replayed or a different login submits it
- **THEN** the service refuses the send

### Requirement: Select a planning turn

An armed planner SHALL select only original eligible owner requests in its assigned project and SHALL require the owner's disclosure decision before sending.

#### Scenario: Two pending requests separated by checks

- **WHEN** two unresolved requests need assistance and only recognized checks separate them
- **THEN** the private preview contains the fixed contract and those two requests in order, excluding all checks, provider replies and unrelated history

#### Scenario: Selection changes

- **WHEN** the project history changes after a resumed preview
- **THEN** the old review cannot release a request and an existing claim prevents automatic retry

#### Scenario: Withdraw a source

- **WHEN** the owner withdraws either source of a combined proposal
- **THEN** the dependent proposal and its saved planning tasks are removed without clearing a prior claim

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
