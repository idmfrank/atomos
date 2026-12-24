## ADDED Requirements

### Requirement: Optional instance enrollment
The installation SHALL require explicit enrollment of one dedicated private repository and permitted submitters before polling or replying.

#### Scenario: Local installation
- **WHEN** no inbox is enrolled
- **THEN** startup and local work proceed without inbox credentials, polling or network listeners

#### Scenario: Identity change
- **WHEN** repository visibility or identity changes or a submitter is outside policy
- **THEN** the adapter refuses intake and sends no private data

### Requirement: Attributed draft routing
The catalog SHALL accept bounded versioned project and task requests only as attributable drafts subject to normal review.

#### Scenario: First submission
- **WHEN** a well-formed project or task issue arrives
- **THEN** a new project draft appears in local review or a task draft appears in the specified active project conversation with provenance
- **AND** no inference, assignment, source change or publication is authorized

#### Scenario: Unclear destination or unsafe request
- **WHEN** the envelope is oversized, malformed, names a missing or trashed project, or embeds instructions to run a command
- **THEN** no command runs and invalid or ambiguous input is rejected or held for review

### Requirement: Durable revisions and two-way clarification
The adapter SHALL persist intake before acknowledging, deduplicate revisions and correlate each clarification with an open question on that issue.

#### Scenario: Interrupted delivery
- **WHEN** polling repeats after an edit, restart or uncertain acknowledgment
- **THEN** the adapter reconciles the receipt before any further write and preserves the approved revision and existing work

#### Scenario: Reply to a question
- **WHEN** a permitted submitter replies to a pending question on the current revision
- **THEN** the conversation records the clarification once and only authorized minimal status or product questions can return to the issue
- **AND** stale, unrelated and self-authored comments cannot advance work

### Requirement: Outbound polling
The adapter SHALL perform bounded outbound requests outside catalog locks using separate credentials, conditional reads and backoff.

#### Scenario: Offline or rate limited
- **WHEN** the issue service is unavailable or throttled
- **THEN** polling backs off and ordinary local work continues without a model invocation
