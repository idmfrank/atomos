# Mediated local service administration

The opt-in service adapter supports inspect, start, stop and restart of explicitly registered, hardened local services. It shares the durable local task actor and authenticated browser/API. It is not an unrestricted shell, general systemd console, package manager, arbitrary existing-service manager or natural-language planner. [State](../PROJECT_STATE.md) | [Tasks](durable-local-tasks.md) | [Security](threat-model.md).

## Authority and isolation

The web process remains the unprivileged owner. Its pinned tool child drops inherited privileges/descriptors, connects only to the configured root-owned Unix socket and checks kernel peer credentials. Before transmitting the typed request it applies mandatory Landlock V3 denying all filesystem access and a seccomp allowlist permitting only the already-connected channel, stdio, allocation and shutdown. It cannot create another socket/process or open another path afterward. The file executor rejects service requests unless this separate client mode was explicitly selected.

The root broker accepts only the configured owner's kernel UID and four typed actions. Requests cannot choose commands, executable arguments, UID/GID, unit paths, dependencies, environment, capabilities or network destinations. Registry aliases map only to atomos-managed-ALIAS.service; SSH, the web/broker control plane, recovery and arbitrary units cannot be named. Root-owned policy, broker release and registered executable content determine a required digest. Root files and ancestors must be canonical, regular where applicable, root-owned and not group/world-writable. The registry caps services at 16, arguments at 16 and each executable at 16 MiB. Trusted root/package changes require reviewing the policy digest again.

Managed service definitions are rendered from that registry. Before every operation the broker requires the installed root-owned unit bytes to match exactly, no drop-ins/aliases/triggers, a loaded unit without pending daemon reload, the expected numeric identity and effective hardening properties. Managed services run as a separate non-root UID, with no capabilities or privilege escalation, no network namespace connectivity or socket creation (including explicit socket/socketpair and io_uring syscall denial), private temporary space/devices, read-only system files, protected homes and inaccessible credential/control locations. Dependencies, privileged hooks, writable host paths and automatic restarts are absent. Tasks cannot edit the registry or unit. Broker startup and each request require a bounded mountinfo view containing only supported local and kernel filesystems. Remote, FUSE, automounted, overlay and unknown filesystems fail closed, including unrelated mounts: no-network namespaces alone do not prevent kernel I/O through an existing remote mount. This initial policy deliberately rejects such deployments rather than trying to authorize arbitrary mount trees. Root mount changes remain trusted configuration. These limits deliberately exclude services that need host writes, credentials or networking; adding such authority requires its own reviewed policy.

Install the broker only using the reviewed [service template](../deploy/atomos-admin.service.in): root identity for system-manager authorization, an owner-accessible socket group, empty capabilities, no-new-privileges, AF_UNIX only, read-only system/protected homes and only its runtime directory writable. Startup refuses a nonmatching primary group, privilege escalation/capabilities or available IPv4 sockets. The broker's system-manager channel is privileged trusted code; this is not a claim to confine hostile root or a compromised service manager. The owner must not receive generic sudo/systemctl/polkit rights as part of installation.

## Configuration and installation

Keep all actual paths, identities, registry values and deployment evidence private. Generic root-owned registry shape:

~~~json
{
  "socket": "/run/atomos-admin/control.sock",
  "uid": 1000,
  "gid": 1000,
  "services": [
    {"name":"fixture","uid":1001,"executable":"/usr/bin/sleep","args":["infinity"]}
  ]
}
~~~

Numeric IDs above are fixture examples, not deployment values. The service UID must differ from root and the owner. Provision its local OS account/group explicitly. Install reviewed ELF copies outside writable workspaces; review the executable and transitive runtime assets. No service registration or privileged installation happens automatically at web startup.

As an administrator, use atomos-admin --render=ALIAS --config /PRIVATE/REGISTRY.json to render the unit, install it as /etc/systemd/system/atomos-managed-ALIAS.service and verify it with systemd-analyze verify before daemon-reload. Do not replace existing units or registration. Use atomos-admin --policy --config /PRIVATE/REGISTRY.json to obtain the digest. Render the broker template with reviewed private paths and owner group, verify/install/start it, then add to the existing private tools configuration:

