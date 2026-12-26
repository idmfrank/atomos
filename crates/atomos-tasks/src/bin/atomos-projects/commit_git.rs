//! Build only the approved blobs in a separate index. Never stage or check out user files.
use super::{check, repository, Result};
use std::{
    collections::BTreeMap,
    fs,
    io::{Read, Write},
    os::unix::fs::MetadataExt,
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

struct Git<'a> {
    repo: &'a Path,
    index: &'a Path,
    date: i64,
}

impl Git<'_> {
    fn run(&self, args: &[&str], input: &[u8]) -> Result<String> {
        let date = format!("@{} +0000", self.date);
        let mut child = Command::new("/usr/bin/git")
            .current_dir(self.repo)
            .env_clear()
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_NO_LAZY_FETCH", "1")
            .env("GIT_ALLOW_PROTOCOL", "")
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_INDEX_FILE", self.index)
            .env("GIT_AUTHOR_NAME", "AtomOS")
            .env("GIT_COMMITTER_NAME", "AtomOS")
            .env("GIT_AUTHOR_EMAIL", "worker@atomos.invalid")
            .env("GIT_COMMITTER_EMAIL", "worker@atomos.invalid")
            .env("GIT_AUTHOR_DATE", &date)
            .env("GIT_COMMITTER_DATE", date)
            .args([
                "--no-pager",
                "--no-replace-objects",
                "-c",
                "core.hooksPath=/dev/null",
                "-c",
                "core.fsmonitor=false",
                "-c",
                "core.logAllRefUpdates=false",
                "-c",
                "commit.gpgSign=false",
                "-c",
                "core.fsync=committed",
                "-c",
                "gc.auto=0",
            ])
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let result = (|| -> Result<String> {
            let end = Instant::now() + Duration::from_secs(4);
            let mut stdin = child.stdin.take().ok_or("stdin")?;
            if input.len() <= 4096 {
                stdin.write_all(input)?;
            } else {
                use rustix::fs::{fcntl_setfl, OFlags};
                check(
                    input.len() <= 65536
                        && args == ["hash-object", "-w", "--stdin", "--no-filters"],
                )?;
                fcntl_setfl(&stdin, OFlags::NONBLOCK)?;
                let mut rest = input;
                while !rest.is_empty() {
                    check(Instant::now() < end)?;
                    match stdin.write(rest) {
                        Ok(0) => return Err("short write".into()),
                        Ok(n) => rest = &rest[n..],
                        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                            std::thread::sleep(Duration::from_millis(2))
                        }
                        Err(e) => return Err(e.into()),
                    }
                }
            }
            drop(stdin);
            loop {
                if let Some(status) = child.try_wait()? {
                    check(status.success())?;
                    let mut text = String::new();
                    child
                        .stdout
                        .take()
                        .ok_or("stdout")?
                        .take(1025)
                        .read_to_string(&mut text)?;
                    check(text.len() <= 1024)?;
                    return Ok(text.trim_end().to_owned());
                }
                check(Instant::now() < end)?;
                std::thread::sleep(Duration::from_millis(5));
            }
        })();
        if result.is_err() {
            let _ = child.kill();
            let _ = child.wait();
        }
        result
    }
}

// Do not write through links, shared objects, or a linked worktree.
fn metadata(dir: &Path, depth: usize, left: &mut usize) -> Result<()> {
    check(depth < 18)?;
    repository::directory(dir)?;
    for item in fs::read_dir(dir)? {
        *left = left.checked_sub(1).ok_or("large repository")?;
        let p = item?.path();
        let m = p.symlink_metadata()?;
        if m.is_dir() {
            metadata(&p, depth + 1, left)?;
        } else {
            check(
                m.is_file()
                    && m.nlink() == 1
                    && m.uid() == rustix::process::geteuid().as_raw()
                    && m.mode() & 0o022 == 0,
            )?;
        }
    }
    Ok(())
}

pub(super) fn inspect(repo: &Path) -> Result<()> {
    let dot = repo.join(".git");
    metadata(&dot, 0, &mut 32768)?;
    for name in [
        "worktrees",
        "shallow",
        "info/grafts",
        "refs/replace",
        "index.lock",
        "HEAD.lock",
    ] {
        super::check(super::artifacts::missing(&dot.join(name))?)?;
    }
    Ok(())
}

