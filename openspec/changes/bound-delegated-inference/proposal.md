## Why

The owner needs a way to delegate a computation that local checks cannot implement.

## What Changes

Add optional review and delegation operations, a single-use reservation and bounded evidence from the isolated program worker.

## Impact

Existing approval and cancellation permissions retain their original effects. A new permission and private worker enrollment are required for external inference.
