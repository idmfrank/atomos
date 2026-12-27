## Why

The resource can validate renewable tokens but asks the client for read access alone. A simulated client supplied the missing scope independently.

## What changes

Advertise the offline grant only for valid, explicitly renewable policies. Derive the simulated login from the actual challenge and verify it through the local proxy.

## Impact

Only the private OAuth adapter and its tests and guidance change. No new project permission or remote operation.
