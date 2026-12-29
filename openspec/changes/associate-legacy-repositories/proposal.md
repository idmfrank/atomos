## Why

An existing catalog project can have a history unrelated to its private GitHub repository. Creating another project loses continuity and enrolling a publisher grants unnecessary authority.

## What Changes

Add an operator-reviewed, metadata-only association and a read-only receipt by project ID. Leave local evidence and publisher grants unchanged.

## Capabilities

### New Capabilities
- `legacy-repository-association` pins the reviewed private destination.

### Modified Capabilities

None.

## Impact

Optional catalog table, operator CLI and repository status query. No content migration or new network access from the catalog.
