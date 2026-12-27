## ADDED Requirements

### Requirement: Renew an owner grant without elevating access

A private resource SHALL accept short-lived access tokens for the enrolled user and client only. A bounded renewable policy MAY allow the offline access marker together with the read permission. Renewal SHALL NOT reset expiration, overrides or revocations on the host. The resource SHALL NOT receive or store a refresh credential as a means of authorization.

#### Scenario: Continue after expiration

- **WHEN** the client exchanges a rotating refresh token with its issuer after an access token expires
- **THEN** a valid replacement access token works through the same private channel and only the two read tools remain available

#### Scenario: Refuse elevation or withdrawal

- **WHEN** the grant is withdrawn, expires or changes during a read, or a token requests other powers
- **THEN** the resource withholds the result even for a newly issued access token

### Requirement: Bind an explicit project selection

The reader and resource SHALL independently agree on a workspace anchor and one to eight ordered active project IDs and trash generations before returning project names or IDs. A separate restricted inbox mode SHALL honor the configured selection for its picker and new targeted drafts.

#### Scenario: Keep the selection narrow

- **WHEN** a project is added, the client reconnects or the access token changes
- **THEN** no project outside the selected list is returned and a client cannot override the selection

#### Scenario: Require fresh review

- **WHEN** a selected project is removed or restored, membership is lost, a binding is invalid or the reader and resource disagree
- **THEN** a read returns no partial list and access requires a valid selection

#### Scenario: Separate mobile acceptance

- **WHEN** a desktop session or disposable fixture succeeds
- **THEN** actual phone use, renewal, reconnection and independent withdrawal still require separate evidence before live project disclosure
