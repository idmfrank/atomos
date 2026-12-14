# Current deployment and agent operations

Current source includes a maintenance local/mock CLI and an authenticated web service with synthetic and opt-in typed file tasks. Deployment state is private; source changes do not install or activate capabilities. [State](../PROJECT_STATE.md) | [Roadmap](agent-roadmap.md).

## Installed layout

Use a private versioned release directory, a selected-current link and owner-local launchers. Resolve actual paths and installed versions from a private deployment manifest; do not publish that manifest or target inventory. Default builds have no replay/provider enabled. Reuse existing private memory; never seed fixtures into owner data or infer permission to unlock credentials.

Existing tmux can retain a CLI across SSH disconnects. Ctrl-b then d detaches; `/quit` exits and may end the last pane. The separate worker/web runtime supplies durable synthetic tasks and supervision; tmux alone does not.

## Development and release

Follow the [release checks](resource-budget.md#offline-checks) and [web activation and rollback procedure](lan-web.md#release-and-recovery). Record the tested source, build flags, artifact checksum and recovery point in a private manifest.

Prepared Linux needs current Rust/Cargo (task library minimum 1.77), compiler, pkg-config, SQLite development libraries, Python, Node and measurement tools. No speech engines, desktop stack or extra resident service. Provision dependencies explicitly, then run offline regressions and scale/recovery on the reviewed commit. Node auth tests use synthetic fixtures, not accounts or a decoder executable.

Keep source separate from installation. Fetch the reviewed commit, build a versioned release, verify hashes and smoke-test synthetic data before switching the current symlink. Retain a recoverable deployment and SSH access. Merge/deployment are separately owner-authorized. Do not copy decrypted credentials or replace issued identity to bypass accounting.

## Agent deployment requirements

Define service identity, administrative mediation, egress enforcement, resource/storage limits and task recovery. Verify LAN address/subnet, IPv4/IPv6 firewall exposure, trusted HTTPS and owner login. No public forwarding/proxy/tunnel. Startup/reconnect must not duplicate ambiguous effects.

Identify backing filesystem before durability testing; `/tmp` may be tmpfs. Use private TMPDIR on persistent disk and label RAM-backed runs separately. Bound/redact logs; keep credentials outside memory. Verify capacity/free space before capture/learning quotas. Source tests install no deployment service, privileges or capture configuration.


## Synthetic worker supervision

The worker/service implementation is merged; deployment inventory remains private. Use the generic user-service template and private values described in [worker/service operations](worker-service.md). Initialization must be explicit and is never included in automatic restart. Daemon mode ignores stdin EOF and quiesces on TERM/INT; stdio EOF stops its process. Successful process exit acknowledges quiescence. A forced supervisor kill retains interruption/ambiguity for the next start.

Use the approved remote development checkout for builds, local tests and Git preparation. Reserve [manual deployment checks](resource-budget.md#which-checks-run-when) for the isolated fixtures that require them. Keep the control client free of Cargo workloads. Do not publish connection profiles, rendered units, resource inventory, private logs or installed-version manifests. GitHub publication may use the connected account when server push authentication is unavailable; credentials need not be copied.

## HTTPS/PAM control plane

[Web operations and configuration](lan-web.md#configuration-and-operations) describes the generic unprivileged service/PAM templates, private configuration/certificates, owner OS login and explicit LAN restrictions. Local tests leave the running service and system login policies alone. Trust the host certificate through the existing trusted recovery channel before entering a password. Keep actual owner/addresses/paths/certificate fingerprints and device measurements outside GitHub.

## Local tools and standard HTTPS

Use standard HTTPS port 443 when deployment policy permits. Grant only the narrow bind capability to the unprivileged web service; verify intended private-address binding and IPv4/IPv6 firewall restrictions without exposing owner credentials. Never grant root to the browser service. Keep actual rendered units/certificates and results private.

The [local tool executor](local-tools.md) and durable integration are not activated by merge or service restart. Prepare a separate empty private workspace and explicit limits only during a reviewed deployment. Do not grant the executor the web bind capability: it must reject all inherited capabilities, close unrelated descriptors and use pipe transport. Kernel/filesystem support is mandatory. [Durable task/launcher integration](durable-local-tasks.md) is implemented in opt-in source; actual deployment still requires reviewed private setup and qualification.

## Opt-in durable local actions

[Local-task setup](durable-local-tasks.md#authority-and-configuration) requires a protected executable copy, explicitly registered workspace/limits and a separate initialized local-worker task store. Preserve the synthetic store and owner memory. Standard HTTPS/PAM remains unprivileged; the tool child drops listener capabilities without changing the parent login policy. Merge/source tests do not activate this mode or deploy binaries. Qualify actual resource, restart and cancel behavior before owner use.
