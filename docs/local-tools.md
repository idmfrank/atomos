# Bounded local tools

The isolated Rust executor is connected to opt-in [durable local tasks](durable-local-tasks.md); direct maintenance use remains explicit. The [sample workspace](ssh-workspace.md) exposes only a fixed report read through its registry. The [project command](project-memory.md) never invokes the executor. [State](../PROJECT_STATE.md) | [Security](threat-model.md) | [Runtime](task-runtime.md).

## Implemented contract

The production `atomos-tools` executable performs exactly one typed request in one private, explicitly initialized workspace. It supports the fixed sample report check, UTF-8 read/create/replace, mkdir, list, literal filename search, move, recoverable trash/restore and aggregate read-only filesystem/memory/CPU inspection. There is no shell, arbitrary executable, service control, package manager, network operation, credential access or model call. Inspection does not implement process/service/log inspection yet.

The library is a reusable SDK, not an isolation boundary: only the production executable installs the required sandbox. The benchmark reference and adversarial probe are fixture programs, not alternate production entry points. There is no sandbox bypass flag or fallback.

## Registration and transport

The operator creates an empty mode-0700 workspace owned by the unprivileged executor identity. Supply all arguments explicitly:

```text
atomos-tools --workspace /PRIVATE/WORKSPACE --max-bytes 1048576 --max-entries 256 --reserve-bytes 65536
```

Send one JSON object through a pipe; read a single JSON reply through a pipe. Initialization is a separate explicit request, never automatic restart behavior. Existing/corrupt/missing policy is never silently reset. Workspaces are not owner-home grants. Never initialize over existing owner data.

Standard input/output/error must be anonymous pipes, terminal devices or /dev/null. Socket and regular-file stdio, extra inherited descriptors, nonzero inherited/permitted/effective/ambient capabilities, root, differing effective identity and multiple threads are rejected. Unsafe stdio exits without writing a reply. The durable launcher uses a fresh --child-of entry to drop all capabilities, set no-new-privileges/parent-death protection and close extra descriptors before the unchanged mandatory sandbox. Ordinary direct entry still refuses inherited authority.

Requests reject unknown/duplicate fields and unknown operations. Paths are private data; no raw arguments or diagnostic text are logged. The protocol is internally tagged by `op`:

| Operation | Additional fields |
| --- | --- |
| initialize, inspect | None |
| list, read, mkdir | path |
| create | path, text |
| replace | path, expected_sha256, text |
| move | path, destination, expected_sha256 |
| trash | path, expected_sha256 |
| restore | recovery, destination, expected_sha256 |
| find | name_contains |

`list` accepts "." for the workspace root. Other paths are relative ASCII components using letters, digits, dot, underscore and hyphen; maximum 256 bytes, eight components, 64 bytes/component. Empty, absolute, dot/parent, backslash and reserved `.atomos*` components are rejected. Search is literal, not regex/glob/content search.

A successful complete reply has exit status zero, `ok:true`, `policy:"local-workspace-v1"` and a typed `output`. Outputs contain listing entries/truncation, exact text/SHA-256, changed hash/recovery token or aggregate inspection fields. Errors have nonzero exit status and a bounded category: invalid, denied, missing, conflict, capacity, cancelled, deadline, unsupported, io or unconfirmed. Signal termination may yield an empty/partial frame. A caller must require successful exit, complete valid JSON and `ok:true`; partial output is never success.

## Kernel boundary

Linux openat2, Landlock ABI V3 fully enforced, seccomp and no-new-privileges are mandatory. Unsupported kernels/filesystems fail closed. The backing filesystem must be ext4, XFS, Btrfs or tmpfs. Tmpfs is supported for synthetic operation, not device-durability evidence. Remote/FUSE/overlay filesystems are rejected.

Descriptor-relative openat2 uses BENEATH, NO_SYMLINKS, NO_MAGICLINKS and NO_XDEV for children. It rejects symlinks and mount crossings, including same-filesystem bind mounts. Only private owner directories and single-link regular files are accepted; devices, FIFOs and sockets are rejected. Pinned regular-file reads check identity/change metadata and content bounds.

