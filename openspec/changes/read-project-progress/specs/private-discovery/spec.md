## ADDED Requirements

### Requirement: Read selected project progress without control

Both policies SHALL explicitly permit progress for the selected project. The read SHALL use current workspace membership, a bounded projection of the task queue and a fresh check of access. Existing names-only settings SHALL NOT gain the new tool.

#### Scenario: Track accepted and outstanding work

- **WHEN** the connected owner requests status for an eligible project
- **THEN** the response separates task titles and states from aggregate job and delivery states and counts only checked and verified steps toward checked progress

#### Scenario: Refuse unrelated data

- **WHEN** a caller requests a different workspace, removed or restored project, invalid argument, stale page or unapproved field
- **THEN** the response contains no project data and no work starts

#### Scenario: Bound read-only disclosure

- **WHEN** multiple pages exist
- **THEN** each page has whole-project totals and a continuation bound to the same result, without evidence text, messages, inbox bodies, source or repository identifiers

#### Scenario: Withdraw access

- **WHEN** either policy disagrees or access expires or is revoked while reading
- **THEN** no task data is returned
