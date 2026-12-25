## ADDED Requirements

### Requirement: Resolve only an unknown task destination
The requester SHALL retain the original task locally and use discovery only when a verified destination is unavailable.

#### Scenario: A destination is already verified
- **WHEN** the requester already has one verified active identifier for this task
- **THEN** it proceeds directly with the ordinary task envelope

#### Scenario: A human selection is needed
- **WHEN** the destination is absent or ambiguous
- **THEN** the requester asks for a project list and presents the returned names with identifiers as needed
- **AND** only explicit confirmation of a listed identifier produces a new task issue with unchanged intent, constraints, tasks and checks

### Requirement: Private on-demand discovery
The inbox SHALL disclose only active destination names and canonical IDs from its enrolled catalog on an explicit authenticated query with separate opt-in.

#### Scenario: Several pages or no destinations
- **WHEN** the authorized author opens a new valid lookup issue
- **THEN** one inert, revision-bound comment contains all stable ID-ordered pages including unlinked projects or an explicit empty result
- **AND** no model call, draft, task, project edit, assignment or publication occurs

#### Scenario: Wrong scope or changed target
- **WHEN** identity, privacy, enrollment, issue revision, authorization or scope checks fail
- **THEN** no list is posted and no stale destination is adopted

#### Scenario: The response is lost
- **WHEN** the adapter restarts after a comment may have been sent
- **THEN** it reconciles the exact receipt from the enrolled bot or leaves the outcome uncertain for review without another post
