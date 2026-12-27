## ADDED Requirements

### Requirement: Request renewal during discovery

The resource SHALL request projects:read and offline_access together in its challenge, resource metadata and tool declarations only when the local renewable policy is active. Renewal SHALL NOT replace verification of short-lived access tokens.

#### Scenario: Discover a renewable grant

- **WHEN** a client starts without credentials under a valid renewable policy
- **THEN** the challenge and discovery metadata request both scopes and a client using them can renew with its issuer

#### Scenario: Keep short grants narrow

- **WHEN** a policy is absent, expired, not yet active, or does not enable renewal
- **THEN** the resource does not advertise offline access

#### Scenario: Recheck a changed policy

- **WHEN** the local policy changes during a read
- **THEN** the result is withheld and the rejection does not invite renewal under the previous policy