Landlock permits only required workspace reads/writes/directories/renames; it grants no execution or special-file creation. Seccomp is a syscall allowlist: socket creation, network, exec, process creation, mounts, ptrace and other unlisted authority are denied. Narrow preopened read-only system-stat descriptors are explicit capabilities; Landlock does not revoke already-open descriptors. Inherited descriptor checks are therefore mandatory.

This confines this process, not other processes sharing its identity. Trusted registration, filesystem/process ownership and an operator-controlled workspace are assumed. Same-UID/root tampering and hostile concurrent mount changes are outside this boundary. No unrestricted root shell is provided.

## Bounds and recovery

| Limit | Enforced bound |
| --- | --- |
| Request/reply | 64 KiB each |
| File text | 8 KiB UTF-8 |
| Listed/search results | 128, explicit truncation |
| Configured logical file bytes | 64 KiB–32 MiB, includes staged/recovery files |
| Configured entries | 8–512, includes internal artifacts |
| Configured free-space reserve | 64 KiB–1 GiB |
| CPU/address space/open files | 2 CPU seconds / 128 MiB / 64 descriptors |
| Per-file kernel size limit | 64 KiB |
| Execution budget | 4-second cooperative deadline; 5-second process alarm, TERM/INT stop |

Free-space checking is a preflight, not an atomic disk reservation. Logical payload accounting does not include every filesystem block, directory or journal cost. A parent must supervise the process; signals cannot guarantee hard real-time completion during uninterruptible kernel I/O. Bounds are project policy, not deployment measurements.

Private `.atomos` metadata stores a versioned policy marker, random staged files and recovery artifacts. An exclusive advisory lease serializes cooperative executors. The owner explicitly unlocks when its operation ends; a descriptor briefly inherited by a concurrent fork cannot extend the finished operation's lease. The descriptor remains close-on-exec, and a second active owner is still rejected. Create/move/trash/restore refuse overwrite. Replace requires an expected current SHA-256 and preserves the original backup. Files and affected directories are synchronized before success; final content/source state is independently checked. Recovery tokens refer only to private .bak/.trash artifacts and restore never overwrites.

A stale hash rejects before mutation. Expected hashes plus an advisory lease are not atomic compare-and-swap against an uncooperative external writer. Any error after mutation starts is `unconfirmed`: artifacts are retained, no blind cleanup or retry. Cancellation/deadline can leave a partial effect or staged artifact. The standalone tool owns no task journal or retention purge. The durable worker supplies scoped identity, intent/receipt persistence, interrupted-effect handling and independent final verification for typed worker requests.

## Verification and remaining work

`bash scripts/test-tools.sh` runs 13 Rust and ten process fixtures. They independently check lease release with a surviving duplicate descriptor, active-owner exclusion, exact effects, registration, quotas, stale hashes, unsafe paths/hardlinks/symlinks/special files, redaction, strict parsing, cancellation, blocked input/output, inherited descriptors, outside access, socket/exec denial and a directory moved outside scope after its descriptor was opened. For affected deployments, the [manual tools check](resource-budget.md#which-checks-run-when) runs two privileged fixtures for bind mounts and root or inherited capabilities on a disposable hosted runner. Never run these fixtures on deployment accounts.

`bash scripts/benchmark-tools.sh` compares 30 identical 8-KiB reads through the direct SDK and isolated executable, requiring exact bytes/hash/final state and reporting errors plus p50/p95/p99. The difference includes process startup, sandbox and JSON transport, not a pure bridge or power result. Only hosted-runner measurements may be published.

[Durable tasks](durable-local-tasks.md) bind tools to intent, policy, verification, cancellation and crash reconciliation. The [sample report command](durable-local-tasks.md#sample-report-command) checks one fixed workspace file against the bundled fixture before returning status and evidence. Service administration is outside the core workspace path. Full A02–A04, A06 and A07 qualification remains pending.
