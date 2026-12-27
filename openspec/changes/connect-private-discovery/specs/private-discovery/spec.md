## ADDED Requirements

### Requirement: Scoped discovery
The probe SHALL offer only health and project discovery through a versioned MCP interface with a locally authorized scope.

#### Scenario: Valid private request
- **WHEN** a client completes initialization and requests the tools
- **THEN** health returns a non-sensitive readiness summary and the project list contains only active selected names and canonical IDs

#### Scenario: Changed authorization
- **WHEN** a project is removed, restored with a different revision, unbound or outside the workspace, or the peer is unauthorized
- **THEN** no project information or stale result is returned

#### Scenario: Untrusted requests
- **WHEN** a client supplies a destination override, a write, an invalid frame or an unsupported tool
- **THEN** no mutation, privileged operation, external request or model call occurs

### Requirement: Verify the client boundary
The operator SHALL distinguish local transport evidence from a verified call by the intended client.

#### Scenario: Local success only
- **WHEN** the local protocol and tunnel simulation pass without a real authenticated client call
- **THEN** the hosted connection remains unverified and the existing inbox remains available
