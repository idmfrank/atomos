# Proposal

## Why

An owner returning to a project should be able to ask “Where did we leave off?” without remembering a thread, finding a task key or explaining the project again. A selected briefing can still be current while newer work is missing. A list of open items can omit the reasons behind a choice.

## What Changes

Propose a private browser workspace with one continuous conversation per Git-bound project. Let the owner ask for a change, see why a decision matters, and inspect verified results in the same place. Keep project history, execution and recovery under local control across provider changes. Start with OpenAI behind a replaceable interface.

## Capabilities

### New Capabilities

- `project-conversation` binds a project to Git, keeps one local history and connects conversation to reviewed OpenSpec changes.
- `provider-access` defines replaceable AI sessions, limited disclosure and a recoverable pause on usage exhaustion.
- `project-authority` separates repository work, host administration and outside effects for interactive and scheduled tasks.
- `workspace-access` requires a private authenticated HTTPS origin, session isolation and safe migration.

### Modified Capabilities

None. The existing commands and their contracts remain in force. Future changes to those commands require separate reviewed deltas.

## Impact

This is a design proposal. It adds no runtime, grants, accounts, dependencies or migration. Delivery requires new storage, an authenticated browser boundary, a provider adapter and independently enforced execution policy. Review each increment against the [design](design.md), [tasks](tasks.md) and [release gates](../../../docs/mvp-contract.md#acceptance-gates). Keep proposed behavior out of the implemented baseline until verified.
