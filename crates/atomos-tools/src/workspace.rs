use crate::{digest, Budget, Entry, Error, Output, Request, Result, MAX_FILE, POLICY};
use rustix::fs as f;
use std::{
    fs::File,
    io::{Read, Write},
    os::fd::{AsRawFd, OwnedFd},
    path::{Component, Path},
};

const RESOLVE: f::ResolveFlags = f::ResolveFlags::BENEATH
    .union(f::ResolveFlags::NO_SYMLINKS)
    .union(f::ResolveFlags::NO_MAGICLINKS)
    .union(f::ResolveFlags::NO_XDEV);
const MARKER: &str = ".atomos/policy";
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub bytes: u64,
    pub entries: usize,
    pub reserve_bytes: u64,
}
impl Limits {
    pub fn validate(self) -> Result<Self> {
        if !(65536..=33554432).contains(&self.bytes)
            || !(8..=512).contains(&self.entries)
            || !(65536..=1073741824).contains(&self.reserve_bytes)
        {
            return Err(Error::Invalid);
        }
        Ok(self)
    }
}
pub struct Workspace {
    pub(crate) root: OwnedFd,
    uid: u32,
    limits: Limits,
    nonce: String,
    mem: File,
    cpu: File,
}
impl Drop for Workspace {
    fn drop(&mut self) {
        // close-on-exec does not prevent a concurrent fork from temporarily
        // retaining this open-file description. Release our lease before close
        // so an inherited duplicate cannot outlive the owning operation.
        let _ = f::flock(&self.root, f::FlockOperation::Unlock);
    }
}
struct Usage {
    bytes: u64,
    entries: usize,
}
pub fn check_local_filesystem(path: &Path) -> Result<()> {
    let mut s = String::new();
    File::open("/proc/self/mountinfo")?
        .take(262145)
        .read_to_string(&mut s)?;
    if s.len() > 262144 {
        return Err(Error::Denied);
    }
    let mut selected = None;
    for line in s.lines() {
        let Some((left, right)) = line.split_once(" - ") else {
            return Err(Error::Denied);
        };
        let parts: Vec<_> = left.split(' ').collect();
        if parts.len() < 6 {
            return Err(Error::Denied);
        }
        let mut mount = parts[4].to_owned();
        for (from, to) in [
            ("\\040", " "),
            ("\\011", "\t"),
            ("\\012", "\n"),
            ("\\134", "\\"),
        ] {
            mount = mount.replace(from, to);
        }
        if path.starts_with(&mount)
            && selected
                .as_ref()
                .is_none_or(|(n, _): &(usize, String)| mount.len() > *n)
        {
            selected = Some((
                mount.len(),
                right
                    .split_ascii_whitespace()
                    .next()
                    .ok_or(Error::Denied)?
                    .to_owned(),
            ));
        }
    }
    match selected.map(|(_, s)| s).as_deref() {
        Some("ext4" | "xfs" | "btrfs" | "tmpfs") => Ok(()),
        _ => Err(Error::Denied),
    }
}
pub fn validate_path(path: &str) -> Result<()> {
    if path.is_empty() || path.len() > 256 || path.starts_with('/') || path.split('/').count() > 8 {
        return Err(Error::Invalid);
    }
    for part in path.split('/') {
        if part.is_empty()
            || part.len() > 64
            || part == "."
            || part == ".."
            || part.starts_with(".atomos")
            || !part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        {
            return Err(Error::Invalid);
        }
    }
    Ok(())
}
fn expected(s: &str) -> Result<()> {
    if s.len() != 64
        || !s
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        Err(Error::Invalid)
    } else {
        Ok(())
    }
}
impl Workspace {
    pub fn open(path: &Path, limits: Limits) -> Result<Self> {
        let limits = limits.validate()?;
        if !path.is_absolute()
            || path
                .components()
                .any(|p| matches!(p, Component::ParentDir | Component::CurDir))
        {
            return Err(Error::Invalid);
        }
        check_local_filesystem(path)?;
        let root = f::openat2(
            f::CWD,
            path,
            f::OFlags::RDONLY | f::OFlags::DIRECTORY | f::OFlags::CLOEXEC | f::OFlags::NOFOLLOW,
            f::Mode::empty(),
            f::ResolveFlags::NO_SYMLINKS | f::ResolveFlags::NO_MAGICLINKS,
        )?;
        let uid = rustix::process::getuid().as_raw();
        if uid == 0 {
            return Err(Error::Denied);
        }
        let st = f::fstat(&root)?;
        if st.st_uid != uid || st.st_mode & 0o077 != 0 {
            return Err(Error::Denied);
        }
        // Probe the mandatory path-resolution flags before any workspace mutation.
        f::openat2(
            &root,
            ".",
            f::OFlags::PATH | f::OFlags::DIRECTORY | f::OFlags::CLOEXEC,
            f::Mode::empty(),
            RESOLVE,
        )?;
        let mut nonce = [0u8; 16];
        File::open("/dev/urandom")?.read_exact(&mut nonce)?;
        let mem = File::open("/proc/meminfo")?;
        let cpu = File::open("/proc/stat")?;
        // Acquire last: every successful acquisition immediately has an owner
        // whose Drop explicitly unlocks, including on later operation errors.
        f::flock(&root, f::FlockOperation::NonBlockingLockExclusive)
            .map_err(|_| Error::Conflict)?;
        Ok(Self {
            root,
            uid,
            limits,
            nonce: nonce.iter().map(|b| format!("{b:02x}")).collect(),
            mem,
            cpu,
        })
    }
    fn pin(&self, path: &str) -> Result<OwnedFd> {
        Ok(f::openat2(
            &self.root,
            path,
            f::OFlags::PATH | f::OFlags::CLOEXEC | f::OFlags::NOFOLLOW,
            f::Mode::empty(),
            RESOLVE,
        )?)
    }
    fn absent(&self, path: &str) -> Result<()> {
        match self.pin(path) {
            Err(Error::Missing) => Ok(()),
            Ok(_) => Err(Error::Conflict),
            Err(e) => Err(e),
        }
    }
    fn checked(&self, fd: &OwnedFd) -> Result<f::Stat> {
        let st = f::fstat(fd)?;
        if st.st_uid != self.uid || st.st_mode & 0o077 != 0 {
            return Err(Error::Denied);
        }
        match f::FileType::from_raw_mode(st.st_mode) {
            f::FileType::RegularFile if st.st_nlink == 1 && st.st_size >= 0 => {}
            f::FileType::Directory => {}
            _ => return Err(Error::Denied),
        }
        Ok(st)
    }
    fn dir(&self, path: &str) -> Result<OwnedFd> {
        let fd = f::openat2(
            &self.root,
            path,
            f::OFlags::RDONLY | f::OFlags::DIRECTORY | f::OFlags::CLOEXEC,
            f::Mode::empty(),
            RESOLVE,
        )?;
        self.checked(&fd)?;
        Ok(fd)
    }
    fn parent(&self, path: &str) -> Result<(OwnedFd, String)> {
        validate_path(path)?;
        let (parent, name) = path.rsplit_once('/').unwrap_or((".", path));
        Ok((self.dir(parent)?, name.to_owned()))
    }
    fn read_raw(&self, path: &str, budget: &Budget) -> Result<Vec<u8>> {
        budget.check()?;
        let pin = self.pin(path)?;
        let before = self.checked(&pin)?;
        if f::FileType::from_raw_mode(before.st_mode) != f::FileType::RegularFile {
            return Err(Error::Denied);
        }
        if before.st_size as usize > MAX_FILE {
            return Err(Error::Capacity);
        }
        // Reopen the pinned regular inode, never the untrusted name. No device or
        // symlink target can be substituted between metadata validation and open.
        let fd = f::openat(
            f::CWD,
            format!("/proc/self/fd/{}", pin.as_raw_fd()),
            f::OFlags::RDONLY | f::OFlags::CLOEXEC | f::OFlags::NONBLOCK,
            f::Mode::empty(),
        )?;
        let current = self.checked(&fd)?;
        if current.st_ino != before.st_ino || current.st_dev != before.st_dev {
            return Err(Error::Conflict);
        }
        let mut file = File::from(fd);
        let mut data = Vec::new();
        let mut chunk = [0; 1024];
        loop {
            budget.check()?;
            let n = file.read(&mut chunk)?;
            if n == 0 {
                break;
            }
            if data.len() + n > MAX_FILE {
                return Err(Error::Capacity);
            }
            data.extend_from_slice(&chunk[..n]);
        }
        let after = self.checked(&pin)?;
        if after.st_size != before.st_size
            || after.st_mtime != before.st_mtime
            || after.st_mtime_nsec != before.st_mtime_nsec
            || after.st_ctime != before.st_ctime
            || after.st_ctime_nsec != before.st_ctime_nsec
        {
            return Err(Error::Conflict);
        }
        Ok(data)
    }
    /// Read-only recovery verification for the trusted durable coordinator.
    /// The CLI does not grant arbitrary access to reserved metadata paths.
    pub fn recovery_digest(self, recovery: &str, budget: &Budget) -> Result<String> {
        let (name, extension) = recovery.split_once('.').ok_or(Error::Invalid)?;
        if name.len() != 32
            || !name.bytes().all(|b| b.is_ascii_hexdigit())
            || !matches!(extension, "bak" | "trash")
        {
            return Err(Error::Invalid);
        }
        self.marker(budget)?;
        Ok(digest(
            &self.read_raw(&format!(".atomos/{recovery}"), budget)?,
        ))
    }
    fn marker(&self, budget: &Budget) -> Result<()> {
        if self.read_raw(MARKER, budget)? != format!("{POLICY}\n").as_bytes() {
            return Err(Error::Denied);
        }
        Ok(())
    }
    fn names(&self, path: &str, budget: &Budget) -> Result<Vec<String>> {
        let fd = self.dir(path)?;
        let mut dir = f::Dir::read_from(&fd)?;
        let mut result = Vec::new();
        while let Some(entry) = dir.read() {
            budget.check()?;
            let entry = entry?;
            let name = entry.file_name().to_str().map_err(|_| Error::Denied)?;
            if name == "." || name == ".." {
                continue;
            }
            if result.len() >= self.limits.entries {
                return Err(Error::Capacity);
            }
            if name.len() > 64
                || !name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
            {
                return Err(Error::Denied);
            }
            result.push(name.to_owned());
        }
        result.sort();
        Ok(result)
    }
    fn scan(&self, path: &str, depth: usize, usage: &mut Usage, budget: &Budget) -> Result<()> {
        if depth > 8 {
            return Err(Error::Capacity);
        }
        for name in self.names(path, budget)? {
            budget.check()?;
            usage.entries += 1;
            if usage.entries > self.limits.entries {
                return Err(Error::Capacity);
            }
            let full = if path == "." {
                name
            } else {
                format!("{path}/{name}")
            };
            let fd = self.pin(&full)?;
            let st = self.checked(&fd)?;
            if f::FileType::from_raw_mode(st.st_mode) == f::FileType::Directory {
                self.scan(&full, depth + 1, usage, budget)?;
            } else {
                usage.bytes = usage
                    .bytes
                    .checked_add(st.st_size as u64)
                    .ok_or(Error::Capacity)?;
                if usage.bytes > self.limits.bytes {
                    return Err(Error::Capacity);
                }
            }
        }
        Ok(())
    }
    fn capacity(&self, bytes: u64, entries: usize, budget: &Budget) -> Result<()> {
        let mut usage = Usage {
            bytes: 0,
            entries: 0,
        };
        self.scan(".", 0, &mut usage, budget)?;
        if usage.bytes.checked_add(bytes).ok_or(Error::Capacity)? > self.limits.bytes
            || usage.entries.checked_add(entries).ok_or(Error::Capacity)? > self.limits.entries
        {
            return Err(Error::Capacity);
        }
        let disk = f::fstatvfs(&self.root)?;
        let available = (disk.f_bavail as u64)
            .checked_mul(disk.f_frsize as u64)
            .ok_or(Error::Capacity)?;
        if available
            < self
                .limits
                .reserve_bytes
                .checked_add(bytes)
                .ok_or(Error::Capacity)?
        {
            return Err(Error::Capacity);
        }
        Ok(())
    }
    fn stage(&self, name: &str, data: &[u8], budget: &Budget) -> Result<()> {
        budget.check()?;
        let fd = f::openat2(
            &self.root,
            name,
            f::OFlags::WRONLY
                | f::OFlags::CREATE
                | f::OFlags::EXCL
                | f::OFlags::CLOEXEC
                | f::OFlags::NOFOLLOW,
            f::Mode::from_bits_truncate(0o600),
            RESOLVE,
        )?;
        let result = (|| -> Result<()> {
            let mut file = File::from(fd);
            for chunk in data.chunks(1024) {
                budget.check()?;
                file.write_all(chunk)?;
            }
            file.sync_all()?;
            f::fsync(self.dir(".atomos")?)?;
            Ok(())
        })();
        result.map_err(|_| Error::Unconfirmed)
    }
    fn same(&self, path: &str, sha: &str, budget: &Budget) -> Result<Vec<u8>> {
        expected(sha)?;
        let data = self.read_raw(path, budget)?;
        if digest(&data) != sha {
            return Err(Error::Conflict);
        }
        Ok(data)
    }
    fn changed<F>(&self, budget: &Budget, action: F) -> Result<Output>
    where
        F: FnOnce() -> Result<Output>,
    {
        budget.check()?;
        action().map_err(|_| Error::Unconfirmed)
    }
    fn verify(&self, path: &str, sha: &str, budget: &Budget) -> Result<()> {
        if digest(&self.read_raw(path, budget)?) != sha {
            return Err(Error::Unconfirmed);
        }
        Ok(())
    }
    fn info(&self, budget: &Budget) -> Result<Output> {
        fn bounded(file: &File) -> Result<String> {
            let mut bytes = Vec::new();
            file.take(16385).read_to_end(&mut bytes)?;
            if bytes.len() > 16384 {
                return Err(Error::Capacity);
            }
            String::from_utf8(bytes).map_err(|_| Error::Invalid)
        }
        budget.check()?;
        let mem = bounded(&self.mem)?;
        let get = |name: &str| -> Result<u64> {
            mem.lines()
                .find_map(|l| l.strip_prefix(name))
                .and_then(|l| l.split_ascii_whitespace().next())
                .and_then(|s| s.parse().ok())
                .ok_or(Error::Unsupported)
        };
        let mut cpu = String::new();
        std::io::BufRead::read_line(
            &mut std::io::BufReader::new((&self.cpu).take(4096)),
            &mut cpu,
        )?;
        if cpu.len() >= 4096 {
            return Err(Error::Capacity);
        }
        let ticks = cpu
            .lines()
            .next()
            .and_then(|l| l.strip_prefix("cpu "))
            .ok_or(Error::Unsupported)?
            .split_ascii_whitespace()
            .take(10)
            .map(|s| s.parse().map_err(|_| Error::Unsupported))
            .collect::<Result<Vec<u64>>>()?;
        let disk = f::fstatvfs(&self.root)?;
        Ok(Output::Inspection {
            workspace_available_bytes: (disk.f_bavail as u64)
                .checked_mul(disk.f_frsize as u64)
                .ok_or(Error::Capacity)?,
            workspace_total_bytes: (disk.f_blocks as u64)
                .checked_mul(disk.f_frsize as u64)
                .ok_or(Error::Capacity)?,
            memory_total_kib: get("MemTotal:")?,
            memory_available_kib: get("MemAvailable:")?,
            cpu_ticks: ticks,
        })
    }
    pub fn execute(self, request: Request, budget: &Budget) -> Result<Output> {
        budget.check()?;
        if matches!(&request, Request::Initialize {}) {
            if !self.names(".", budget)?.is_empty() {
                return Err(Error::Conflict);
            }
            self.capacity(POLICY.len() as u64 + 1, 2, budget)?;
            return self.changed(budget, || {
                f::mkdirat(&self.root, ".atomos", f::Mode::from_bits_truncate(0o700))?;
                self.stage(MARKER, format!("{POLICY}\n").as_bytes(), budget)?;
                f::fsync(&self.root)?;
                self.marker(budget)?;
                Ok(Output::Initialized)
            });
        }
        self.marker(budget)?;
        match request {
            Request::Initialize {} => Err(Error::Conflict),
            Request::Inspect {} => self.info(budget),
            Request::SampleReport {} => {
                // Never emit arbitrary workspace text, even in a private receipt.
                let bytes = self.read_raw("sample-report.txt", budget)?;
                if bytes != include_bytes!("../fixtures/sample-report.txt") {
                    return Err(Error::Denied);
                }
                let report = std::str::from_utf8(&bytes).map_err(|_| Error::Invalid)?;
                let field = |prefix: &str| {
                    report
                        .lines()
                        .find_map(|line| line.strip_prefix(prefix))
                        .map(str::to_owned)
                        .ok_or(Error::Invalid)
                };
                Ok(Output::SampleReport {
                    status: field("Status: ")?,
                    evidence: field("Evidence: ")?,
                })
            }
            Request::Read { path } => {
                validate_path(&path)?;
                let bytes = self.read_raw(&path, budget)?;
                let sha256 = digest(&bytes);
                Ok(Output::Text {
                    text: String::from_utf8(bytes).map_err(|_| Error::Invalid)?,
                    sha256,
                })
            }
            Request::List { path } => {
                if path != "." {
                    validate_path(&path)?;
                }
                let mut entries = Vec::new();
                for name in self.names(&path, budget)? {
                    if name == ".atomos" {
                        continue;
                    }
                    let full = if path == "." {
                        name
                    } else {
                        format!("{path}/{name}")
                    };
                    let st = self.checked(&self.pin(&full)?)?;
                    if entries.len() == 128 {
                        return Ok(Output::Listing {
                            entries,
                            truncated: true,
                        });
                    }
                    entries.push(Entry {
                        path: full,
                        kind: if f::FileType::from_raw_mode(st.st_mode) == f::FileType::Directory {
                            "directory"
                        } else {
                            "file"
                        },
                        bytes: st.st_size as u64,
                    });
                }
                Ok(Output::Listing {
                    entries,
                    truncated: false,
                })
            }
            Request::Find { name_contains } => {
                if name_contains.is_empty()
                    || name_contains.len() > 64
                    || !name_contains
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
                {
                    return Err(Error::Invalid);
                }
                let mut entries = Vec::new();
                let mut visited = 0;
                let mut stack = vec![(".".to_owned(), 0usize)];
                let mut truncated = false;
                while let Some((path, depth)) = stack.pop() {
                    budget.check()?;
                    if depth > 8 {
                        return Err(Error::Capacity);
                    }
                    for name in self.names(&path, budget)? {
                        if name == ".atomos" {
                            continue;
                        }
                        visited += 1;
                        if visited > self.limits.entries {
                            return Err(Error::Capacity);
                        }
                        let full = if path == "." {
                            name.clone()
                        } else {
                            format!("{path}/{name}")
                        };
                        let st = self.checked(&self.pin(&full)?)?;
                        let directory =
                            f::FileType::from_raw_mode(st.st_mode) == f::FileType::Directory;
                        if name.contains(&name_contains) {
                            if entries.len() == 128 {
                                truncated = true;
                                break;
                            }
                            entries.push(Entry {
                                path: full.clone(),
                                kind: if directory { "directory" } else { "file" },
                                bytes: st.st_size as u64,
                            });
                        }
                        if directory {
                            stack.push((full, depth + 1));
                        }
                    }
                    if truncated {
                        break;
                    }
                }
                entries.sort_by(|a, b| a.path.cmp(&b.path));
                Ok(Output::Listing { entries, truncated })
            }
            Request::Create { path, text } => {
                if text.len() > MAX_FILE {
                    return Err(Error::Capacity);
                }
                let (parent, name) = self.parent(&path)?;
                self.absent(&path)?;
                self.capacity(text.len() as u64, 1, budget)?;
                let temp = format!(".atomos/{}.tmp", self.nonce);
                let sha = digest(text.as_bytes());
                self.changed(budget, || {
                    self.stage(&temp, text.as_bytes(), budget)?;
                    budget.check()?;
                    f::renameat_with(&self.root, &temp, &parent, &name, f::RenameFlags::NOREPLACE)?;
                    f::fsync(&parent)?;
                    f::fsync(self.dir(".atomos")?)?;
                    self.verify(&path, &sha, budget)?;
                    Ok(Output::Changed {
                        sha256: Some(sha),
                        recovery: None,
                    })
                })
            }
            Request::Replace {
                path,
                expected_sha256,
                text,
            } => {
                if text.len() > MAX_FILE {
                    return Err(Error::Capacity);
                }
                let (parent, name) = self.parent(&path)?;
                let old = self.same(&path, &expected_sha256, budget)?;
                self.capacity((old.len() + text.len()) as u64, 2, budget)?;
                let backup = format!("{}.bak", self.nonce);
                let tmp = format!(".atomos/{}.tmp", self.nonce);
                let sha = digest(text.as_bytes());
                self.changed(budget, || {
                    self.stage(&format!(".atomos/{backup}"), &old, budget)?;
                    self.stage(&tmp, text.as_bytes(), budget)?;
                    budget.check()?;
                    f::renameat_with(&self.root, &tmp, &parent, &name, f::RenameFlags::empty())?;
                    f::fsync(&parent)?;
                    f::fsync(self.dir(".atomos")?)?;
                    self.verify(&path, &sha, budget)?;
                    Ok(Output::Changed {
                        sha256: Some(sha),
                        recovery: Some(backup),
                    })
                })
            }
            Request::Mkdir { path } => {
                let (parent, name) = self.parent(&path)?;
                self.absent(&path)?;
                self.capacity(0, 1, budget)?;
                self.changed(budget, || {
                    f::mkdirat(&parent, &name, f::Mode::from_bits_truncate(0o700))?;
                    f::fsync(&parent)?;
                    self.dir(&path)?;
                    Ok(Output::Changed {
                        sha256: None,
                        recovery: None,
                    })
                })
            }
            Request::Move {
                path,
                destination,
                expected_sha256,
            } => {
                let (source, name) = self.parent(&path)?;
                let (target, target_name) = self.parent(&destination)?;
                self.same(&path, &expected_sha256, budget)?;
                self.absent(&destination)?;
                self.capacity(0, 0, budget)?;
                self.changed(budget, || {
                    f::renameat_with(
                        &source,
                        &name,
                        &target,
                        &target_name,
                        f::RenameFlags::NOREPLACE,
                    )?;
                    f::fsync(&source)?;
                    f::fsync(&target)?;
                    self.verify(&destination, &expected_sha256, budget)?;
                    if !matches!(self.pin(&path), Err(Error::Missing)) {
                        return Err(Error::Unconfirmed);
                    }
                    Ok(Output::Changed {
                        sha256: Some(expected_sha256),
                        recovery: None,
                    })
                })
            }
            Request::Trash {
                path,
                expected_sha256,
            } => {
                let (parent, name) = self.parent(&path)?;
                self.same(&path, &expected_sha256, budget)?;
                self.capacity(0, 0, budget)?;
                let recovery = format!("{}.trash", self.nonce);
                let internal = self.dir(".atomos")?;
                self.changed(budget, || {
                    f::renameat_with(
                        &parent,
                        &name,
                        &internal,
                        &recovery,
                        f::RenameFlags::NOREPLACE,
                    )?;
                    f::fsync(&parent)?;
                    f::fsync(&internal)?;
                    self.verify(&format!(".atomos/{recovery}"), &expected_sha256, budget)?;
                    if !matches!(self.pin(&path), Err(Error::Missing)) {
                        return Err(Error::Unconfirmed);
                    }
                    Ok(Output::Changed {
                        sha256: Some(expected_sha256),
                        recovery: Some(recovery),
                    })
                })
            }
            Request::Restore {
                recovery,
                destination,
                expected_sha256,
            } => {
                let Some((name, extension)) = recovery.split_once('.') else {
                    return Err(Error::Invalid);
                };
                if name.len() != 32
                    || !name.bytes().all(|b| b.is_ascii_hexdigit())
                    || !matches!(extension, "bak" | "trash")
                {
                    return Err(Error::Invalid);
                }
                let full = format!(".atomos/{recovery}");
                self.same(&full, &expected_sha256, budget)?;
                let (parent, name) = self.parent(&destination)?;
                self.absent(&destination)?;
                let internal = self.dir(".atomos")?;
                self.capacity(0, 0, budget)?;
                self.changed(budget, || {
                    f::renameat_with(
                        &internal,
                        &recovery,
                        &parent,
                        &name,
                        f::RenameFlags::NOREPLACE,
                    )?;
                    f::fsync(&internal)?;
                    f::fsync(&parent)?;
                    self.verify(&destination, &expected_sha256, budget)?;
                    Ok(Output::Changed {
                        sha256: Some(expected_sha256),
                        recovery: None,
                    })
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        os::unix::fs::PermissionsExt,
        time::{SystemTime, UNIX_EPOCH},
    };

    #[test]
    fn finished_owner_releases_lease_while_a_duplicate_descriptor_survives() {
        let path = std::env::temp_dir().join(format!(
            "atomos-workspace-lease-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&path).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
        let limits = Limits {
            bytes: 65536,
            entries: 8,
            reserve_bytes: 65536,
        };
        let first = Workspace::open(&path, limits).unwrap();
        // dup shares the open-file description, exactly as the transient copy
        // made by a concurrent fork before close-on-exec takes effect.
        let inherited = rustix::io::dup(&first.root).unwrap();
        assert!(matches!(
            Workspace::open(&path, limits),
            Err(Error::Conflict)
        ));
        drop(first);
        let second = Workspace::open(&path, limits);
        assert!(second.is_ok(), "a finished owner must release its lease");
        assert!(f::fstat(&inherited).is_ok());
        assert!(matches!(
            Workspace::open(&path, limits),
            Err(Error::Conflict)
        ));
        drop(second);
        drop(inherited);
        fs::remove_dir(&path).unwrap();
    }
}
