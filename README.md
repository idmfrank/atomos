# AtomOS

AtomOS is a local-first agent runtime for Linux. One owner uses a private browser to submit work, inspect the evidence and pick up a task after reconnecting. Rust handles execution and policy. SQLite stores durable tasks and graph memory.

[Roadmap](docs/agent-roadmap.md) · [Current state](PROJECT_STATE.md) · [Architecture](docs/architecture.md) · [MVP acceptance](docs/mvp-contract.md) · [Security](docs/threat-model.md)

## What works today

- The [LAN web interface](docs/lan-web.md) supports HTTPS, OS authentication through PAM, protected sessions, task history, cancellation and reconnect.
- The [worker](docs/worker-service.md) runs a synthetic task or, when explicitly configured, [typed local actions](docs/durable-local-tasks.md). Local mode uses a separate store, a scoped workspace and [isolated file tools](docs/local-tools.md). It records intent before execution and verifies results before reporting success.
- [Graph memory](docs/amg-architecture.md) supports scoped retrieval, provenance, corrections, deletion and recovery. The [maintenance CLI](docs/cli-session-contract.md) supports bounded local and mock sessions.
- [Inference foundations](docs/inference-architecture.md) support offline response replay, request admission and usage accounting. The [owner utility](docs/owner-auth.md) handles authentication, [account continuity](docs/owner-auth.md#returning-account-on-a-new-host) and model discovery separately.

The current browser submits explicit actions. Free-form planning, automatic learning, service administration and live model calls are pending.

## Check the sample report

In [local mode with the sample installed](docs/durable-local-tasks.md#sample-report-command), select **Sample report status**, enter **“Show the status in the sample report.”** and choose **Check report**.

The sample export **failed**. It expected 12 records and received 9. The task **completed** when AtomOS independently verified that finding. The browser shows the supporting line, one local dispatch and zero model calls. Reload and choose **Inspect** to retrieve the saved result. Try “Status?” to see a clarification with no dispatch.

The [capability registry](docs/durable-local-tasks.md#report-identity-and-policy) has one active entry for the fixed sample read. Direct commands and simulations use the same limits. Other typed file actions remain separate.

**Inspect** shows who requested the read, the task agent ID, policy version and the reason for permission or denial. A permitted read can still fail if the sample changes. [Report policy](docs/durable-local-tasks.md#report-identity-and-policy) describes how retries retain the original decision.

## Try a scripted proposal

In the same local workspace, enter **Sample report status** and choose **Run simulation** with either action.

| Action | Expected result |
| --- | --- |
| **Mock · Explain sample report** | One verified local read. A separate **Simulated explanation** says the export fell short by three records. |
| **Mock · Test a different report** | The policy refuses the proposed substitution. No read or explanation follows. |

Both scenarios use a fixed [offline script](docs/inference-architecture.md#scripted-report-proposals) with zero model calls. **Inspect** keeps the proposal, permission decision and actual outcome distinct across reloads.

## Offline record counts

The [shortfall fixture](docs/durable-local-tasks.md#offline-shortfall-candidate) checks missing records from a single batch. It verifies the answer independently and withholds a number if recoveries may overlap. Only the evaluation build includes this candidate. The browser and worker have no new command.

The [interpretation replay](docs/durable-local-tasks.md#shortfall-observation) compares proposed fields with a fixed synthetic answer key. It can flag incorrect fields and overlooked requests to take action. There is no model client or execution route in the replay.

The [source review](docs/durable-local-tasks.md#shortfall-source-review) checks each count against the complete synthetic request. Try a correction or supply a missing value in a local preview. Unrecognized wording and extra actions stay on hold.

## Offline accounting

The [attempt simulation](docs/inference-architecture.md#offline-task-attempts) tests per-task and aggregate call and cost limits. It uses a separate disposable SQLite store with synthetic prices. A cancellation before a simulated send releases the hold. After a possible send, the hold survives restart until matching usage arrives. Direct and mock report tasks still make zero model calls.

The [current engineering state](PROJECT_STATE.md) identifies the source covered by the release checks. Step 9 starts with a [read-only review](docs/owner-auth.md#offline-qualification-review) of the proposed synthetic request and any outstanding usage. Run `node scripts/auth/qualification-review.mjs preview` without credentials. The [provider rehearsal](docs/inference-architecture.md#offline-provider-exchange) exchanges those bytes with an in-memory TLS peer. A separate [owner-only qualification command](docs/owner-auth.md#one-use-qualification) can send that one fixed request after interactive approval. An [optional diagnostic](docs/owner-auth.md#separate-media-diagnostic) requires a specific older media rejection and its own approval. If the diagnostic confirms missing headers, [owner-limited stream checks](docs/owner-auth.md#owner-limited-stream-checks) allow up to two new tests, each separately approved. The [response diagnostics](docs/owner-auth.md#response-diagnostics) report where stream validation stopped without recording response text. Verification still requires independent server evidence. The browser has no provider access.

## Development

Use a prepared Linux development environment with Rust 1.95 for the workspace, SQLite and PAM development libraries, libclang, pkg-config, Python and Node.js. Keep the checkout, test stores and installed release separate. Fetch locked dependencies during provisioning.

```bash
cargo fetch --locked
python3 scripts/check-publication.py
cargo test --locked --offline --workspace --features atomos-core/atomic-admission
```

Run focused tests directly in the approved Linux checkout. For example, use `bash scripts/test-auth.sh` for account and stream policy changes or `bash scripts/test-local-tasks.sh` for scoped file tasks. Use synthetic data and keep credentials out of tests. Scan changes and metadata before publication.

Pushes and pull requests start no GitHub Actions. For a deployment that needs disposable Linux login, browser or privileged mount tests, manually select the relevant scope in **Deployment checks**. See [validation and benchmarks](docs/resource-budget.md#offline-checks) for the decision table and local commands.

## Maintenance CLI

```bash
cargo run --locked --offline -p atomos-cli --bin atomos -- --session
```

Use `/help`, `/status`, `/clear` and `/quit`. The default session is local/mock. Conversation memory is read-only. Use the memory administration tool for explicit changes.

## Operating boundaries

Start with one active task and a bounded queue. Keep local operation useful with inference disabled. External requests require an approved destination, payload, purpose and spending limit. Never infer authority from a prompt or tool result. The full [local-agent acceptance gates](docs/mvp-contract.md#acceptance-gates) include independent reasoning, learning, recovery and device qualification.

Use [generic operations guidance](docs/lan-web.md#configuration-and-operations). Keep deployment identifiers, credentials, configuration and measurements private.
