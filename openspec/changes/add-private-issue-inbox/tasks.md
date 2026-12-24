## 1. Design and owner setup

- [x] 1.1 Specify optional instance selection, draft routing and comment boundaries.
- [ ] 1.2 Review the envelope and owner workflow, then implement private enrollment, revocation and least-privilege credential checks.

## 2. Offline implementation

- [x] 2.1 Validate envelopes against supplied actor, project and private repository facts using disposable fixtures.
- [x] 2.2 Persist attributable drafts, immutable revisions, receipts and pending acknowledgments in the catalog.
- [x] 2.3 Integrate clarification replies and status readback with loop, edit, restart and uncertain-write tests.
- [ ] 2.4 Test bounded polling, rate limits, complete service isolation and continued local operation during outages.

## 3. Release

- [ ] 3.1 Verify installed isolation offline and document configuration, status, rotation and recovery.
- [ ] 3.2 Separately authorize a private trial with both request kinds and a comment round trip. Verify no duplicate work or unintended disclosure before enabling ongoing polling.
