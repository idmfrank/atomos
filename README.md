<h1><img src="assets/atomos.svg" width="320" alt="AtomOS"></h1>

**AtomOS is a self-hosted workspace for keeping project decisions, conversations and task results on a Linux machine you control.** Come back after a disconnect, see what finished and decide what to do next. The goal is one continuous conversation per Git project, with a worker that can keep going while you are away.

[Current state](PROJECT_STATE.md) · [Architecture](docs/architecture.md) · [Roadmap](docs/agent-roadmap.md) · [Release criteria](docs/mvp-contract.md)

## Choose a starting point

| Path | What works today |
| --- | --- |
| [Project memory](docs/project-memory.md) and [sample worker](docs/ssh-workspace.md) | An authorized SSH session can save selected decisions and open work. Submit the sample check, disconnect and retrieve the result later. No resident model or browser is required. |
| [Project workspace](docs/project-workspace.md) | Create private Git projects and switch between their saved conversations. Return to the last selection in this browser. Work-enabled installations can [move a project to Trash or restore it](docs/project-workspace.md#delete-and-restore). Operators can opt into [workspace startup](docs/project-workspace.md#workspace-startup). One composer sends to ChatGPT after session approval. Up to two recent live exchanges can carry over when you return. This opt-in build requires a qualified account and a separate installation. |
| [Plan a task](docs/workspace-work.md#plan-a-task) | With live chat off, try “Double the input, then add one” or “When a report is ready, show the total.” Review the suggested behavior and test tasks, refine unclear requests and save a project draft. The local worker can implement supported rules after assignment. |
| [Project work](docs/workspace-work.md) | Inspect committed files, find gaps in an OpenSpec change and assign local work from the conversation. The optional worker can generate and test a Python function from approved rules after the tab closes. For a different calculation or text transformation, [request a ChatGPT proposal](docs/workspace-work.md#review-a-chatgpt-proposal) with one explicit send. [Update existing functions](docs/workspace-work.md#update-an-existing-function) with automatic regression testing and rollback. |
| [Local Git commits](docs/workspace-work.md#implement-and-commit) | Assign a published rule once. The worker reuses verified work or generates a Python function locally, runs approved tests and creates a separate local branch. The conversation records the work and commit. If local work cannot solve the rule, the job waits for a [scoped Codex review](docs/offline-executor.md#one-project-task). A separately enabled supervisor can send one approved prompt. |
| [GitHub publication](docs/github-publication.md) | Connect a selected repository once with a private GitHub App. Future verified tasks can publish to new branches while the browser is closed. Follow the commit link in the project conversation. Publication is off by default. |
| [Single-project lab](docs/offline-chat.md) | An isolated HTTPS build supports Linux account sign-in and one configured Git project. Send sample messages and reopen the saved conversation after restart. The separate [owner page](docs/linux-cli-deployment.md#owner-page-trial) checks sign-in only. |
| [OpenAI SDK simulation](docs/offline-chat.md#sdk-worker) | The browser saves a queued test in the project. A separate worker delivers it to the official SDK using an in-memory response. The SDK process exits after two idle minutes. |
| [Offline Codex check](docs/offline-executor.md) | Test two simulated requests with the official app server, separate account handling and an isolated Python check. An optional [service check](docs/offline-executor.md#isolated-services-and-account-preview) verifies the existing encrypted account history with live access disabled. The [one-turn rehearsal](docs/offline-executor.md#owner-supervisor) checks consent, the SDK and saved usage with a simulated provider. A live qualification requires a separate owner decision. |
| [Interface prototype](prototype/README.md) | Open [the prototype](prototype/index.html) from a checkout to explore project switching and usage pauses with fictional data. Reloading resets the prototype. |

**Browser chat starts offline.** With [browser session controls](docs/offline-chat.md#browser-session-controls), choose **Start live chat**, review the message limit and approve once in the browser. Then choose **Send to ChatGPT** for each question in the browser. Follow-ups can include the last two exchanges from that session. Choose **Stop live chat** to end access. The browser and queue hold no provider credentials. The [first message](docs/offline-chat.md#one-reviewed-message) still has a separate review. ChatGPT has no tool access or automatic resumption. Local work has its own controls. The [workspace plan](docs/workspace-release.md) describes how accepted tasks should run independently, pause at an access or usage limit and resume safely. See the [design](openspec/changes/design-project-conversation/design.md) and [qualification checklist](docs/workspace-qualification.md) for the remaining work.

## Try the offline browser conversation

In the SDK-enabled test build, sign in and check the project name. Choose **Fill math example** and then **Test SDK offline**. You can close the tab once the test is queued. With the [queue worker](docs/offline-chat.md#durable-queue) running, return to **Latest** to see the simulated reply **5** once. A pending usage hold pauses further SDK tests. You can still read the conversation. Use synthetic data only.

The browser talks to AtomOS. Only the new message enters the local SDK request. The worker receives no account credentials or prior conversation. [Setup and limits](docs/offline-chat.md#sdk-worker) explain how the test stays offline.

## Project memory and the SSH worker in 30 seconds

[![An SSH session saves a decision, submits one sample check and retrieves the verified shortfall after reconnecting.](assets/how-it-works.svg)](assets/atomos.mp4)

[Watch or download the silent MP4](assets/atomos.mp4?raw=true) · [Read the steps](#what-you-can-do-today)

The video shows the SSH workflow. The sample export delivers 9 of 12 records. The worker verifies the shortfall, and a later session retrieves the receipt without repeating the check.

## What you can do today

| You want to… | Use | What comes back |
| --- | --- | --- |
| Resume a project | [`atomos-project`](docs/project-memory.md) | Selected decisions with reasons and sources, open work and a suggested next action. Works with the worker stopped. |
| Revise a private requirement | [Optional project drafts](docs/project-specifications.md) | The selected requirement, acceptance criterion and source, with an exact revision for the next edit. |
| Review an external edit | [OpenSpec interchange](docs/draft-interchange.md) | Compare a returned requirement with the original and current draft, resolve conflicts and confirm the exact change. |
| Resume a review in another chat | [Selected specification handoff](docs/specification-handoff.md) | Which requirements still need a decision, which reviews changed since selection and which selected items remain open. |
| See which work addresses a requirement | [Work links](docs/specification-work-links.md) | Which open items refer to the current version and which relationships need review. |
| Check an acceptance criterion | [Sample evidence](docs/criterion-evidence.md) | The worker confirmed nine of twelve records. The export missed its target and the failure was correctly flagged. |
| Review a requirement in chat | [Conversation review](docs/conversation-review.md) | Questions for missing details, a proposal, and an optional owner decision tied to the saved revision. |
| Check a result after disconnecting | [`atomos-workspace`](docs/ssh-workspace.md) | The verified result for the original task key. The only registered check reads a fixed sample report. |

For example, you decide to stage an export before release and leave a review of the export totals open. In a later authorized session, ask *Why did we choose staging, and what still needs attention?* The session can open the project, read the [handoff](docs/project-memory.md#session-handoff) and compare it with the full open list. A current handoff can omit work added later. Starting a chat alone retrieves nothing.

A work item records intent. Closing it records your decision. Neither operation runs a task. Submit the sample check separately and keep its task key. The supervised worker can finish after you disconnect. Query that key later to see the verified receipt without repeating the read. The export failed because only 9 of 12 records arrived. The check succeeded because it verified that shortfall.

**Picking up where you left off?** A saved briefing can be current even if new work was added later. Ask for a fresh open list as well. The [cross-session walkthrough](docs/integrated-qualification.md) shows how to check both and verify a result without running the task again.

## Work in a Git project

- **Inspect a project.** In a work-enabled workspace, choose **Project work**. Open a committed file to see its text, outline and task counts. **Queue OpenSpec layout check** reports missing artifacts. These operations use no model calls.
- **Connect a repository.** The [local catalog](docs/git-projects.md) creates a checkout and local Git origin or verifies an existing checkout. [Project history](docs/project-history.md) keeps the conversation searchable across clients. A branch or display-name change preserves the project ID.
- **Review a change.** Turn one message into a [private OpenSpec draft](docs/project-changes.md). Review the four proposed files before authorizing a local write. Checking the files does not run the proposed tasks.
- **Assign a task.** A separate [project worker](docs/project-execution.md) can publish and check an approved local change or verify catalog health after disconnect. A simulated outside request pauses only the affected task.
- **Implement an approved rule.** Choose **View change → Review implementation → Implement and test** on a [published number or text rule](docs/workspace-work.md#implement-a-rule). The worker runs your examples and five boundary cases. Come back to the conversation for the result and verify the files. No model or external service is involved.
- **Ask ChatGPT for a function.** Publish a requirement such as `numbers square the input` with matching examples. Choose **Review ChatGPT proposal** to see the exact prompt, destination and tests. **Send, test and apply** spends one live message. The worker checks the expression, runs the tests and adds a new package only on success. Ordinary chat cannot trigger an edit.
- **Change an existing function.** Publish a new change, select **Update existing function** and choose the package. Review the local edit or ChatGPT request once. The worker runs the saved regression cases and the new examples. A failure leaves both original files intact. On success, **Verify implementation** compares the installed function and expanded tests with the saved result.
- **Schedule a check.** In a disposable catalog, [choose a time and run count](docs/project-schedules.md). Leave the independent worker running, then return to inspect results or cancel remaining checks. A missed window stops the series for review.
- **Explore provider behavior.** [Replay a turn locally](docs/project-provider.md) or [compare offline adapters](docs/provider-feasibility.md). The catalog simulation works without the optional Node.js worker.

## Give your instance its own identity

With the optional [signed project read](docs/instance-interaction.md), you can tell which open-work keys came from a fresh request to the instance you enrolled. A saved briefing stays saved context. Recommendations remain assistant proposals. The adapter requires separate setup on Linux.

The [wordmark](assets/atomos.svg) and [symbol](assets/atomos-mark.svg) identify AtomOS. Your instance can have a completely different name, portrait, personality, color and frame. No product badge is required.

The optional [avatar framework](docs/instance-avatars.md) turns a private profile and a square PNG into a self-contained card you can open offline. The [signed-in workspace](docs/instance-avatars.md#workspace-icons) can display private instance and Codex icons alongside the Linux account picture. These change presentation only. Keep personal profiles, images and exported cards outside the repository.

## Try it offline

Use a prepared Linux checkout with Rust 1.95, a C compiler, pkg-config, SQLite development files with FTS5, Python 3 and locked dependencies already cached. Run as a regular user. These checks use temporary synthetic data.

```bash
cargo build --locked --offline --release -p atomos-tasks --features local-tools --bin atomos-project
ATOMOS_PROJECT_BIN="${CARGO_TARGET_DIR:-target}/release/atomos-project" python3 -I scripts/test-project.py
```

Try the [disposable project walkthrough](docs/project-memory.md#try-a-disposable-project) to save a decision and reopen it in another process. No service installation or credentials are needed.

For the worker, prepare the [frozen test references](docs/resource-budget.md#offline-checks) and run `bash scripts/test-local-tasks.sh`. The sample contains 9 of 12 expected records. The worker verifies that finding with one local read and zero model calls. It can also run the [reviewed procedure](docs/ssh-workspace.md#reusable-procedure) on an [opt-in schedule](docs/ssh-workspace.md#scheduled-checks), [prepare a question for review](docs/ssh-workspace.md#review-before-sharing) and [propose showing the missing count](docs/ssh-workspace.md#learning-from-a-verified-outcome). The owner decides whether to adopt the summary change. The original receipt stays intact.

## Specifications and interaction evidence

AtomOS uses [OpenSpec for engineering](docs/specifications.md). Developers can check public requirements against the existing [project](openspec/specs/project-continuity/spec.md), [draft](openspec/specs/project-specifications/spec.md), [review](openspec/specs/conversation-review/spec.md), [handoff](openspec/specs/specification-handoff/spec.md), [work link](openspec/specs/specification-work-links/spec.md), [evidence](openspec/specs/criterion-evidence/spec.md), [interchange](openspec/specs/draft-interchange/spec.md), [worker](openspec/specs/sample-workspace/spec.md), [instance](openspec/specs/instance-binding/spec.md) and [avatar](openspec/specs/instance-presentation/spec.md) behavior. The local memory commands and sample worker run without Node.js or an OpenSpec service. The optional SDK simulation needs Node.js and the locked SDK dependencies.

The [offline Rust experiment](docs/specifications.md#offline-draft-experiment) shows how a selected requirement can become a reviewable document. A valid specification grants no permission. With the optional [private draft command](docs/project-specifications.md), you can save one requirement and its acceptance criterion, return in another session and revise the exact version you read. You can also [recover a stopped project](docs/project-specifications.md#stopped-recovery) under its original root. In [a review conversation](docs/conversation-review.md#example-conversation), the assistant selects the relevant fields. AtomOS checks for gaps and records your explicit approval or rejection against the saved version. Neither decision starts a task. The [interaction guide](docs/instance-interaction.md) explains when a statement can be attributed to a host and when it comes from saved context or the assistant.

## Development and operations

- [Engineering guide](AGENTS.md) and [offline checks](docs/resource-budget.md#which-checks-run-when) cover testing and publication. Run affected checks locally. GitHub Actions is reserved for manual privileged deployment checks.
- [Storage lifecycle](docs/storage-lifecycle.md) covers private temporary jobs, stale reports and protection of persistent records.
- The [Linux operations guide](docs/linux-cli-deployment.md) covers supervision, backups and rollback. A merge leaves existing installations unchanged.
- [Security and authority](docs/threat-model.md) explains what may leave the host. A stored note or proposal grants no permission. Keep private records, credentials and deployment details out of public artifacts.
- The [maintenance CLI](docs/cli-session-contract.md), [offline fixtures](docs/inference-architecture.md) and [owner utility](docs/owner-auth.md) have separate permissions. For a separately approved plan check, the [official OpenAI SDK](docs/inference-architecture.md#openai-sdk-adapter) decodes the original stream, including supplemental metadata. AtomOS verifies the answer and usage independently and discards the extra fields. Optional [SDK diagnostics](docs/owner-auth.md#sdk-observation) distinguish what the SDK received from what AtomOS verified. They never send another request. The [end-to-end qualification](docs/owner-auth.md#end-to-end-qualification) previews a fixed arithmetic request offline after a matching diagnostic result. One fresh owner approval is required to send. The [browser review](docs/owner-auth.md#one-browser-message) has a separate one-use decision. [Project replay](docs/project-provider.md#pause-and-resume) stays offline.
