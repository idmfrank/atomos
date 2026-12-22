<h1><img src="assets/atomos.svg" width="320" alt="AtomOS"></h1>

**AtomOS is a self-hosted workspace where one owner can plan work in conversation, assign it to a Linux worker and review the results in Git.** Each project has its own repository and a conversation that survives closing the browser. You describe the behavior you want. AtomOS keeps the plan, the decisions and the evidence of what actually ran.

[How it works](#how-it-works) · [Try it offline](#try-it-offline) · [Current scope](PROJECT_STATE.md) · [Roadmap](docs/agent-roadmap.md) · [Architecture](docs/architecture.md)

[![Illustrated walkthrough of a scoring rule, from a project conversation through OpenSpec review and testing to a Git branch.](assets/how-it-works.svg)](assets/atomos.mp4)

[Watch the 30-second walkthrough](assets/atomos.mp4?raw=true) · [Read the example](#how-it-works)

The silent illustration uses a fictional project and an already connected repository. The browser workspace is an opt-in build under development. Supported number and text rules can go all the way to a tested branch. Broader features can be planned and reviewed, but the worker cannot yet build an arbitrary application.

## How it works

Imagine a game needs a new scoring rule. In a work-enabled project, leave live chat off and choose **Plan a task**.

> **You** · Build a score calculator.
>
> **Local planner** · What should start the first behavior? Describe a user action or event, or give one complete rule.
>
> **You** · Double the input, then add one.

1. **Check the plan.** The planner suggests a whole-number rule with examples. For inputs -10, 0 and 10 the results should be -19, 1 and 21. Disagree with a result? Correct the examples or refine the request before saving.
2. **Review the specification.** Choose **Save draft**, then **Review files**. Check the proposal, design, tasks and specification under `openspec/changes/`. **Approve and queue** requests creation and verification of those local files. Implementation is a separate decision.
3. **Assign the work.** Once the files are verified, reopen the change and choose **Implement and commit**. Check the target repository and choose **Assign task**. For this rule, the worker can generate a Python function and test it locally without a model. The job continues if you close the tab.
4. **Return to the conversation.** Check the test outcome and branch commit. If a publisher was already enabled for this project, it can publish the verified task branch and show a GitHub link. Review the diff there. The publisher does not merge into the default branch.

For a broader goal, try “Build a reading tracker”. Answer the questions about a trigger and a visible result. For example, when a reader finishes a book, show the updated count. Use **Plan from message** on a saved answer to resume, or on the original goal to plan a second behavior. Each answer is a separate owner note that can repeat earlier context. Each behavior has its own draft and implementation and test tasks.

[Planning guide](docs/workspace-work.md#plan-a-task) · [Supported rules and regression checks](docs/workspace-work.md#implement-a-rule) · [Publication policy](docs/github-publication.md)

## What runs where

| Component | Responsibility |
| --- | --- |
| [Browser workspace](docs/project-workspace.md) | Sign in with the configured Linux account, switch projects, follow the activity log, inspect committed files and review changes. The browser remembers your last project. Work-enabled installations support Trash and Restore. |
| [Local planner and worker](docs/workspace-work.md) | Ask for missing details, render an OpenSpec draft, test supported rules and commit on a separate branch. Supported updates to existing functions include regression checks and rollback. |
| [Codex](docs/offline-executor.md#one-project-task) | An eligible transformation beyond the local compiler can wait for a separately authorized proposal. The worker checks the response against the approved rule and examples. A model reply alone is unverified. |
| [Optional ChatGPT session](docs/offline-chat.md#browser-session-controls) | Review and start a bounded session before sending. A send can include up to two recent live exchanges. ChatGPT has no direct tool access. Stopping the session is separate from closing the tab. |
| [GitHub publisher](docs/github-publication.md) | An operator connects a selected repository through a private GitHub App. The isolated publisher checks the binding, base and tested commit before creating a task branch. Publication starts disabled. |

**Planning stays local.** A project can have a conversation without a running model. Saving a note, reviewing a draft or starting the workspace does not send a prompt. A provider limit or uncertain receipt is a reason to check the saved state before proceeding. General unattended resumption after a usage limit is still a [release goal](docs/workspace-release.md).

The [instance avatar](docs/instance-avatars.md) is separate from the AtomOS logo. The signed-in workspace can distinguish the owner, the local instance and Codex with private images and visible labels. Keep personal profiles and exported artwork outside the repository.

## Try it offline

- **Explore the interface** with the [illustrative prototype](prototype/README.md). It uses fictional data, resets on reload and covers only part of the workspace.
- **Test the browser logic** with `node scripts/test-workspace-ui.mjs`. It uses in-memory responses. The [workspace integration checks](docs/resource-budget.md#workspace-work-checks) exercise the catalog, disposable HTTPS service and simulated model replies.
- **Try local project memory** using the commands below. This path needs no browser, provider account or installed service.

Use a prepared Linux checkout with Rust 1.95, a C compiler, pkg-config, SQLite development files with FTS5, Python 3 and cached locked dependencies. Run as a regular user.

```bash
cargo build --locked --offline --release -p atomos-tasks --features local-tools --bin atomos-project
ATOMOS_PROJECT_BIN="${CARGO_TARGET_DIR:-target}/release/atomos-project" python3 -I scripts/test-project.py
```

Follow the [disposable project walkthrough](docs/project-memory.md#try-a-disposable-project) to save a decision and reopen it later. The separate [SSH sample worker](docs/ssh-workspace.md) demonstrates disconnect and recovery with a fixed report. These commands do not provision the browser workspace.

## Installation and review

A source checkout or merge does not install the service. Begin with the [workspace prerequisites](docs/project-workspace.md), [Linux operations and recovery](docs/linux-cli-deployment.md) and [workspace qualification checks](docs/workspace-qualification.md). Keep the catalog, credentials, account history and backups private. Review the generated files for sensitive data before approving work in a connected project.

| For | Read |
| --- | --- |
| Planning and requirements | [Engineering with OpenSpec](docs/specifications.md), [private project drafts](docs/project-specifications.md), [review decisions](docs/conversation-review.md) |
| Service operators | [Storage lifecycle](docs/storage-lifecycle.md), [access boundaries](docs/threat-model.md), [account controls](docs/owner-auth.md) |
| Contributors | [Engineering guide](AGENTS.md), [offline tests](docs/resource-budget.md#which-checks-run-when), [release criteria](docs/mvp-contract.md) |

Run affected checks locally with disposable data. GitHub Actions is reserved for manual privileged deployment checks. Keep installation details, credentials, private examples and operational logs out of public changes.
