//! Local-only identity checks for conventional Git worktrees and bare origins.
use super::{check, Result};
use atomos_tools::{check_local_filesystem, digest};
use std::{
    fs::{self, File},
    io::Read,
    os::unix::fs::MetadataExt,
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant, UNIX_EPOCH},
};

pub fn directory(path: &Path) -> Result<String> {
    check(path.is_absolute() && path.as_os_str().len() <= 1024)?;
    check_local_filesystem(path)?;
    // Reject aliases before following links, including in parent components.
    let mut cursor = std::path::PathBuf::new();
    for part in path.components() {
        check(matches!(
            part,
            std::path::Component::RootDir | std::path::Component::Normal(_)
        ))?;
        cursor.push(part);
        check(cursor.symlink_metadata()?.is_dir())?;
    }
    check(cursor.as_os_str() == path.as_os_str())?;
    let m = path.symlink_metadata()?;
    check(m.is_dir() && m.uid() == rustix::process::geteuid().as_raw() && m.mode() & 0o022 == 0)?;
    let born = m.created()?.duration_since(UNIX_EPOCH)?.as_nanos();
    Ok(format!("{}:{}:{born}", m.dev(), m.ino()))
}

fn text(path: &Path) -> Result<String> {
    let m = path.symlink_metadata()?;
    check(
        m.is_file()
            && m.nlink() == 1
            && m.uid() == rustix::process::geteuid().as_raw()
            && m.mode() & 0o022 == 0
            && m.len() <= 4096,
    )?;
    let mut s = String::new();
    File::open(path)?.take(4097).read_to_string(&mut s)?;
    check(s.len() <= 4096 && !s.contains('\0'))?;
    Ok(s)
}

// No client-supplied options, ambient config, transport, credential prompts or hooks.
fn git(root: &Path, args: &[&str]) -> Result<()> {
    git_output(root, args, false).map(|_| ())
}

fn git_output(root: &Path, args: &[&str], capture: bool) -> Result<String> {
    output(root, args, capture.then_some(1024))
}

// Drain as we go. Waiting for exit first deadlocks on trees larger than a pipe.
pub(super) fn output(root: &Path, args: &[&str], limit: Option<usize>) -> Result<String> {
    Ok(String::from_utf8(output_bytes(root, args, limit)?)?)
}

pub(super) fn output_bytes(root: &Path, args: &[&str], limit: Option<usize>) -> Result<Vec<u8>> {
    use rustix::fs::{fcntl_setfl, OFlags};
    let mut child = Command::new("/usr/bin/git")
        .env_clear()
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_ALLOW_PROTOCOL", "")
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_CEILING_DIRECTORIES", root.parent().ok_or("root")?)
        .current_dir(root)
        .args([
            "--no-pager",
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "core.fsmonitor=false",
        ])
        .args(args)
        .stdin(Stdio::null())
        .stdout(if limit.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stderr(Stdio::null())
        .spawn()?;
    let deadline = Instant::now() + Duration::from_secs(2);
    let mut read = || -> Result<Vec<u8>> {
        let mut bytes = Vec::new();
        let mut buf = [0u8; 8192];
        if let Some(mut pipe) = child.stdout.take() {
            fcntl_setfl(&pipe, OFlags::NONBLOCK)?;
            loop {
                check(Instant::now() < deadline)?;
                match pipe.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        check(bytes.len() + n <= limit.unwrap_or(0))?;
                        bytes.extend_from_slice(&buf[..n]);
                    }
                    Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(2))
                    }
                    Err(err) => return Err(err.into()),
                }
            }
        }
        while Instant::now() < deadline {
            if let Some(status) = child.try_wait()? {
                check(status.success())?;
                return Ok(bytes);
            }
            std::thread::sleep(Duration::from_millis(3));
        }
        Err("git timeout".into())
    };
    let result = read();
    if result.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    result
}

// Deliberately small, literal subset. Never resolve includes, URL rewrites,
// alternate push targets or credential settings from imported repositories.
pub fn local_url(value: &str) -> Result<()> {
    check(
        value.len() <= 1024
            && value.starts_with('/')
            && value
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"/._-".contains(&c)),
    )
}