~~~json
"services": {
  "socket": "/run/atomos-admin/control.sock",
  "policy": "REPLACE_WITH_REVIEWED_64_HEX_DIGEST"
}
~~~

Omit services for file-only behavior. None is omitted from serialized configuration to preserve existing file-only scope bindings. Enabling/changing the broker policy changes the immutable browser/task scope; old forms cannot authorize new dispatch. Never reset an existing task/memory/accounting store. Completed historic results remain readable; resuming interrupted work requires the original scope and current verified state.

A typed request is {"op":"service","service":"fixture","action":"restart"}. Browser labels are not interpreted; the form exposes four service choices only when configured. It retains exact action/alias/scope/idempotency key across lost acknowledgements and reload. CSRF, session, Host/Origin and subnet protections remain mandatory.

## Verification, bounds and recovery

The actor commits scoped acceptance and durable action intent before the service client sends an operation. The broker independently reads actual unit state before/after a bounded system-manager operation. Start requires active running state; stop requires inactive dead state; restart requires a changed invocation identity and active process. Inspect reports a consistent sampled state. The actor saves the receipt, then performs a separate read-only broker inspection and verifies the requested final state before completing the task. This verifies service-manager process state, not application-specific health or indefinite availability.

The existing one-action/one-active-task/16-pending limits, five-second intent deadline, no implicit retry, FULL-synchronous records and conservative restart behavior apply. Broker transport is 4 KiB input/16 KiB output, each read/write is time-bounded, one connection is serviced at a time, and the listen backlog is 16. Client-generated requests expire after four seconds and cannot extend their lifetime through browser data. Each systemctl subprocess has a three-second deadline, bounded stdout and discarded diagnostic stderr; no raw unit logs, environment or command output enters browser responses. The hardened broker has 128 MiB/16 tasks/64 descriptors/25 percent CPU limits; managed services have 64 MiB/32 tasks/64 descriptors/25 percent CPU and two-second start/stop limits. These are initial requirements, not device calibration or hard real-time guarantees.

Cancellation prevents new actor dispatch, kills/reaps the client and marks unresolved work uncertain. An administrative request already delivered to the broker, or a job accepted by systemd, can still finish; cancel is not rollback and does not promise that a service stopped running. Lost receipt, deadline, broker failure, changed policy/unit/executable or uncertain state cannot complete or automatically repeat an action. Resume needs a durable receipt and matching current state. A deliberate new request is needed to change the service again. The system manager is the action's lifetime owner; parent-death protection applies to the client, not the managed daemon.

## Validation and deployment gates

Pure fixtures cover strict names/actions/protocol/registration, separate identities, bounded authority, generated hardening and preserved file-only serialization. Hosted-only disposable fixtures exercise the real hardened root broker, real system manager and non-root service; start/stop/restart identity, duplicate/restart safety, unauthorized peers, stale executable/policy, altered unit definitions, kernel egress/filesystem denial, real PAM/HTTPS service tasks and a third Chromium journey. Twenty verified service inspections report full task round-trip percentiles and zero-error/state assertions; they are not equivalent to direct systemctl work or an optimization claim.

Never run the privileged fixtures on the deployment host or owner accounts. Current candidate checks/run provenance belong in PROJECT_STATE and PR metadata. Installation, actual permitted service selection, protected SSH/control-plane verification, load cancellation, recovery/reboot and soak need separate private deployment qualification. No full A01-A13 or conversational MVP completion is claimed. Natural-language planning, learning and external approvals/inference remain separate work.

The systemd execution contract explains why address-family restrictions alone do not cover socketpair or io_uring; the generated service additionally denies these syscalls. [Upstream execution reference](https://www.freedesktop.org/software/systemd/man/latest/systemd.exec.html#RestrictAddressFamilies=).

The service-state query explicitly includes empty properties. An empty or zero Job field means no pending manager job; missing and live-job values fail closed. [Upstream systemctl reference](https://www.freedesktop.org/software/systemd/man/latest/systemctl.html).