pub(super) fn publish(
    repo: &Path,
    base: &(String, String),
    task: &str,
    date: i64,
    files: BTreeMap<String, String>,
) -> Result<String> {
    if base.0.starts_with("refs/atomos/bases/") {
        check(base.0 == format!("refs/atomos/bases/{}", base.1))?;
        // New work must never silently replace an inherited file.
        for path in files.keys() {
            check(!super::readme::present(repo, &base.1, path)?)?;
        }
        let head = repository::base(repo)?;
        return write_branch(repo, &head, task, date, files, Some((&base.0, &base.1)));
    }
    write_branch(repo, base, task, date, files, None)
}

// The original application lives on a checked task branch. Keep HEAD, the
// parent's branch and the working tree untouched. Verify both refs atomically.
pub(super) fn revise(
    repo: &Path,
    task: &str,
    date: i64,
    files: BTreeMap<String, String>,
    prior: &str,
    oid: &str,
) -> Result<String> {
    let head = repository::base(repo)?;
    check(head.1 == "unborn" && prior != task)?;
    write_branch(
        repo,
        &head,
        task,
        date,
        files,
        Some((&format!("refs/heads/atomos-{prior}"), oid)),
    )
}

fn write_branch(
    repo: &Path,
    head: &(String, String),
    task: &str,
    date: i64,
    mut files: BTreeMap<String, String>,
    revision: Option<(&str, &str)>,
) -> Result<String> {
    inspect(repo)?;
    let base = &revision.map_or_else(
        || head.clone(),
        |(prior, oid)| (format!("ref: {prior}"), oid.to_owned()),
    );
    let branch = format!("refs/heads/atomos-{task}");
    check(base.0 != format!("ref: {branch}") && repository::base(repo)? == *head)?;
    super::readme::add(repo, &base.1, None, &mut files)?;
    let stage = repo
        .parent()
        .ok_or("parent")?
        .join(format!("commit-{task}"));
    // Never reuse a staged index, including after a crash.
    if super::artifacts::missing(&stage)? {
        super::mkdir(&stage)?;
    }
    repository::directory(&stage)?;
    let index = stage.join("index");
    for name in ["index", "index.lock"] {
        let file = stage.join(name);
        if !super::artifacts::missing(&file)? {
            let m = file.symlink_metadata()?;
            check(m.is_file() && m.nlink() == 1 && m.uid() == rustix::process::geteuid().as_raw())?;
            fs::remove_file(file)?;
        }
    }
    let git = Git {
        repo,
        index: &index,
        date,
    };
    let unborn = base.1 == "unborn";
    let prepare = (|| -> Result<String> {
        git.run(
            &["read-tree", if unborn { "--empty" } else { &base.1 }],
            b"",
        )?;
        let expected = files
            .keys()
            .cloned()
            .collect::<std::collections::BTreeSet<_>>();
        for (path, bytes) in files {
            let raw = if path == "preview.png" {
                super::readme::png(&bytes)?
            } else {
                bytes.into_bytes()
            };
            let blob = git.run(&["hash-object", "-w", "--stdin", "--no-filters"], &raw)?;
            git.run(
                &[
                    "update-index",
                    "--add",
                    "--cacheinfo",
                    "100644",
                    &blob,
                    &path,
                ],
                b"",
            )?;
        }
        let tree = git.run(&["write-tree"], b"")?;
        // Compare the staged tree to the exact approved name set before any
        // ref update, including for a repository without a first commit.
        let changed = if unborn {
            git.run(&["ls-tree", "-r", "--name-only", &tree], b"")?
        } else {
            git.run(
                &[
                    "diff-tree",
                    "--no-ext-diff",
                    "--no-renames",
                    "-r",
                    "--name-only",
                    &base.1,
                    &tree,
                ],
                b"",
            )?
        };
        check(
            changed
                .lines()
                .map(str::to_owned)
                .collect::<std::collections::BTreeSet<_>>()
                == expected,
        )?;
        let mut args = vec!["commit-tree", tree.as_str()];
        if !unborn {
            args.extend(["-p", base.1.as_str()]);
        }
        git.run(
            &args,
            format!("Implement approved project task {task}\n").as_bytes(),
        )
    })();
    if index.exists() {
        fs::remove_file(&index)?;
    }
    fs::remove_dir(&stage)?;
    let commit = prepare?;
    check(commit.len() == 40 && commit.bytes().all(|b| b.is_ascii_hexdigit()))?;
    // Identical bytes, parent, message and assignment time give the same object
    // after a crash between creating the branch and recording its receipt.
    let existing = git.run(
        &["for-each-ref", "--format=%(objectname)%(symref)", &branch],
        b"",
    )?;
    if existing.is_empty() {
        check(repository::base(repo)? == *head)?;
        let parent = if head.1 == "unborn" {
            "0000000000000000000000000000000000000000"
        } else {
            &head.1
        };
        let verify = revision.map_or_else(String::new, |(prior, oid)| {
            format!("option no-deref\nverify {prior} {oid}\n")
        });
        let tx=format!("start\nverify HEAD {parent}\n{verify}option no-deref\ncreate {branch} {commit}\nprepare\ncommit\n");
        git.run(&["update-ref", "--stdin"], tx.as_bytes())?;
    } else {
        check(existing == commit)?;
    }
    check(git.run(&["show-ref", "--verify", "--hash", &branch], b"")? == commit)?;
    Ok(commit)
}

