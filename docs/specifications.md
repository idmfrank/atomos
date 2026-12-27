# Specifications and OpenSpec

[Private intake](../openspec/changes/receive-project-requests/specs/private-discovery/spec.md) separates receipt from authority to execute and checks replay and membership.

[Project progress](../openspec/changes/read-project-progress/specs/private-discovery/spec.md) requires explicit opt-in on both sides. Test the projection and withdrawal with the [renewal fixture](../scripts/test-renewable-discovery.py).

[Workspace discovery](../openspec/changes/discover-active-workspace/specs/private-discovery/spec.md) adds an explicit alternative to a fixed project list. It never changes inbox enrollment.

[Renewal requests](../openspec/changes/request-discovery-renewal/specs/private-discovery/spec.md) bind client-facing OAuth scopes to active local grants.

[Selected discovery](../openspec/changes/scope-renewable-discovery/specs/private-discovery/spec.md) binds both reads to an owner selection, keeps refresh at the client and distinguishes mobile acceptance from offline simulation.

The [OAuth change](../openspec/changes/authenticate-private-discovery/specs/private-discovery/spec.md) requires a locally pinned grant on every protected request and separates offline proof from hosted acceptance.

[Private discovery](../openspec/changes/connect-private-discovery/specs/private-discovery/spec.md) separates read-only protocol checks and actual remote client acceptance. [Test procedure](private-execution.md#reproduce-the-private-test).

[Repository continuity](../openspec/changes/sync-verified-projects/specs/task-execution/spec.md) binds later work to verified Git history and preserves historical evidence.

[Default branch verification](../openspec/changes/merge-verified-projects/specs/task-execution/spec.md) covers opt-in scope, fast-forward checks, independent readback and interruption recovery.

[Verified guide delivery](../openspec/changes/deliver-verified-guides/specs/task-execution/spec.md) requires an authorized task commit and independent file readback before inbox completion.

## Active proposal

[Local verification](../openspec/changes/verify-local-results/proposal.md) checks earlier evidence without reassigning work. See the [requirements](../openspec/changes/verify-local-results/specs/task-execution/spec.md).

[Local task execution](../openspec/changes/execute-project-tasks/proposal.md) covers reviewed maintenance operations, independent evidence and private change delivery. See the [requirements](../openspec/changes/execute-project-tasks/specs/task-execution/spec.md) and [offline checks](../scripts/executor/test_local_tasks.py).

[Inbox completion](../openspec/changes/close-inbox-requests/proposal.md) covers task visibility and verified issue closure. Review the [requirements](../openspec/changes/close-inbox-requests/specs/inbox-completion/spec.md), [catalog checks](../scripts/executor/test_inbox_catalog.py) and [delivery checks](../scripts/executor/test_issue_completion.py).

[Inbox discovery](../openspec/changes/discover-inbox-projects/proposal.md) covers a read-only destination lookup and the existing task handoff. Review the [delta](../openspec/changes/discover-inbox-projects/specs/inbox-discovery/spec.md) with the [transport](../scripts/executor/test_issue_discovery.py) and [workspace](../scripts/executor/test_inbox_discovery.py) tests.

[Project conversation](../openspec/changes/design-project-conversation/proposal.md) proposes four new capabilities. Review the [conversation](../openspec/changes/design-project-conversation/specs/project-conversation/spec.md), [provider](../openspec/changes/design-project-conversation/specs/provider-access/spec.md), [authority](../openspec/changes/design-project-conversation/specs/project-authority/spec.md) and [private access](../openspec/changes/design-project-conversation/specs/workspace-access/spec.md) scenarios alongside the [implementation checklist](../openspec/changes/design-project-conversation/tasks.md). Use `openspec validate design-project-conversation --strict --no-interactive` and the all-contract check below. Artifact completion checks structure only. Baseline evidence still applies to current implementations.

## Decision

Use OpenSpec for public engineering requirements. The [private project command](project-specifications.md) keeps the authoritative draft in the owner's graph. [Draft interchange](draft-interchange.md) supports one existing draft using the same small Markdown layout as the offline example. No upstream CLI is invoked by the project command. The separate [catalog change command](project-changes.md) renders one new capability from a reviewed message revision. Its fixture runs the pinned validator on disposable output.

| Approach | Benefit | Cost and consequence |
| --- | --- | --- |
| Run OpenSpec for each owner request | Immediate access to artifact workflows, deltas, schemas and validation | A Node toolchain, writable Markdown tree and configuration lookup in the request path. A second mutable copy of project state needs coherence, access checks and recovery. Validation cannot establish owner approval or execution. |
| Rebuild everything in Rust | Single deployment and transaction boundary | Maintaining another Markdown grammar, migration engine, schema resolver and editor integration would couple the worker to upstream changes. |
| Native records with explicit interchange | One small Rust contract for identity and revisions, upstream tools for developer workflows | Conversion covers less than upstream. Unsupported semantics must be reported and reconciled explicitly. The adapter needs fixtures whenever the pin changes. |

The [upstream framework](https://openspec.dev/) distinguishes main specifications from proposed changes. We reviewed the [2.4.1 release](https://github.com/Fission-AI/OpenSpec/releases/tag/v2.4.1), [validator](https://github.com/Fission-AI/OpenSpec/blob/v2.4.1/src/core/validation/validator.ts), [default schema](https://github.com/Fission-AI/OpenSpec/blob/v2.4.1/schemas/spec-driven/schema.yaml), [customization](https://github.com/Fission-AI/OpenSpec/blob/v2.4.1/docs/customization.md) and [Codex integration](https://github.com/Fission-AI/OpenSpec/blob/v2.4.1/docs/supported-tools.md). The default workflow fits code changes. Project rules and operation guidance shape assistant output. Custom schemas can replace the artifact sequence and templates. Neither mechanism enforces local permissions. A custom workflow without a specs artifact cannot be assumed to produce mergeable deltas.

For a reading group, an objective, constraint and observable outcome are useful. A software design document, patch or deployment checklist may be irrelevant. Keep those optional. Consider a non-software schema only after several actual projects demonstrate a repeated need.

## Development setup

Only maintainers editing engineering requirements need Node.js 22.20.0 or a compatible newer version and npm. Install from [the lockfile](../tools/openspec/package-lock.json) in a reviewed development checkout. Dependency provisioning contacts the package registry. Keep the installation and generated Codex files local. No global install, daemon, model credentials or release unit are needed.

```bash
npm ci --prefix tools/openspec --ignore-scripts --no-audit --no-fund
export PATH="$PWD/tools/openspec/bin:$PATH"
openspec --version
openspec init --tools codex --scope project --profile core --no-animation --no-copilot-cloud
openspec validate --all --strict --no-interactive
```

Run setup at the repository root in a clean checkout. Inspect existing skills before initialization. Do not force replacement. The [launcher](../tools/openspec/bin/openspec) resolves the project copy and disables telemetry, update checks and shell setup. Keep that directory first on PATH in the development session, including when generated instructions invoke `openspec`. Check the resolved executable and version before use. Recreate the skills from the reviewed pin on another checkout. Do not run a global updater. Bumping the version requires reviewing the dependency lock, CLI flags, generated instructions, configuration, parser output and fixtures together.

The CLI generates project-local Codex workflows in `.agents/skills`. Open Codex on that checkout to discover them. A client connected over SSH from a different working directory may need the explicit commands. For example, `$openspec-propose` can turn a public engineering request into a proposal. Review it before applying changes. No plugin, global prompt, connected account or desktop badge is installed by this repository.

### Change workflow

1. Identify a public capability and the owner-visible outcome. Inspect current requirements and tests. Use `openspec new change <change>` and `openspec instructions <artifact> --change <change> --json` for manual authoring. Keep the full JSON private because it may include local paths.
2. Review proposal, delta requirements, design and tasks. Mark future behavior as proposed. Identify independent checks, regressions and rollback. A task checkbox or a valid scenario is never permission to act.
3. Compare implementation and independent evidence. Validate the change and affected specs in strict mode. An approved reviewer decides when the delta describes current behavior. Review removed requirements and lost scenarios explicitly.
4. Reconcile reviewed requirements into main specs, verify the resulting diff and remove completed working artifacts. Keep history in Git. Perform archive trials only in disposable copies. Never archive owner data with the repository.

### Baseline evidence

| Public contract | Independent checks |
| --- | --- |
| [Assisted application](../openspec/specs/assisted-application/spec.md) | [Design fixture](../scripts/executor/test_design.py) checks one scoped design, local tests, specifications and branch creation. |
| [Planning handoff](../openspec/specs/planning-handoff/spec.md) | [Private planner checks](../scripts/executor/test_planner.py) cover local bypass, selection, settlement and replay denial. |
| [Local application](../openspec/specs/local-application/spec.md) | [Worker tests](../scripts/test-workspace-work.py) cover assignment, disconnected execution, drift and recovery. [Repair tests](../scripts/executor/test_program_repair.py) cover bounded fixes and original checks. [Revision tests](../scripts/executor/test_program_revision.py) verify child commits, retained checks, disclosure and delivery. |
| [Project continuity](../openspec/specs/project-continuity/spec.md) | [Project sessions](../scripts/test-project.py) check selection, stale revisions, explicit transitions, copied roots and forgotten entries. |
| [Project specifications](../openspec/specs/project-specifications/spec.md) | [Recovery and draft tests](../scripts/test-project-specs.py) check release selection, interrupted operations, bounds, deletion and conflicting changes. |
| [Sample workspace](../openspec/specs/sample-workspace/spec.md) | [Workspace clients](../scripts/test-workspace.py) check reconnect, substitution, cancellation, restart, assessment and rollback. |
| [Instance binding](../openspec/specs/instance-binding/spec.md) | [Instance sessions](../scripts/test-instance.py) check recovery, changed keys, mismatched bindings, replay, expiry, bounded display and channel failures. |
| [Conversation review](../openspec/specs/conversation-review/spec.md) | [Review checks](../scripts/test-project-specs.py) exercise missing fields, explicit decisions, source substitution, replay and deletion. |
| [Specification handoff](../openspec/specs/specification-handoff/spec.md) | [New sessions](../scripts/test-project-specs.py) check disclosure, review changes, stale records, clearing and recovery. |
| [Specification work links](../openspec/specs/specification-work-links/spec.md) | [Relationship tests](../scripts/test-project-specs.py) check exact pairs, conflicts, capacity, stale references, withdrawal and recovery. |
| [Criterion evidence](../openspec/specs/criterion-evidence/spec.md) | [Worker and project fixtures](../scripts/test-criterion-evidence.py) check exact observations, changed bindings, uncertainty and independent withdrawal. |
| [Draft interchange](../openspec/specs/draft-interchange/spec.md) | [Round-trip fixtures](../scripts/test-interchange.py) check strict OpenSpec validation, conflicts, lifecycle and guarded application. |
| [Presentation](../openspec/specs/instance-presentation/spec.md) | The [renderer](../scripts/render-avatar.py) was checked with disposable images, markup, unknown fields and an existing output file. |

These are initial contracts. They do not certify deployment or cover every library. The [release gates](mvp-contract.md#acceptance-gates) still apply.

## Offline draft experiment

A synthetic request might be *Make the reading group accessible for people who cannot attend. Put the remote option on the agenda and keep contact details private.* A person supplied [this structured draft](../crates/atomos-spec/fixtures/draft.json). No automatic extraction or transcript ingestion took place.

```bash
cargo test --locked --offline -p atomos-spec --all-targets
cargo build --locked --offline --release -p atomos-spec --example preview
timeout 5s "${CARGO_TARGET_DIR:-target}/release/examples/preview" < crates/atomos-spec/fixtures/draft.json
python3 -I scripts/test-specification.py
```

The last check requires the pinned CLI. It uses a [managed disposable directory](storage-lifecycle.md), a known [expected document](../crates/atomos-spec/fixtures/expected.md), upstream strict validation and parsed requirement and scenario fields. A missing scenario must fail. Reversing the intended outcome can still pass structural validation. Compare the text with the reviewed intent before accepting it.

The example accepts one finite JSON document up to 4096 bytes. It permits a lower-case key up to 32 bytes and five short plain-text fields up to 160 ASCII bytes each. The v1 subset excludes markup, line breaks, unknown and duplicate keys. Canonical JSON must fit 1024 bytes. The projection contains one objective, one constraint in the purpose, one normative requirement and one WHEN/THEN scenario. It omits private identities, revisions, provenance, approvals, work and receipts. The output is an unapproved preview for an isolated directory. It is never written into the active specs by this example. General Markdown ingestion, localization, deltas and bidirectional round trips are outside this experiment.

## Native draft storage and review

- **Proposal.** Select only the relevant intent. Show the owner the objective, constraints, requirements, acceptance criteria, source and unresolved questions. Reject ambiguous scope. A source is an assertion. Keep project notes, decisions and work in their existing types.
- **Revision.** [Storage](project-specifications.md) compares scope, assertion generation and revision or absence. The [preview target](../crates/atomos-spec/src/lib.rs) covers draft fields and snapshot only. The [owner review target](conversation-review.md#exact-owner-review) uses a separate domain and covers the entire stored document including version and source. Show differences and seek fresh review after a change.
- **Decision.** The separate owner command records one approval or rejection and a reason against that exact revision. New text requires a new decision. A reviewed or approved specification conveys intent only. The worker separately binds a permitted action to local policy and any required external approval.
- **Relationships.** [Work links](specification-work-links.md) check both scoped keys and revisions. A pair expresses intent only. Keep the acceptance criterion identity and expected observation separate from the worker task key, verifier version and receipt digest. [Criterion evidence](criterion-evidence.md) compares one of two exact sample criteria with a freshly checked historical receipt. A successful task may verify a failed business outcome. Never infer closure or compliance from a task state.
- **Lifecycle.** [Archive and reactivation](draft-interchange.md#archive-reactivate-and-forget) retain private history and issue fresh revisions. Archived drafts are excluded from active selection. Forgetting deletes draft and review histories. Reconcile stale references, private copies and backups separately. Never erase required usage accounting.
- **Exchange.** [One-draft reconciliation](draft-interchange.md) checks the scoped base, local revision and incoming text. The trusted client keeps the private reference, handles disclosure and confirms the proposed change. General repositories, delta formats, renamed keys and extra sections are unsupported.

Follow [stopped recovery](project-specifications.md#stopped-recovery) before adopting persistent drafts. Keep task evidence, recorded decisions and the project graph separate.
