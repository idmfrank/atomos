# Criterion evidence Specification

## Purpose

Let an owner check one precise acceptance criterion against a previously verified sample receipt without starting any work.

## Requirements

### Requirement: Independent receipt check

The workspace SHALL resolve only an existing scoped sample key and recheck the worker proof before returning a versioned, bounded observation.

#### Scenario: Completed check with a failed report

- **WHEN** an authorized caller requests proof of the completed sample report
- **THEN** verify the task and receipt and distinguish the failed export from successful verification without dispatching a task

#### Scenario: Unavailable proof

- **WHEN** the key is missing, the scope differs or the receipt cannot be verified
- **THEN** return no usable proof and never submit a replacement

### Requirement: Exact criterion

The selected project SHALL link only a supported criterion on a current exact draft to a verified sample observation using the separately configured local workspace.

#### Scenario: Distinct outcomes

- **WHEN** the same verified sample is tested for the expected export count and for detection of the failure
- **THEN** the count criterion is unmet and the detection criterion is met without changing approval or work state

#### Scenario: Unsupported claim

- **WHEN** a draft is stale, the criterion is unsupported or the caller supplies an outcome
- **THEN** refuse to create the link

### Requirement: Recheck and withdrawal

The project SHALL distinguish a saved relationship from fresh evidence and preserve valid references across recovery.

#### Scenario: Changed or unavailable evidence

- **WHEN** a draft is edited or forgotten, or a fresh source check cannot confirm the original receipt
- **THEN** show stale or unknown without reporting a current outcome or silently rebinding

#### Scenario: Removal

- **WHEN** the owner withdraws an exact relationship
- **THEN** preserve the draft, review, work and original receipt even if the worker is offline
