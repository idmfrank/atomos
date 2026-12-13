# Local agent and private browser interface

The target is one always-running Linux agent with an authenticated LAN browser. It performs routine work locally and uses optional external reasoning under an explicit policy. Persistent learning and mediated administration require separate qualification.

[Current state](../PROJECT_STATE.md) | [Active roadmap](agent-roadmap.md) | [Architecture](architecture.md) | [Security](threat-model.md) | [Resources](resource-budget.md)

## Product and interface

Keep Linux as the operating system. AtomOS is an agent runtime with memory, goals, tools and optional model reasoning. A CLI or browser is an adapter to that runtime, not the agent itself. Preserve the existing CLI for diagnostics and recovery; keep product interaction in the LAN web adapter.

Start with one owner and one active task. Serve a small browser interface from Rust on an explicitly selected LAN address, with firewall rules restricting access to the intended local subnet. Do not default to all interfaces. Validate IPv4 and IPv6 exposure, and require no router port forwarding, public reverse proxy or public tunnel. A private address alone is not an access-control boundary. The exact address and subnet must be verified before deployment.

Require owner authentication and encrypted HTTPS with a trusted local certificate arrangement before enabling privileged actions. An IP allowlist does not replace authentication. Bind browser sessions to the intended origin, use protected cookies and CSRF defenses, reject unexpected Host/Origin headers, and authorize every command and event stream. Render model/tool text as untrusted text. Keep secrets out of URLs and access logs. Certificate provisioning and LAN firewall changes are deployment work, not completed in this revision. Avoid a separate frontend service or database unless measured needs justify one.

The initial browser surface should provide conversation, task progress, a cancel control, local/provider status, external-action approval requests, and a concise action history. Browser reconnects read existing task state; they must not resubmit work. Closing a tab is not cancellation. Define explicit cancel, disconnect, restart and crash behavior before tool execution is enabled. Persist bounded task metadata and sanitized action outcomes; full transcript persistence remains a separate retention decision.

## Intelligence and execution

Use deterministic local operations and memory retrieval first. Benchmark small local models on the actual machine for task quality, latency and resource consumption before selecting one. No model, performance target or general reasoning capability is verified by this revision. Keep the current zero-incremental-spend constraint for optional external inference; no paid fallback or automatic credit spending.

The runtime owns task state and permissions. A model proposes a plan or structured action; a local policy check authorizes it, an executor performs it, and a verifier checks the result. Model output, files, retrieved pages and tool output cannot grant permissions or override owner policy. Bound steps, runtime, output, retries and concurrent work; retain an interactive cancel path and reserve resources for SSH and recovery. Do not add continuous inference merely to keep the agent busy.

## Authority and the device boundary

The intended standing authority covers local files, processes, services and system administration on the dedicated device. Routine actions within an approved task should not require repeated prompts. Administrative capability should be mediated by a narrow executor; the web process should not run as root. Protect connectivity and maintain a recoverable previous deployment/configuration when applying changes. These are automatic execution requirements, not requests for repeated owner approval.

An action is external when its effects or disclosures extend beyond the device, even when started by a local command. This includes outbound requests, inference, package downloads, Git pushes, email, purchases, and changes through mounted remote storage, remote databases or cloud credentials. A local file path or subprocess is not proof of a local-only effect. Network policy must cover subprocesses and privileged execution, not only the model client. DNS, redirects and dependencies also count as network activity. Preserve separately approved existing SSH connectivity. Authenticated LAN browser request/response traffic is permitted by the configured service policy and does not require per-packet approval.

External work requires owner approval of the concrete destination, effect, data and cost boundary. A bounded standing policy can authorize repeated inference or approved downloads without a prompt per request. No such new policy is activated by this design revision. The model cannot approve its own requests. Credential access and private-memory disclosure retain their separate gates; broad local autonomy must not become credential export authority.

Enforcement needs an explicit design and adversarial tests: an unrestricted root shell can bypass an application-only egress check. Do not claim a hard external boundary while arbitrary commands or administrative tools can bypass it. Separate planning, execution privileges and network authority, document residual trust in the owner/host administrator, and fail closed where an action's boundary cannot be established. The bounded filesystem process uses mandatory kernel isolation; administrative mechanisms remain to be implemented and validated, not implemented here.

The [MVP contract](mvp-contract.md) supplies the concrete first-release scope and acceptance gates. Its default retention/work limits refine these architectural requirements without enabling any capability.

## Delivery sequence

Use the [active roadmap](agent-roadmap.md#delivery-stages) for implementation order. Verify the direct and scripted report flows during offline release qualification. Keep the accounting simulation isolated from owner data. Any external qualification requires separate approval. Service administration and local model selection have separate evidence requirements.

## Implementation and evidence boundary

Current source includes the maintenance CLI, durable synthetic task/worker and authenticated HTTPS/PAM web control plane. The [bounded filesystem executor](local-tools.md) connects to [durable typed local tasks](durable-local-tasks.md) in explicitly configured web mode. Natural-language reasoning, mediated administration, learning, observation and provider integration remain pending. Actual installation and qualification evidence stay private; source changes do not deploy capabilities.