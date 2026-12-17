# Tasks

These work items describe the proposed capability. Completing the design does not authorize deployment or live requests.

## 1. Design and feasibility

- [x] 1.1 Define one conversation per bound project, separate local records from provider state and specify independent acceptance scenarios.
- [x] 1.2 [Evaluate the OpenAI adapter offline](../../../docs/provider-feasibility.md) with synthetic credentials, usage signals, error states and a deterministic alternative. Document unsupported features and any separate live qualification needs.
- [x] 1.3 [Prototype the return journey](../../../prototype/README.md) with a narrow screen and keyboard.
- [ ] 1.3.1 Check whether the owner can explain the next choice and its consequences without searching technical panels.
- [ ] 1.4 Reconcile the release contract, migration plan, resource budgets and implementation sequence before enabling new behavior.

## 2. Private project workspace

- [ ] 2.1 Verify authenticated private access, session expiry, origin checks, cross-project denial and recovery with the browser disconnected.
- [ ] 2.2 Exercise Git provisioning failures, missing bindings, remote substitution and branch changes using disposable repositories.
- [ ] 2.3 Verify concurrent input, lost acknowledgements, late events, restart, scoped search, retention and backup reconciliation in one local history.
- [ ] 2.4 Compare context size, local latency and storage growth with fixed histories. Check retrieval beyond the provider window and label unknown measurements.

## 3. Reasoning and execution

- [ ] 3.1 Test attribution, disclosure, cancellation and provider replacement with forced session loss. Confirm a proposal cannot cause a direct effect.
- [ ] 3.2 Round-trip a reviewed OpenSpec change in a disposable repository and reject stale bases, private fields and unsupported changes.
- [ ] 3.3 Verify ordinary and scheduled operations, protected administration, changed grants, boundary crossings and restart at each effect boundary.
- [ ] 3.4 Exhaust a simulated shared allowance with concurrent projects. Check paused, unknown, cancelled and recovered cases with zero duplicate dispatches and no paid fallback.
- [ ] 3.5 Run applicable security, usability, recovery, resource and release gates before proposing promotion of verified behavior into baseline specs.
