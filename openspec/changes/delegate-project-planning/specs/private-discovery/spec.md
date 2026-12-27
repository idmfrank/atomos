## ADDED Requirements

### Requirement: Review a single enrolled request remotely

The resource SHALL require intake and planning rights for questions and an additional approval right for each reviewed decision. It SHALL deny access to removed, restored or unrelated requests.

#### Scenario: Answer one question at a time

- **WHEN** the enrolled sender starts planning an unchanged request and answers the current question
- **THEN** the conversation records the answer once and returns the next question or exact review without assigning work

#### Scenario: Reject stale approvals

- **WHEN** an approval lacks permission or the review expired, the policy changed or the conversation advanced
- **THEN** the service refuses it without creating an assignment

#### Scenario: Perform an approved check

- **WHEN** the sender approves the exact local check
- **THEN** the worker reopens the project and records success or failure once without publishing or invoking a model

#### Scenario: Save other plans

- **WHEN** the reviewed effect is plan only
- **THEN** approval persists each step and dependency without running a build