fn config(dir: &Path, bare: bool) -> Result<Option<String>> {
    let raw = text(&dir.join("config"))?;
    let mut section = "";
    let mut url = None;
    let mut seen = std::collections::HashSet::new();
    for line in raw.lines().map(str::trim).filter(|s| !s.is_empty()) {
        if line == "[core]" || (!bare && line == "[remote \"origin\"]") {
            section = line;
            continue;
        }
        let (key, val) = line.split_once('=').ok_or("config")?;
        let (key, val) = (key.trim(), val.trim());
        check(seen.insert((section, key)))?;
        match (section, key, val) {
            ("[core]", "repositoryformatversion", "0")
            | ("[core]", "filemode" | "logallrefupdates", "true" | "false") => (),
            ("[core]", "bare", value) => check(value == if bare { "true" } else { "false" })?,
            ("[remote \"origin\"]", "url", value) => {
                local_url(value)?;
                url = Some(value.to_owned());
            }
            ("[remote \"origin\"]", "fetch", "+refs/heads/*:refs/remotes/origin/*") => (),
            _ => return Err("unsupported configuration".into()),
        }
    }
    check(
        seen.contains(&("[core]", "bare")) && seen.contains(&("[core]", "repositoryformatversion")),
    )?;
    check(!raw.contains("[remote") || url.is_some())?;
    Ok(url)
}

fn absent(path: &Path) -> Result<()> {
    check(matches!(path.symlink_metadata(), Err(e) if e.kind() == std::io::ErrorKind::NotFound))
}

fn inspect(path: &Path, bare: bool, expected: Option<&str>) -> Result<Vec<String>> {
    let mut ids = vec![directory(path)?];
    if bare {
        absent(&path.join(".git"))?;
    }
    let dir = if bare {
        path.to_path_buf()
    } else {
        path.join(".git")
    };
    for part in [&dir, &dir.join("objects"), &dir.join("refs")] {
        ids.push(directory(part)?);
    }
    for name in ["objects/info", "objects/pack", "refs/heads", "refs/tags"] {
        directory(&dir.join(name))?;
    }
    let branches = dir.join("branches");
    if branches.symlink_metadata().is_ok() {
        directory(&branches)?;
        check(empty(&branches)?)?;
    }
    for name in [
        "commondir",
        "gitdir",
        "config.worktree",
        "remotes",
        "objects/info/alternates",
        "objects/info/http-alternates",
    ] {
        absent(&dir.join(name))?;
    }
    check(config(&dir, bare)?.as_deref() == expected)?;
    let head = text(&dir.join("HEAD"))?;
    let reference = head.trim_end_matches('\n');
    if let Some(branch) = reference.strip_prefix("ref: refs/heads/") {
        check(!branch.starts_with('-') && branch.len() <= 255)?;
        git(path, &["check-ref-format", &format!("refs/heads/{branch}")])?;
    } else {
        check(reference.len() == 40 && reference.bytes().all(|b| b.is_ascii_hexdigit()))?;
    }
    git(path, &["rev-parse", "--absolute-git-dir"])?;
    Ok(ids)
}

pub fn verify(root: &Path, origin: Option<&str>) -> Result<String> {
    let mut ids = inspect(root, false, origin)?;
    if let Some(bare) = origin {
        let path = Path::new(bare);
        check(!path.starts_with(root) && !root.starts_with(path))?;
        ids.extend(inspect(path, true, None)?);
    }
    Ok(digest(ids.join("|").as_bytes()))
}

pub fn stage_pin(root: &Path, bare: &Path) -> Result<String> {
    Ok(digest(
        [
            directory(root)?,
            directory(&root.join(".git"))?,
            directory(bare)?,
        ]
        .join("|")
        .as_bytes(),
    ))
}

fn empty(path: &Path) -> Result<bool> {
    Ok(fs::read_dir(path)?.next().transpose()?.is_none())
}

// Only for the private, preallocated directories of a pending request.
// Reuse verified stages. Never reinitialize a nonempty Git directory.
fn sync_git(dir: &Path) -> Result<()> {
    for item in [
        "HEAD",
        "config",
        "objects/info",
        "objects/pack",
        "objects",
        "refs/heads",
        "refs/tags",
        "refs",
        "",
    ] {
        File::open(dir.join(item))?.sync_all()?;
    }
    Ok(())
}

fn origin_pin(bare: &Path) -> Result<String> {
    Ok(digest(inspect(bare, true, None)?.join("|").as_bytes()))
}

