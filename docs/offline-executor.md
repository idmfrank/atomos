# Offline Codex execution boundary

This development check follows an approved task from a trusted supervisor through two simulated model calls and a local test. It uses the official [Codex App Server](https://developers.openai.com/siwc/token-sharing-open-source/codex-app-server) over standard input and output. A synthetic provider stands in for the personal plan. The [optional service check](#isolated-services-and-account-preview) adds a separate read-only inspection of an existing account after simulation. Neither path includes a live provider transport, browser route, persistent listener or installation step.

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

## Before real work

Keep the browser worker unchanged. A future live broker needs a dedicated outbound path restricted to the approved provider, a reviewed disclosure policy and a transport compatible with the [plan limitations](https://developers.openai.com/siwc/token-sharing-open-source/preview-limitations). Bind multi-request admission to the existing durable owner history and reconcile uncertain delivery without replay. Review and approve a bounded synthetic live check separately. Repository checkout, general build authority, GitHub publication, automatic quota recovery and chat-driven task scheduling remain separate work.