// Private uncommitted tree. Preserve HEAD, every ref, the owner's index and
// any untracked files. The catalog also retains the bytes independently of GC.
pub(super) fn guide_tree(repo: &Path, base: &str, task: &str, doc: &str) -> Result<String> {
    inspect(repo)?;
    check(task.len() == 64 && task.bytes().all(|b| b.is_ascii_hexdigit()) && doc.len() <= 12288)?;
    let stage = repo
        .parent()
        .ok_or("project")?
        .join(format!("guide-{task}"));
    super::mkdir(&stage)?;
    let index = stage.join("index");
    let git = Git {
        repo,
        index: &index,
        date: 0,
    };
    let result = (|| -> Result<String> {
        git.run(&["read-tree", base], b"")?;
        let blob = git.run(
            &["hash-object", "-w", "--stdin", "--no-filters"],
            doc.as_bytes(),
        )?;
        git.run(
            &[
                "update-index",
                "--add",
                "--cacheinfo",
                "100644",
                &blob,
                "README.md",
            ],
            b"",
        )?;
        let tree = git.run(&["write-tree"], b"")?;
        check(
            git.run(
                &[
                    "diff-tree",
                    "--no-ext-diff",
                    "--no-renames",
                    "-r",
                    "--name-only",
                    base,
                    &tree,
                ],
                b"",
            )? == "README.md",
        )?;
        check(
            repository::output(
                repo,
                &[
                    "--no-replace-objects",
                    "cat-file",
                    "blob",
                    &format!("{tree}:README.md"),
                ],
                Some(12288),
            )? == doc,
        )?;
        Ok(tree)
    })();
    if !super::artifacts::missing(&index)? {
        fs::remove_file(index)?;
    }
    fs::remove_dir(stage)?;
    result
}

// Commit the already verified private tree. Never stage the checkout, move
// HEAD, or replace an existing branch, including recovery after a crash.
pub(super) fn commit_guide(
    repo: &Path,
    task: &str,
    date: i64,
    base: &str,
    tree: &str,
) -> Result<String> {
    check(task.len() == 64 && task.bytes().all(|b| b.is_ascii_hexdigit()))?;
    inspect(repo)?;
    check(
        [base, tree]
            .iter()
            .all(|s| s.len() == 40 && s.bytes().all(|b| b.is_ascii_hexdigit())),
    )?;
    let index = repo.join(".git/index");
    let git = Git {
        repo,
        index: &index,
        date,
    };
    let branch = format!("refs/heads/atomos-{task}");
    let oid = git.run(
        &["commit-tree", tree, "-p", base],
        format!("Implement approved project task {task}\n").as_bytes(),
    )?;
    let head = repository::base(repo)?;
    check(head.0 != format!("ref: {branch}"))?;
    if git
        .run(
            &["for-each-ref", "--format=%(objectname)%(symref)", &branch],
            b"",
        )?
        .is_empty()
    {
        let parent = if head.1 == "unborn" {
            "0000000000000000000000000000000000000000"
        } else {
            &head.1
        };
        git.run(&["update-ref","--stdin"],format!("start\nverify HEAD {parent}\noption no-deref\ncreate {branch} {oid}\nprepare\ncommit\n").as_bytes())?;
    }
    check_guide(repo, task, date, base, tree, &oid)?;
    Ok(oid)
}

