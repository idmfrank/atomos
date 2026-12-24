# Optional private issue inbox

## Why

An owner may want to submit requests through an external assistant while the workspace is closed. A dedicated private issue repository can carry requests and clarifications without an inbound listener. Each installation chooses whether to use one and which repository and submitters to trust.

## What changes

- Propose an opt-in GitHub transport for new project drafts and tasks in existing projects.
- Use the catalog's project identities, conversations, OpenSpec review and work queue. Keep the repository for intake separate from any delivery destination.
- Correlate replies with specific questions and keep private details local. Preserve the owner's ability to work entirely locally.

## Impact

This proposal documents [issue 165](https://github.com/idmfrank/atomos/issues/165). It grants no access and starts no poller. The normal build, setup, account, Git and scheduling policies are unchanged. No specific installation, assistant brand, account or repository name is built in.
