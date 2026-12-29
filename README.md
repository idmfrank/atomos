<h1><img src="assets/atomos.svg" width="320" alt="AtomOS"></h1>

**AtomOS is a self-hosted workspace where one owner can plan work in conversation, assign it to a Linux worker and review tested results in the workspace and in Git.** Each project has its own repository and a conversation that survives closing the browser. You describe the behavior you want. AtomOS keeps the plan, the decisions and the evidence of what actually ran.

[How it works](#how-it-works) · [Try it offline](#try-it-offline) · [Current scope](PROJECT_STATE.md) · [MVP review](docs/mvp-review.md) · [Roadmap](docs/agent-roadmap.md) · [Architecture](docs/architecture.md)

**GitHub projects.** [GitHub-first enrollment](docs/github-first-repositories.md) initializes new private repositories remotely and can record an existing project's private destination without moving local history. A separate [GitHub work queue](docs/github-work.md) lets an authorized assistant check a single file or propose a tested draft for a selected issue or PR. Each optional model request needs a separate owner decision.

**Private client preview.** Use an [authenticated assistant](docs/oauth-discovery.md) to check readiness and list a fixed selection or opt into [current and new projects](docs/renewable-discovery.md#automatically-include-new-projects) in one workspace. Owners can separately enable [project status and task progress](docs/renewable-discovery.md#read-project-progress) for the workspace. The [phone and renewal guide](docs/renewable-discovery.md) covers first sign-in, client-managed renewal and recovery. Verify the intended device with a sample before granting access. A separate [intake permission](docs/project-intake.md) lets an assistant create local Git projects and submit requests for planning. Optional [planning and approval permissions](docs/delegated-planning.md) let the assistant answer questions, save the reviewed task list and request two local checks. With [task controls](docs/task-controls.md), the assistant can inspect recorded outcomes and cancel eligible requests or queued checks. For eligible JSON computations, [budgeted delegation](docs/delegation.md) supports a single preauthorized task or a separately granted [mobile budget](docs/delegation.md#mobile-budget) with a hard project limit and an exact review per request. Publication remains separate.

[![Illustrated walkthrough of a scoring rule, from a project conversation through plan review and testing to a Git branch.](assets/how-it-works.svg)](assets/atomos.mp4)

[Watch the 30-second walkthrough](assets/atomos.mp4?raw=true) · [Read the example](#how-it-works)

In a new local project, try “Build an offline browser collection of cards with title, shelf and notes fields. Add, edit and remove cards. Filter by shelf and search all fields. Save locally and reopen in the same browser.” Review the fields and choose **Build locally**. The worker checks a [standalone card app](docs/project-workspace.md#offline-card-collections) and saves it on a private branch without calling a model. Choose **Open app** in the conversation to try it with temporary cards. **Download offline app** saves the standalone file. Open the download and choose **Save to new file**. Keep the app and JSON data file together. Next time, start the app and choose **Open data file**. If direct saving is unavailable, download a fresh copy of the data after editing.

If cards disappear on reopening, report it with **Request changes**. For supported reports on older builds, [**Repair and test**](docs/project-workspace.md#repair-a-collection) checks a private revision while you are away. If a browser database repair failed, the worker can test a separate file using the latest feedback and the earlier report. Keep the originals and test reopening the data in your own browser before accepting.

For small computations, the optional [program workflow](docs/project-workspace.md#command-line-programs) can turn one clear request or a saved plan into Python source, tests and a private branch. The worker keeps testing after you close the browser. It can fix simple comparison errors locally. When local edits cannot resolve a repeatable mismatch, **Review correction** lets you inspect one optional Codex request. Choose **Tested files** to inspect the result. For a follow-up, describe the change in the conversation and choose **Revise program**. Each successful revision keeps the previous version and reruns its examples. See the [remaining MVP work](docs/mvp-review.md#remaining-work-for-the-project-builder-mvp) for limits on broader applications. The [optional private issue inbox](docs/issue-inbox.md) accepts project and task requests for local review and can return fixed status comments. With [project discovery](docs/issue-inbox.md#choose-a-project-remotely) enabled separately, a remote requester can ask which project you mean without opening the workspace. Accepted task requests appear in the task panel as **Ready to plan**. Operators can [close verified requests automatically](docs/issue-inbox.md#when-an-issue-closes).

For an existing project, assign [local tasks](docs/project-workspace.md#local-project-tasks) to inspect files, review requirements or prepare a private README. The background worker checks supported results against the original request and Git files. Each task shows its evidence. A documented limitation is displayed separately from passing checks. Choose **Run and publish README** on a linked project to [deliver the verified file](docs/github-publication.md#verified-readme-delivery) on a new GitHub branch. The conversation links to the file after the publisher reads it back. With [automatic merging](docs/github-publication.md#automatic-merging) enabled for the project, AtomOS also updates the default branch when the tested change still fits exactly. After verification, [new work can continue](docs/github-publication.md#continuing-from-a-verified-merge) from the merged files. Open GitHub in the project to see the saved commit. If another change moves the branch, review the difference before publishing.

**[GitHub-first workspaces](docs/github-first-repositories.md)** create each new project privately on GitHub. Confirm the owner and repository name, then wait for a verified main branch. The workspace stores metadata and can check the initial README in a disposable copy after review. It never substitutes a local project when GitHub is unavailable.

**Existing local projects and standalone installations** can continue without GitHub. Planning, implementation, tests and preview can continue before you link a repository. Linking later shares nothing by itself. New result branches include a [project README](docs/git-projects.md#project-documentation) with requirements and check links. A reviewed interface screenshot can accompany a checked preview.

The silent illustration uses a fictional project and an already connected repository. The browser workspace is an opt-in build under development. Supported number and text rules can go all the way to a tested branch. Broader features can be planned and reviewed, but the worker cannot yet build an arbitrary application.

If a Codex project task ends without confirmed usage, AtomOS keeps the full reservation. The owner can [acknowledge that uncertainty](docs/offline-executor.md#unknown-project-usage) before reviewing a new task. The interrupted task stays closed.

An administrator can optionally [configure server vault unlock](docs/server-vault.md) for a private workspace. After sign-in, use the saved credential or switch to manual entry. Each new plan or chat still needs its own review.

For a broader request, an owner-started [Codex planner](docs/workspace-work.md#assisted-planning) can pick up saved requests even after a status check. With the browser planner configured, choose **Review planning** in the conversation to see the exact outgoing text and review one request without a terminal. Live chat stays off. When a proposal arrives, answer one question at a time in the conversation. Review the assumptions, your answers, and the checks for each task. **Save tasks** keeps them in the project without another model request or a code change. For a matching expense tracker plan, [review a local build](docs/workspace-work.md#build-a-local-expense-tracker) and assign the five tasks together. The worker assembles a browser app from reviewed components, runs its tests and records a local branch in the conversation. This path uses no inference and leaves publication and hosting off.

Open **Tasks** beside the conversation to see what is running or waiting. Expand a planned step to see its prerequisites and how to check it. A build can cover several steps. Its result appears separately so you can still check the requested behavior.

A saved plan can also ask for [written work](docs/workspace-work.md#written-deliverables), such as a design and a keyboard guide. Review the scope, queue the documents and approve one draft separately. AtomOS checks the format and commits each document alongside its acceptance criteria on a local branch. Review the writing there.

When a tested browser app is ready, choose **Open app** in the conversation. **Tested files** opens read-only files from the same commit, even when the default branch is empty. Expand **What to test** to see the checks for each task. For an eligible linked project, **Accept and publish** queues that exact build on a new branch in the displayed private repository. Close the browser if you like. The conversation shows a [verified commit link](docs/github-publication.md#accepted-applications) once the publisher confirms delivery. **Accept this build** saves a local decision only. **Request changes** keeps feedback in the project. Closing the preview leaves the decision open. Moving a linked project to Trash stops publication. Restoring it brings back the files and conversation. [Reconnect GitHub](docs/github-publication.md#trash-and-restore) before assigning new work for publication. [How private previews work](docs/workspace-work.md#private-browser-review).

When the local build cannot cover a saved plan, [review an assisted build](docs/workspace-work.md#assisted-application-builds). For example, an inventory app can list packages, calculate their total weight and print a pick list. Codex can suggest a design after one separate review. The worker builds and tests it locally. Open the branch and check the actual behavior against the plan before publishing.

## How it works

Open a project to see its status and what it needs from you. Ask “What’s running?” or “What do you need from me?” in the same conversation. These local checks show current work, saved task counts and whether a GitHub repository is linked. They leave the task history intact. Optional sharing is under **ChatGPT access**.

Imagine a game needs a new scoring rule. In a work-enabled project, leave live chat off and type in the conversation. Press Enter to send locally.

> **You** · Build a score calculator.
>
> **Local planner** · What should start the first behavior? Describe a user action or event, or give one complete rule.
>
> **You** · Double the input, then add one.

1. **Check the plan.** The planner suggests a whole-number rule with examples. For inputs -10, 0 and 10 the results should be -19, 1 and 21. Disagree with a result? Correct the examples or refine the request before saving.
2. **Save the plan.** Choose **Save plan** and read the behavior and tests in the conversation. Choose **Approve plan** to prepare it in the project. You can reopen it from **View plan**.
3. **Start work.** When the plan is ready, choose **Review work**. Check whether the branch stays local or goes to the linked GitHub repository. Choose **Start work** once. You can close the browser.
4. **Check the result.** Return to the project. The conversation shows the tests and commit. For a linked project, follow the verified GitHub link to inspect the changes. The publisher leaves the default branch alone.

For a broader goal, try “Build a reading tracker”. Answer what happens and what you want to see. For example, when a reader finishes a book, show the updated count. The planner can describe and save this behavior. Saving this behavior leaves the project unchanged until you assign work. Use **New request** to switch topics or **Options → Continue here** to revisit a message.

[Planning guide](docs/workspace-work.md#plan-a-task) · [Supported rules and regression checks](docs/workspace-work.md#implement-a-rule) · [Publication policy](docs/github-publication.md)

## What runs where

| Component | Responsibility |
| --- | --- |
| [Browser workspace](docs/project-workspace.md) | Sign in with the configured Linux account, switch projects, follow the activity log, inspect committed files and review changes. The browser remembers your last project. Check local dates in the conversation, task panel and sidebar. Work-enabled installations support Trash and Restore, including the original project when another remains. |
| [Local planner and worker](docs/workspace-work.md) | Ask for missing details, suggest a plan, test supported rules and commit on a separate branch. Supported updates to existing functions include regression checks and rollback. |
| [Codex](docs/offline-executor.md#one-project-task) | An eligible transformation beyond the local compiler can wait for a separately authorized proposal. The worker checks the response against the approved rule and examples. A model reply alone is unverified. |
| [Optional ChatGPT session](docs/offline-chat.md#browser-session-controls) | Review and start a bounded session before sending. A send can include up to two recent live exchanges. ChatGPT has no direct tool access. Stopping the session is separate from closing the tab. |
| [GitHub publisher](docs/github-publication.md) | Select GitHub under the project name to see setup guidance or confirm a repository prepared by the administrator through a private GitHub App. The isolated publisher checks the binding, base and tested commit before creating a task branch. Publication starts disabled. |

**Planning starts locally.** A project can have a conversation without a running model. Saving a note, reviewing a draft or starting the workspace does not send a prompt. A provider limit or uncertain receipt is a reason to check the saved state before proceeding. General unattended resumption after a usage limit is still a [release goal](docs/workspace-release.md).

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