pub(super) fn check_guide(
    repo: &Path,
    task: &str,
    date: i64,
    base: &str,
    tree: &str,
    oid: &str,
) -> Result<()> {
    check(task.len() == 64 && task.bytes().all(|b| b.is_ascii_hexdigit()))?;
    check(oid.len() == 40 && oid.bytes().all(|b| b.is_ascii_hexdigit()))?;
    let branch = format!("refs/heads/atomos-{task}");
    let read = |args: &[&str]| repository::output(repo, args, Some(1024));
    check(
        read(&[
            "--no-replace-objects",
            "for-each-ref",
            "--format=%(refname) %(objectname)%(symref)",
            &branch,
        ])? == format!("{branch} {oid}\n"),
    )?;
    let author = format!("AtomOS <worker@atomos.invalid> {date} +0000");
    check(read(&["--no-replace-objects","cat-file","commit",oid])?==
        format!("tree {tree}\nparent {base}\nauthor {author}\ncommitter {author}\n\nImplement approved project task {task}\n"))
}

// A fast-forward already exists locally. For a hosting service merge,
// import just the exact commit object, never a remote pack or work tree.
pub(super) fn retain(
    repo: &Path,
    oid: &str,
    tip: &str,
    raw: Option<&str>,
    previous: Option<&str>,
    head: &str,
) -> Result<()> {
    check(
        [oid, tip]
            .iter()
            .all(|v| v.len() == 40 && v.bytes().all(|b| b.is_ascii_hexdigit())),
    )?;
    let index = repo.join(".git/index");
    let git = Git {
        repo,
        index: &index,
        date: 0,
    };
    let line = git.run(&["rev-list", "--parents", "-n1", oid], b"")?;
    let (child, parent) = line.split_once(' ').ok_or("parent")?;
    check(child == oid && parent.len() == 40 && parent.bytes().all(|c| c.is_ascii_hexdigit()))?;
    check(previous.map_or(head == "unborn" || head == parent, |v| v == parent))?;
    let tree = git.run(&["rev-parse", &format!("{oid}^{{tree}}")], b"")?;
    if oid != tip {
        let raw = raw.ok_or("missing merge")?;
        check(
            raw.len() <= 4096
                && !raw.contains('\0')
                && raw.starts_with(&format!(
                    "tree {tree}\nparent {parent}\nparent {oid}\nauthor "
                )),
        )?;
        check(git.run(&["hash-object", "-t", "commit", "--stdin"], raw.as_bytes())? == tip)?;
        check(
            git.run(
                &["hash-object", "-t", "commit", "-w", "--stdin"],
                raw.as_bytes(),
            )? == tip,
        )?;
        check(
            git.run(&["rev-list", "--parents", "-n1", tip], b"")?
                == format!("{tip} {parent} {oid}"),
        )?;
    } else {
        check(raw.is_none())?;
    }
    let reference = format!("refs/atomos/bases/{tip}");
    let found = git.run(
        &[
            "for-each-ref",
            "--format=%(refname) %(objectname)%(symref)",
            &reference,
        ],
        b"",
    )?;
    if found.is_empty() {
        git.run(
            &["update-ref", "--stdin"],
            format!("option no-deref\ncreate {reference} {tip}\n").as_bytes(),
        )?;
    } else {
        check(found == format!("{reference} {tip}"))?;
    }
    Ok(())
}
