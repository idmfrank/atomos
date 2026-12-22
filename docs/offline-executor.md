# Offline Codex execution boundary

This development check follows an approved task from a trusted supervisor through two simulated model calls and a local test. It uses the official [Codex App Server](https://developers.openai.com/siwc/token-sharing-open-source/codex-app-server) over standard input and output. A synthetic provider stands in for the personal plan. The [optional service check](#isolated-services-and-account-preview) adds a separate read-only inspection of an existing account after simulation. Neither path includes a live provider transport, browser route, persistent listener or installation step.

The separate [owner supervisor](#owner-supervisor) can qualify one synthetic question after explicit authorization. It never enables project inference.

## How the boundary works

1. The supervisor starts [the account process](../scripts/executor/fixture.mjs) with networking denied. It creates a disposable encrypted profile using the existing account store and scope checks. Only the account process handles its passphrase and credentials. The test covers expiry, missing scope and simulated renewal with retained history.
2. The supervisor starts the trusted app server in an empty directory. Its only provider is a temporary loopback test bridge with a random capability. The capability authenticates this test connection only. The bridge accepts bounded Responses requests and adds the trusted project and task binding at the pipe boundary. The app server receives no plan token, checkout, account directory or shell authority. A local user without the capability cannot consume a request.
3. The [broker](../scripts/executor/broker.mjs) checks the fixed model, request envelope, grant, scope and budget. The fixture accepts only a simulated transport. It returns a typed completion or a closed error state. The bridge emits synthetic streaming events to Codex. No raw prompt, account identifier, credentials, test output or response text goes into the accounting database.
4. A fixed host decision maps one expected answer to the approved packing check. The [runner](../scripts/executor/runner.py) copies a bounded set of Python source bytes into a disposable directory. It cannot receive a shell command or destination path. A second turn acknowledges the check. All fixtures, transcripts and journals are removed with the test directory.

### Accounting and recovery

- The private SQLite journal binds one lease to one account, project, task, deadline, history and budget. Provision the directory from the supervisor only. Swapping the journal would bypass accounting. A new lease or reset is outside this check.
- Reserve before **each request**. A transaction permits one pending call. A repeated key or identical serialized body, wrong scope, revoked lease, stale profile or insufficient capacity cannot dispatch. The two-request fixture is a test limit.
- A confirmed reply with bounded usage replaces its reservation with reported input plus output. A limit response pauses. Interrupted delivery, a missing receipt, a malformed result and an in-flight stop retain the full reservation. Unknown prior usage stays counted. Restart never authorizes replay. Further reconciliation requires a separate decision.
- Planning units are conservative admission estimates. They cannot tell the owner how much subscription capacity remains. The supervisor supplies simulated included-usage eligibility, a capped app and disabled credit spending. No automatic refresh, resumption, paid fallback or provider retry is available.

### Isolation and limits

[Kernel controls](../scripts/executor/isolation.py) require unprivileged Linux x86-64, [Landlock ABI 6](https://docs.kernel.org/userspace-api/landlock.html) and [seccomp](https://docs.kernel.org/userspace-api/seccomp_filter.html). A missing control fails the check. The test interpreter starts with isolated imports, no site packages, a minimal environment and only null standard streams. It allows at most 32 flat Python files totaling 256 KiB. Only the snapshot and Python library tree are readable through normal file opens. Writes, executable launches, network sockets, child processes and permission changes are denied. CPU, address space, file descriptors, file size and elapsed time are bounded. Only a process status returns. A zero exit alone cannot prove that arbitrary project tests are honest.

The trusted app server has a separate policy. It can write its disposable home and execute its own binary. The port restriction limits TCP connections by port. The destination address remains unrestricted on that port. The numeric loopback URL and a connection trace check the trusted test client. This is insufficient for untrusted clients or real secrets. These controls do not hide every filesystem metadata query, isolate hostile processes under the same user, or contain general build systems. No untrusted checkout is mounted or executed by Codex.

## Run locally

Use a trusted checkout, a reviewed native Codex executable, system Python, Node with built-in SQLite, libseccomp and the kernel controls above. Keep the executable outside the checkout. Do not use an owner account directory or a live project. The check uses the system Python and Node paths on Linux.

```sh
timeout 60s python3 -I -B scripts/executor/test_offline.py /path/to/reviewed/codex
```

Expect four passing groups covering isolation and failures, disposable account and budget, interruption and restart, and the two-turn exchange. For independent network evidence, run the same command under a private connection trace and confirm every IP connection uses a single loopback endpoint. Keep traces and measurements private. Do not add this check to hosted workflows.

## Isolated services and account preview

The [service controller](../scripts/executor/services.py) runs one offline rehearsal. A trusted operator stages a reviewed root-owned release in a fresh private runtime directory, verifies its hashes and calls `run(release)`. To add the owner check, the operator supplies the existing numeric owner ID, canonical private vault path and original workspace anchor from the installed service. Keep all bindings, checksums and launchers local. Use an interactive owner terminal with live chat stopped. Never accept those bindings from the application, a model or a project.

- Start three transient system services through [systemd-run](https://www.freedesktop.org/software/systemd/man/latest/systemd-run.html). Check the service users and network namespaces are distinct and the code mount is read-only. [PrivateNetwork](https://www.freedesktop.org/software/systemd/man/latest/systemd.exec.html#PrivateNetwork=) leaves only a private loopback interface in each unit. A missing check stops the run. There is no fallback to a shared user or network.
- The app server uses its own temporary responder. The controller relays exactly two bounded request and response pairs over pipes to the simulated broker. A separate service can run the one fixed check between them. No relay output selects a command, account or path.
- Wait for the three services to exit. Only then start a network-isolated status service under the existing vault owner. Bind just the account directory read-only. The owner enters the vault passphrase privately. The controller passes it through a dedicated pipe. No Codex process, test interpreter or simulation receives it. The status process denies new sockets and restricts accessible files before reading input.
- [Account inspection](../scripts/auth/chat-grant.mjs) reuses the existing registration, qualification receipts and encrypted session journal. It checks the original project binding and compares snapshots including the profile and session file. A writer lock, missing journal, inconsistent records or a changed snapshot stops the check. It creates no lock, copy, registration, reservation or grant. A read-only snapshot is point-in-time evidence. It cannot authorize a later send.
- Report stored access freshness, prior calls, retained units, last session state and the projected total for one request. Preserve unknown usage and paused states. A renewal requirement is an offline finding. Do not refresh, unlock a chat, retry or clear a hold during this procedure. Plan tier, active subscription, model access and remaining included capacity cannot be verified offline.

The isolated account test uses a disposable profile and simulated receipts. Run it with outbound networking denied.

```sh
node --no-warnings scripts/executor/account.test.mjs
```

Keep separate evidence for the process relay, system service checks and actual owner inspection. Unit validation alone does not establish runtime confinement. The original standalone app-server test still has only the port restriction described above.

## One project task

A waiting rule can receive one Codex proposal through the [private supervisor](../scripts/executor/owner_service.py). Assigning a task in the workspace alone never spends usage. A local implementation or reusable result takes priority.

1. Select the project and full task digest in the private host launcher. The [catalog channel](../scripts/executor/project_task.py) reads the approved prompt from a waiting job. The catalog checks the project binding, published revision, Git base, local alternatives, destination and browser serial. A stale or locally solvable selection stops before authentication.
2. After a separate account decision, the supervisor excludes competing sessions and starts the protected account process and isolated Codex client. The account must have a successful fixed qualification and a compatible journal. Confirm included capacity in each applicable window and for the app, app cap below 100%, app credits off and a single sender. The broker cannot measure remaining subscription capacity.
3. Review the exact prompt, selected task, model, destination, prior holds, aggregate limits and uncapped output. The request contains one prompt with the rule, examples and expression grammar. No source files, private notes, chat context, local identifiers or tools are forwarded. Declining leaves the task waiting. A review expires after two minutes.
4. On approval the supervisor claims that exact task and rechecks it before sending. A durable reservation precedes the single SDK request. There are no retries, redirects or paid fallback. The broker reads the settlement back before the client acknowledges the answer. Project calls count toward the same usage history without advancing browser serials. Keep the updated reader installed after the first project record.
5. The local worker validates the returned expression and runs the approved tests. Only passing changes can create a local result branch. A usage limit pauses the task. Unknown delivery retains the reservation. A missing acknowledgement, interrupted claim or changed selection requires reconciliation. Never send a second request to check the first one.

### Missing replies

If the owner sees **No verified reply**, consult the closed project receipt. A fixed reason and the number of SDK events observed may be available. `event_limit` means the session exceeded 1,024 data events. `stream_limit` can indicate a size limit. A missing count is unknown. Older receipts have no such field. No stored category proves how much usage was consumed.

The private bridge rejects empty, truncated, oversized and malformed replies before streaming anything to the client. A deliberate denial carries no answer or usage. A lost owner response after a claim leaves usage unknown and the job closed to automatic replay. Keep the original holds and reconcile privately. Never send a second request to diagnose the first. Use separate temporary release directories for offline and live policy setup.

### Unknown project usage

When a project turn closes without confirmed usage, compare the saved project outcome with the encrypted account receipt. If they disagree, stop. The local reservation cannot establish how much the provider used.

1. In a network-denied maintenance window, keep live sessions closed and use the reviewed account reader. The trusted launcher supplies the existing account, workspace anchor and exact original selection from the closed claim. It checks the project, task, serial and source independently. Keep the passphrase in the owner process.
2. Read `taskRecovery(account, selection)` from [the account adapter](../scripts/auth/chat-grant.mjs). The receipt remains closed. Only a pending acknowledgment for the latest unknown project task is eligible. A missing receipt, rate limit, browser interruption or fixed qualification requires separate handling.
3. For an explicit decision, call [`reviewTaskRecovery(account, selection, idle)`](../scripts/auth/task-recovery.mjs) in the private owner terminal. The launcher must recheck the same closed selection and idle services in its synchronous `idle` callback. Check both the individual hold and total retained units. Enter cancels. The challenge expires in two minutes. If interrupted, read status before doing anything else. Never discard a writer lock or restore a previous ledger to get another attempt.
4. Confirm `recovery` is `acknowledged`, `outcome` is still `unknown`, totals are unchanged and authorized requests remain zero. This operation cannot renew access, infer capacity or enable chat.
5. A separately assigned task with a distinct identifier in the same project may enter the normal review. Keep all previous reservations in its displayed totals. Check the current grant, model and included capacity separately and approve the exact new disclosure before it can send. A second unknown result needs its own decision.

The site launcher stays private. Model output, the website and repository scripts cannot select a receipt or answer the challenge.

### Operator integration

Keep site configuration private. Pin both the installed projects executable and the account reader. Construct `project_task.catalog_channel(binary, catalog, uid, gid, anchor)` using the trusted binding and pass `selection=(control, project, task)` to `owner_service.supervise`. Use the same anchor as the account. Supply the exclusive maintenance context from the owner procedure. It must keep the account unavailable to browser sessions, verify reader compatibility and restore service on exit. No browser or model input may supply host paths or the account binding.

Run `python3 -I -B scripts/executor/test_project_task.py /path/to/reviewed/codex` with the [workspace test environment](resource-budget.md#workspace-work-checks). The disposable account process cannot create network sockets. The official app server talks only to the loopback bridge. Verify the local bypass, decline, scoped approval, mock SDK stream, persisted usage, client acknowledgement, tests and Git result. A second rehearsal under the protected service identities is required before activation.

## Project implementation rehearsal

The [offline adapter](../scripts/executor/offline_commit.py) asks the private catalog for an eligible waiting task. An idle queue does not even initialize the client. The adapter verifies the tool, claims the prompt once and starts a fresh official app server with only an isolated scratch directory. Its loopback responder validates the final user input and returns a synthetic expression. The worker separately validates the answer, generates code and tests, then commits only passing results. Duplicate claims and replies fail. An interrupted claim requires inspection. No existing account grant, project checkout or credential reaches the client.

The [tool cache](../scripts/executor/tool_cache.py) accepts a release pin from trusted host code. It verifies a native executable by size and SHA-256, installs it atomically in a private cache and rechecks it before reuse. The default is offline. A configured host policy can permit a direct HTTPS download of the pinned release when missing. No redirects, archive extraction, package scripts, system-wide installation or project-selected sources. The fixture supplies the binary locally. A missing or invalid tool leaves the task waiting and spends no inference budget.

## One-turn qualification

The [owner adapter](../scripts/executor/qualification.mjs) accepts a single first-turn request from a freshly isolated app server. It checks the final user message, model and transport settings. It builds the provider request from constants. Extra client messages, tools, paths, cache keys, developer instructions and local identifiers stay on the host. This qualifies one fixed text exchange. General Codex tool execution and arbitrary user prompts remain outside the check.

| Field | Reviewed value |
| --- | --- |
| Destination | One POST to `https://api.openai.com/v1/responses` |
| User message | `Reply with only the digit for 8 minus 3.` |
| Model and options | `gpt-6.3-astra`, low reasoning, streaming on, storage off |
| Success | The SDK and verifier accept a complete answer with reported usage, settlement succeeds and Codex returns exactly `5` |
| Limits | 30 seconds for inference, 256 KiB response, one request, no retry, redirect, tools or paid fallback |
| Accounting | Reserve 1,050,000 planning units. There is no provider output cap. Known usage replaces the hold. |

The existing HTTPS adapter pins the destination and HTTP method, validates the exact serialized body and sends only its approved headers. The app server receives a short-lived loopback capability. Only the trusted account process handles provider credentials. The return bridge constructs a local stream from the accepted constant and usage. It never forwards raw provider events or arbitrary provider text.

### Offline validation

Use the [pinned SDK](owner-auth.md#sdk-setup-for-qualification), the reviewed release verifier and the trusted native app server. Set `ATOMOS_QUALIFICATION_DECODER` to the absolute path of the release verifier. Run without elevated privileges.

```sh
python3 -I -B scripts/executor/test_qualification.py /path/to/reviewed/codex
```

The test makes a fresh encrypted history. It denies outbound sockets to the account process and replaces both auth and HTTPS transports. It checks expiry and renewal, model discovery, consent, refusal, a limit, interruption, mismatch, a successful SDK response, persisted status, replay denial and the next simulated browser send. The real app server uses a temporary loopback responder. A separate system-service rehearsal uses private network namespaces. Keep traces private.

### Owner supervisor

Run the [pipe test](../scripts/executor/test_owner.py) with the same prerequisites and a trusted app-server binary. It builds its own disposable account, declines a request, verifies the unchanged journal and runs a separate simulated approval. The SDK reads a local stream. The account process checks the saved result before the client can receive the constant answer.

```sh
python3 -I -B scripts/executor/test_owner.py /path/to/reviewed/codex
```

The [supervisor](../scripts/executor/owner_service.py) has no public command or browser route. A trusted private launcher stages a hash-checked root-owned release, the pinned SDK and the release decoder. Run each mode with a fresh release.

- For rehearsal, supply a disposable copy of the session fixture in a separate protected runtime directory. Call `supervise` with `fixture=True`. A transient unit without an account must fail to connect to a listening loopback port. The two work units then use private networks. Socket creation is denied in the simulated account process. No external lookup or real account is needed.
- For the later live check, supply the original account binding and an exclusive maintenance context. Stop browser access to the account and verify the installed reader before entering. The context must yield a check that confirms both conditions throughout approval and reservation. Restore access on exit. Never restore an older reader over a journal containing a qualification.
- Account permission allows resolution of the two fixed service names, renewal if required and model lookup. The supervisor pins the resolved IPv4 addresses in a private hosts file and a [service address policy](https://www.freedesktop.org/software/systemd/man/latest/systemd.resource-control.html#IPAddressAllow=). The account process checks local denial before accepting the passphrase and restricts TCP connections to port 443. The client stays in its own network.
- The second decision expires after two minutes. Check the exact prompt, model, destination, totals and uncapped output. Declining leaves any completed renewal in place. No inference follows a decline. Only the interactive owner may make either decision.

### Owner review and recovery

1. Use the reviewed service controller with `preview=True` for the additional isolated synthetic turn and optional read-only account preview. Keep browser chat off. The projection is an upper planning bound. A saved grant may require renewal. A preview cannot determine remaining subscription capacity.
2. Before live use, verify the merged code, the deployed account reader and the private service launcher. A tagged qualification record contributes to totals but consumes no browser serial. An older reader counts every record as a browser message and can refuse a subsequent session. Upgrade the reader first. Keep the history and workspace together during recovery.
3. A trusted owner launcher must exclude concurrent sessions, establish the installed reader version, enforce the outbound destination boundary, isolate the Codex client and verify owner eligibility. Do not accept these assertions from Codex. Keep the site launcher and account bindings out of source control.
4. Only after explicit owner permission may the account process renew if needed and check the model catalog. The owner must separately attest to included capacity in every applicable window, the same personal account, a capped app below 100%, credits disabled, a single sender, and acceptance of the displayed aggregate holds and uncapped output. Review the exact request and time-limited decision before sending. A stale or declined decision cannot create an inference reservation.
5. The shared journal seals an unknown-use record before sending. A limit pauses. Ambiguous delivery keeps the reservation. Mismatched output is withheld, even with reported usage. Inspect saved status after interruption and never resend the check. A missing client acknowledgement after settlement must be investigated separately from provider completion.

No project disclosure, repository change, automatic resumption or general live session follows this qualification.
