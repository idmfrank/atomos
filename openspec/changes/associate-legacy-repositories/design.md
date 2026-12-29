## Context

Legacy projects pin local filesystem identities. A hosting request inserts a new project, and publication authority requires a separate base and policy.

## Goals / Non-Goals

Preserve every prior row and Git object. Do not move files, configure fetches, enroll a publisher or create a second local origin.

## Decisions

An authenticated operator verifies both GitHub routes by name and numeric ID and the main tip immediately before applying an exact review against the stopped catalog. Store a unique reference with the project binding and name in one guarded transaction. Allow reads by exact active project ID under existing provisioning permissions. Treat the receipt as a snapshot.

## Risks / Trade-offs

The offline catalog relies on the trusted operator for GitHub evidence. A later rename or new tip requires fresh independent reconciliation before use. Legacy stores remain private. Restore the validated stopped backup on installation failure.
