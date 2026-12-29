# Git-bound workspace projects

[Hosted catalogs](github-first-repositories.md) use remote metadata and a separate provisioner for new projects. The local creation and binding instructions below apply only to standalone catalogs.

The optional [catalog command](../crates/atomos-tasks/src/bin/atomos-projects.rs) creates a new local Git project or registers a verified checkout. A name or branch can change without changing the project ID. A missing repository, replaced directory or different origin blocks opening. No Git network request, scheduled job, browser operation or inference is part of this command.

Use [atomos-project](project-memory.md) for existing curated records. No old project is scanned, imported or implicitly bound. Every published project starts with one creation event. Explicitly [enable local conversation](project-history.md) to add owner messages and navigate that history. An upgraded catalog requires its matching recovery file. The optional [change feature](project-changes.md) needs an existing Git commit before review and a separate decision before creating any engineering files.

## Project documentation

Every newly provisioned project starts with a private `README.md` beside `checkout/` and `origin.git/`. This overview identifies the project and explains local work and OpenSpec before a requirement exists. The checkout stays clean. Existing externally bound repositories keep their own files. For an older, active, managed workspace project the catalog owner can run `atomos-projects --project-readme ANCHOR PROJECT` in the private catalog after checking a backup. Use the workspace-work build. This fills a missing overview only. It refuses an unrelated file, symlink, foreign project or project in Trash.

Open `README.md` at the root of the generated result branch for the actual description and links. The worker derives these from the same approved rule or task specifications as the result. Rule branches link the proposal, design, tasks, scenario, implementation and tests. Application branches point to usage, checks and requirements. Writing branches link the numbered documents. A [checked preview](workspace-work.md#checked-local-previews) can also include a reviewed interface screenshot. A tracked root README takes precedence. Review any owner-maintained documentation separately.

The project label and the private overview never supply publication bytes. The worker leaves the checked-out branch, untracked files, staged files and earlier commits alone. A new GitHub link affects future decisions only. A local build can finish, be inspected and receive feedback without GitHub.

## Try a disposable project

Use the [offline prerequisites](resource-budget.md#git-project-checks). Run as the non-root owner. Choose a new private catalog directory on a trusted, supported local filesystem outside all repositories and other stores. Keep its path free of spaces and special characters. Use only disposable data until backup, migration and recovery are qualified.

```sh
cargo build --locked --offline -p atomos-tasks --features git-projects --bin atomos-projects
bin="$(realpath "${CARGO_TARGET_DIR:-target}/debug/atomos-projects")"
umask 077
catalog="$(mktemp -d)" || exit 1
cd "$catalog" || exit 1
printf '%s\n' '{"op":"init"}' | "$bin"
```

The command reads one JSON request from stdin through EOF. Keep a fresh random 16-byte key encoded as 32 lowercase hexadecimal digits for each new creation intent. Save the key and exact request privately before acting. Replace the placeholders below. Run each operation separately in the same catalog directory.

```json
{"op":"create","key":"<saved-key>","name":"Example project"}
```

A successful reply contains `state: verified`, the stable `id`, display `name`, current `revision` and `local_origin` flag. New projects have a checkout at `<id>/checkout` and a separate empty bare repository at `<id>/origin.git`. The initial branch is `main`. The catalog and initial history stay outside both. No commit, push or credential is created.

For an existing checkout, use a different key and supply the canonical absolute local path. If the checkout has an origin, explicitly name its exact bare directory too. Omit `origin` for a repository without remotes. Registration leaves the checkout unchanged.

```json
{"op":"bind","key":"<saved-key>","name":"Existing project","checkout":"<absolute-checkout>","origin":"<absolute-local-bare-origin>"}
```

| Request | Result |
| --- | --- |
| `{"op":"list"}` | An `unverified_index` of published IDs and names. Select by ID and always open before use. |
| `{"op":"open","id":"<id>"}` | Recheck the recorded checkout, Git metadata, expected origin and initial history event. |
| `{"op":"rename","id":"<id>","revision":1,"name":"New name"}` | Require a current binding and matching revision. Changes only the label and revision. |
| `{"op":"status","key":"<saved-key>"}` | Return `missing`, `pending` or a freshly verified project. Does not initialize Git or retry creation. |

## Interruption and recovery

The command locks the catalog directory for one invocation. For a new repository it commits intent before creating private directories. It records the directory identities before Git initialization, checkpoints the local bare origin and validates both repositories before publication. One SQLite transaction commits the verified binding and position-one `project_created` event. Existing repositories need no provisioning writes and register in one transaction.

After an error or lost acknowledgment, stop and query `status` with the original key. A verified result needs no retry. On a pending creation, review the private stage and retry only the identical request. Matching, fully initialized stages are verified and reused. A changed request with the same key is refused. A different key represents new work. Do not use it as a recovery shortcut.

Unexpected directories before the first identity checkpoint, incomplete Git metadata, missing pins or conflicting identities can require manual reconciliation. Leave unverified material in place. Never delete a stage by age, edit the catalog, rerun initialization over data, replace a repository by copying it back, or infer a new binding from the label. A refusal is not evidence that no write occurred. Rebinding and catalog relocation require separate review.

## Supported boundary

The [verifier](../crates/atomos-tasks/src/bin/atomos-projects/repository.rs) targets conventional, owner-controlled SHA-1 worktrees with a real `.git` directory. It checks canonical paths, ownership, permissions, filesystem, device, inode and creation time of the root, Git directory, objects and refs. It checks Git layout and HEAD syntax. These checks do not authenticate repository contents or commit authors. Trust the host, the selected directories and their ancestors. Exclude concurrent same-user changes. A future executor must recheck the actual target and policy at each effect.

Use a plain Git configuration with the default core keys and at most one literal local `origin` with the standard fetch mapping. Local origin paths use ASCII letters, digits, slash, period, underscore and hyphen. Includes, alternate push destinations, URL rewrites, linked worktrees, object alternates and extra configuration are outside the subset. Preserve the original settings if an existing checkout is unsupported. Hosted repository identity and remote provisioning require a future authenticated adapter. A verified local binding supplies no external grant.

Keep the catalog, private checkouts, origins, journals and pending stages together under the [storage policy](storage-lifecycle.md). The catalog must be mode `0700`, its database `0600`. The catalog cap does not bound repositories or future user data. See [limits and checks](resource-budget.md#git-project-checks).