pub fn prepare_origin(root: &Path, bare: &Path, pin: &str) -> Result<String> {
    check(stage_pin(root, bare)? == pin)?;
    if empty(bare)? {
        git(
            bare,
            &[
                "init",
                "--quiet",
                "--bare",
                "--template=",
                "--initial-branch=main",
            ],
        )?;
    }
    let observed = origin_pin(bare)?;
    sync_git(bare)?;
    Ok(observed)
}

pub fn provision(root: &Path, bare: &Path, pin: &str, expected: &str) -> Result<String> {
    check(stage_pin(root, bare)? == pin && origin_pin(bare)? == expected)?;
    let url = bare.to_str().ok_or("path")?;
    let dot = root.join(".git");
    if empty(&dot)? {
        git(
            root,
            &["init", "--quiet", "--template=", "--initial-branch=main"],
        )?;
    }
    if config(&dot, false)?.is_none() {
        inspect(root, false, None)?;
        git(root, &["remote", "add", "origin", url])?;
    }
    check(stage_pin(root, bare)? == pin)?;
    let binding = verify(root, Some(url))?;
    check(origin_pin(bare)? == expected)?;
    sync_git(&dot)?;
    File::open(root)?.sync_all()?;
    Ok(binding)
}

#[cfg(feature = "project-changes")]
pub(super) fn base(root: &Path) -> Result<(String, String)> {
    let reference = text(&root.join(".git/HEAD"))?;
    #[cfg(feature = "workspace-work")]
    if reference == "ref: refs/heads/main\n" && pristine(root)? {
        return Ok((reference.trim_end().into(), "unborn".into()));
    }
    let sha = git_output(
        root,
        &[
            "--no-replace-objects",
            "rev-parse",
            "--verify",
            "HEAD^{commit}",
        ],
        true,
    )?;
    let sha = sha.trim_end();
    check(sha.len() == 40 && sha.bytes().all(|c| c.is_ascii_hexdigit()))?;
    Ok((reference.trim_end().to_owned(), sha.to_owned()))
}

// The initial branch may coexist with detached task results. Never treat
// another user branch, tag, ordinary history or index as an empty base.
#[cfg(feature = "workspace-work")]
fn pristine(root: &Path) -> Result<bool> {
    let dot = root.join(".git");
    for name in ["index", "packed-refs", "logs", "refs/heads/main"] {
        match dot.join(name).symlink_metadata() {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Ok(_) => return Ok(false),
            Err(e) => return Err(e.into()),
        }
    }
    let mut count = 0;
    for item in fs::read_dir(dot.join("refs/heads"))? {
        let p = item?.path();
        let name = p.file_name().and_then(|n| n.to_str()).ok_or("ref")?;
        let hex = |s: &str, n: usize| s.len() == n && s.bytes().all(|b| b.is_ascii_hexdigit());
        if !name.strip_prefix("atomos-").is_some_and(|s| hex(s, 64))
            || !hex(text(&p)?.trim_end(), 40)
        {
            return Ok(false);
        }
        count += 1;
        check(count <= 128)?;
    }
    Ok(empty(&dot.join("refs/tags"))?
        && output(
            root,
            &[
                "--no-replace-objects",
                "for-each-ref",
                "--format=%(refname) %(objectname)%(symref)",
            ],
            Some(32768),
        )?
        .lines()
        .all(|line| {
            let Some((name, value)) = line.split_once(' ') else {
                return false;
            };
            value.len() == 40
                && value.bytes().all(|c| c.is_ascii_hexdigit())
                && (name.starts_with("refs/heads/atomos-")
                    || name.strip_prefix("refs/atomos/bases/") == Some(value))
        }))
}

#[cfg(feature = "project-changes")]
pub(super) fn untracked(root: &Path, change: &str, capability: &str) -> Result<()> {
    #[cfg(feature = "workspace-work")]
    if base(root)?.1 == "unborn" {
        return Ok(());
    }
    for args in [
        &[
            "--no-replace-objects",
            "ls-tree",
            "-z",
            "HEAD",
            "--",
            change,
            capability,
        ][..],
        &["ls-files", "--stage", "-z", "--", change, capability][..],
    ] {
        check(git_output(root, args, true)?.is_empty())?;
    }
    Ok(())
}
