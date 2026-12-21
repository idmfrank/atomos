# Private workspace access

## Purpose

Let one owner securely return to the project from the local network while the worker remains independent.

## ADDED Requirements

### Requirement: Enable only an explicit private HTTPS origin

The browser service SHALL default to disabled. When enabled it SHALL use the privately configured canonical HTTPS hostname on TCP port 443, a trusted matching certificate and an explicit LAN boundary. It SHALL fail closed if the binding, certificate or access policy cannot be verified.

#### Scenario: No entry configured
- **WHEN** the caller supplies no configuration
- **THEN** no socket is opened and no certificate or account is required

#### Scenario: Isolated entry readiness
- **WHEN** an allowed peer uses the configured server name and Host over validated TLS and requests `GET /ready`
- **THEN** the entry returns only a fixed readiness line and closes the connection without reading the worker or project state

#### Scenario: Another name on the certificate
- **WHEN** an allowed client uses a different server name covered by the same certificate
- **THEN** it receives no application response even if the HTTP Host would match

#### Scenario: Private deployment is incomplete
- **WHEN** the address is missing, the certificate is invalid or the port belongs to another service
- **THEN** the interface stays unavailable without opening a wildcard, plaintext or alternate listener, and independent recovery remains accessible

#### Scenario: A request comes from outside the private network
- **WHEN** an unapproved IPv4 or IPv6 client attempts to connect
- **THEN** it receives no workspace response or login page

### Requirement: Authorize every browser operation

AtomOS SHALL authenticate the OS owner, scope requests and event streams to the selected project and reject forged origins, invalid sessions and cross-project references. Provider login SHALL confer no application access.

#### Scenario: Logout with work in progress
- **WHEN** a session expires or the owner logs out after a task was accepted
- **THEN** its requests and streams lose access while accepted work retains its independent task authority

#### Scenario: Local account invalid
- **WHEN** login names another owner, fails password or account checks, or the OS policy changes the authenticated identity
- **THEN** no new session is issued and the browser receives no account details

#### Scenario: Reconnect or replace
- **WHEN** the owner reconnects with the current cookie for the configured project
- **THEN** the entry can confirm the session without dispatch, and a new successful login invalidates the previous cookie and anti-forgery proof

#### Scenario: Browser access ends
- **WHEN** a valid logout succeeds, an idle or absolute limit is reached, the scope is replaced or the entry restarts
- **THEN** the prior session cannot access the project and the entry sends no cancellation to a worker

#### Scenario: A client attempts a foreign mutation
- **WHEN** a request has a foreign origin, invalid anti-forgery proof or a project identifier outside the current grant
- **THEN** no data is disclosed, no task is admitted and no decision is consumed

### Requirement: Preserve acknowledged state during migration

Workspace upgrades SHALL preserve stable project identity, outstanding accounting, consumed decisions and task intent. They SHALL require a verified recovery path and refuse incompatible or unreconciled state before dispatch.

#### Scenario: Upgrade interrupted during import
- **WHEN** a staged migration fails before activation
- **THEN** the original binding and records remain usable and the staging copy has no dispatch authority

#### Scenario: Recovery encounters newer effects
- **WHEN** a backup predates a completed action, cancellation, forgotten record or consumed grant
- **THEN** the affected state remains unavailable until reconciled and restore cannot replay an effect, restore disclosure or renew authority

### Requirement: Supervise the entry and worker independently

Accepted work SHALL remain independent of browser sessions and entry process lifetime. Recovery SHALL inspect the existing task and receipt without dispatching the work again.

#### Scenario: Last browser leaves before scheduled work
- **WHEN** the owner signs out and the entry stops before an accepted schedule becomes due
- **THEN** the available worker completes the scheduled check with no connected client and a reconnect reads the original occurrence

#### Scenario: One service crashes
- **WHEN** the entry or worker restarts independently after the scheduled check completed
- **THEN** the other service stays running, entry restart invalidates old sessions and recovery returns the same receipt with no additional dispatch

#### Scenario: Roll back browser intake after completion
- **WHEN** the operator rolls the entry back to readiness only
- **THEN** session access is unavailable and the original task and receipt remain inspectable through the independent workspace command

### Requirement: Isolate the owner access trial

The entry SHALL serve the fixed owner page only in explicitly selected page mode. A page session SHALL grant no repository, provider or task access.

#### Scenario: Owner opens a session

- **WHEN** the designated owner signs in through the trial page with valid OS credentials
- **THEN** only the entry session is established and no provider request is sent

#### Scenario: Page disabled

- **WHEN** the operator disables sessions or changes the entry to ordinary project scope
- **THEN** the previous page session loses access and the static page is unavailable

### Requirement: Separate offline conversation access from owner login

An explicitly configured offline entry SHALL expose only a verified disposable project to the authenticated owner and SHALL limit provider interaction to local simulation.

#### Scenario: Recover the conversation without sending again
- **WHEN** the owner signs in after restart and reads the latest page
- **THEN** the entry shows committed owner messages, instance activity and labeled simulated suggestions in the existing order without starting or finishing any turn

#### Scenario: An earlier delivery may have reached the adapter
- **WHEN** a submission is repeated after its message committed and the reply was lost
- **THEN** the original message stays unique and no replay attempt is created or resumed

#### Scenario: Browser attempts to expand access
- **WHEN** a caller lacks the configured session or request proof, supplies a different project or asks for a catalog command
- **THEN** the request fails without returning conversation data or modifying the catalog

### Requirement: Opt into workspace startup

An explicitly enabled workspace SHALL start its private entry and required sockets at boot independently of an interactive login, without granting provider access.

#### Scenario: Restart with closed sessions
- **WHEN** the host restarts after the owner has ended all live sessions
- **THEN** the workspace requires fresh authentication, preserves project history and starts no provider request

#### Scenario: Entry cannot start
- **WHEN** repeated entry failures exhaust the startup budget
- **THEN** the configured login-only recovery service can take over without exposing a project or changing the worker
