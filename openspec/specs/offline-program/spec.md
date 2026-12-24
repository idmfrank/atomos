# Offline program implementation

## Purpose

Verify a bounded source implementation against previously saved examples in disposable development projects.

## Requirements

### Requirement: Single-message application trial
The opt-in supervisor SHALL offer at most one application turn for a selected unresolved message or current saved plan in a new, unlinked project and SHALL keep independent acceptance separate.

#### Scenario: Local route
- **WHEN** the local planner can handle the request
- **THEN** the supervisor does not invoke the provider

#### Scenario: Existing planning result
- **WHEN** the owner saves the answers and tasks for the current request
- **THEN** implementation uses a separate claim and leaves the planning receipt unchanged

#### Scenario: Proposed examples pass
- **WHEN** an approved application proposal passes the local checks and its binding is unchanged
- **THEN** the worker records a local branch and reports independent acceptance pending without publishing

#### Scenario: Ineligible or uncertain result
- **WHEN** the message was already claimed, a proposal fails validation, usage is unknown or any check fails
- **THEN** no new branch or automatic provider retry is allowed

### Requirement: Explicit offline review
The experimental controller SHALL bind each simulated candidate to the selected saved plan, current review and local Git base.

#### Scenario: Invalid input
- **WHEN** a caller changes scope, supplies an additional output path, or submits a plan without usable examples
- **THEN** the controller refuses the submission and creates no branch

### Requirement: Independent checks and bounded repair
The worker SHALL compare each actual result with its saved example outside the guest and limit a job to one repair.

#### Scenario: Incorrect result
- **WHEN** an example fails
- **THEN** the worker records the failing task and leaves the branch absent
- **AND** a second mismatch ends the experiment without a further turn

#### Scenario: Unusable guest
- **WHEN** isolated execution fails or exceeds its limits
- **THEN** the job blocks without creating a branch or requesting a repair

### Requirement: Local result
The worker SHALL keep passing output on one local branch without modifying the checkout or authorizing external effects.

#### Scenario: Corrected candidate
- **WHEN** the repair passes all original examples with the web process stopped
- **THEN** the branch contains the tested source, examples, specifications and project documentation
- **AND** reading the completed result again requests no additional turn or commit
