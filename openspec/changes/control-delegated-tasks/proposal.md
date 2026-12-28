# Inspect and cancel delegated tasks

## Why

An assistant needs to distinguish a queued assignment from a completed check and withdraw an accidental request before work starts.

## What changes

Add separately authorized task reads and conditional cancellation through the existing private connection. Keep records in the catalog and use the same task states as the workspace.

## Impact

Opted-in connections expose three more tools. Cancellation records remain visible. No new execution, file transfer or publication capability.
