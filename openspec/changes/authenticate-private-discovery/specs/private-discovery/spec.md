## ADDED Requirements

### Requirement: Authenticate private HTTP discovery
The resource SHALL enforce the local tunnel peer, pinned issuer key, exact issuer, resource, client, owner, read scope, token lifetime and revocation policy for each protected exchange.

#### Scenario: Obtain authorized discovery
- **WHEN** an enrolled client presents a valid access token for the configured resource
- **THEN** only the two read-only tools are listed and the project result follows the current local selection

#### Scenario: Reject unauthorized calls
- **WHEN** credentials are absent, malformed, expired, out of scope or issued for another subject or application
- **THEN** the resource discloses no project data and makes no catalog call

#### Scenario: Withdraw a grant
- **WHEN** the policy revokes the token during an outstanding catalog read
- **THEN** the pending result is withheld and subsequent reads are refused

### Requirement: Separate local and hosted proof
The operator SHALL keep live use disabled until the approved issuer, actual client and service identities have been qualified in a disposable scope.

#### Scenario: Offline proof only
- **WHEN** the disposable authorization-code exchange and proxy tests pass
- **THEN** no plugin, live authorization, task, notification or fallback change is implied
