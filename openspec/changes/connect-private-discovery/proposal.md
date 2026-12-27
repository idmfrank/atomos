## Why

Owners should be able to use their existing assistant to direct a private worker. A second planning conversation duplicates decisions and makes it hard to tell whether a remote client can actually reach the project. Prove the least consequential round trip first.

## What Changes

- Add an opt-in, read-only MCP stdio adapter for health and active project names and IDs within a locally selected scope.
- Reuse the catalog's workspace, history and repository checks behind a separate local process. Keep the existing inbox and owner interface available.
- Define independent acceptance gates for hosted connectivity, task control, execution, delivery and retirement. Only implement the discovery probe in this change.

## Capabilities

### New Capabilities

- `private-discovery` covers the first two client tools and the boundaries of their connection test.

### Modified Capabilities

None.

## Impact

A separate optional binary and a fixed-function local catalog operation. No live enrollment, schema migration, network listener, default provider call or change to project authority. The current publisher, scheduled worker, approval paths and recovery copies stay in place.
