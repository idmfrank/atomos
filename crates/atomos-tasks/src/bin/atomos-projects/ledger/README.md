# Personal expenses

Serve this directory as static files on its own private, access-controlled HTTPS origin. No backend, remote scripts or dependency install is needed. Keep other apps off that origin. Opening a file directly can change browser storage behavior.

Choose a single three-letter currency with two decimal places before saving the first entry. Choose a suggested category or type a new one. Select a month to see the ledger, total and category totals. Run `node tests.js` in this directory to check the implementation.

Data lives in this browser profile on this origin in unencrypted local storage. Use one tab at a time. Other devices have separate ledgers. Clearing site data removes the ledger. Use sample data for acceptance. The app limits the ledger to 10,000 records and the browser's storage quota.
