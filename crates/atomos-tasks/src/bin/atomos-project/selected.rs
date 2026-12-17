//! Explicit owner entry points. The selection lives outside releases and stores.
#[path = "drafts.rs"]
mod drafts;

use super::{
    binding, check, check_store, directory, input, name, project_owner, space, Result, LIMIT,
    SUBJECT,
};
use atomos_memory::{MemoryReader, MemoryStore, SqliteMemory, SqliteReader};
use rustix::fs::{flock, renameat_with, FlockOperation, RenameFlags, CWD};
use serde::{de::DeserializeOwned, Deserialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::{self, Read},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Selection {
    root: PathBuf,
    project: String,
    scope: String,
}

struct Locked {
    selection: Selection,
    owner: String,
    uid: u32,
    path: PathBuf,
    guard: fs::File,
}

fn private(path: &Path, uid: u32, limit: u64) -> Result<fs::File> {
    let m = fs::symlink_metadata(path)?;
    check(
        m.is_file()
            && m.uid() == uid
            && m.nlink() == 1
            && m.mode() & 0o7777 == 0o600
            && m.len() <= limit,
    )?;
    let file = fs::OpenOptions::new()
        .read(true)
        .custom_flags((rustix::fs::OFlags::NOFOLLOW | rustix::fs::OFlags::NONBLOCK).bits() as i32)
        .open(path)?;
    let actual = file.metadata()?;
    check(
        actual.dev() == m.dev()
            && actual.ino() == m.ino()
            && actual.len() == m.len()
            && actual.uid() == uid
            && actual.nlink() == 1
            && actual.mode() & 0o7777 == 0o600,
    )?;
    Ok(file)
}

fn canonical(path: &Path, uid: u32) -> Result<fs::Metadata> {
    check(path.is_absolute() && path.canonicalize()?.as_os_str() == path.as_os_str())?;
    directory(path, uid)
}

impl Locked {
    fn acquire() -> Result<Self> {
        let uid = rustix::process::geteuid().as_raw();
        check(uid != 0 && uid == rustix::process::getuid().as_raw())?;
        let config = env::current_dir()?;
        directory(&config, uid)?;
        let mut bytes = Vec::new();
        private(Path::new("selection.json"), uid, LIMIT as u64)?
            .take((LIMIT + 1) as u64)
            .read_to_end(&mut bytes)?;
        check(
            bytes.len() <= LIMIT && bytes.iter().find(|b| !b.is_ascii_whitespace()) == Some(&b'{'),
        )?;
        let selection: Selection = serde_json::from_slice(&bytes)?;
        name(&selection.project)?;
        check(
            selection.scope.len() == 64 && selection.scope.bytes().all(|b| b.is_ascii_hexdigit()),
        )?;
        let root = &selection.root;
        let m = canonical(root, uid)?;
        check(!config.starts_with(root))?;
        let guard = fs::File::open(root)?;
        flock(&guard, FlockOperation::NonBlockingLockExclusive)?;
        let locked = guard.metadata()?;
        check(m.dev() == locked.dev() && m.ino() == locked.ino())?;
        let owner = project_owner(uid, &m, &selection.project);
        let path = root.join(&selection.project);
        Ok(Self {
            selection,
            owner,
            uid,
            path,
            guard,
        })
    }

    fn reader(&self, path: &Path) -> Result<SqliteReader> {
        check_store(path, self.uid)?;
        let reader = atomos_memory::open_reader(path, &self.owner)?;
        check(binding(reader.identity()) == self.selection.scope)?;
        reader.field_index(SUBJECT)?;
        Ok(reader)
    }

    fn writer(&self) -> Result<SqliteMemory> {
        let graph = atomos_memory::open(&self.path, &self.owner)?;
        check(binding(graph.identity()) == self.selection.scope)?;
        Ok(graph)
    }

    fn backup_path(&self, folder: &Path) -> Result<PathBuf> {
        let m = canonical(folder, self.uid)?;
        check(
            m.dev() == self.guard.metadata()?.dev()
                && !folder.starts_with(&self.selection.root)
                && !self.selection.root.starts_with(folder)
                && folder != env::current_dir()?,
        )?;
        space(folder)?;
        Ok(folder.join("project.amg"))
    }

    fn checksum(&self, path: &Path) -> Result<String> {
        const MAX: u64 = 256 << 20;
        let mut file = private(path, self.uid, MAX)?.take(MAX + 1);
        let mut hash = Sha256::new();
        check(io::copy(&mut file, &mut hash)? <= MAX)?;
        Ok(format!("{:x}", hash.finalize()))
    }

    fn backup(&self, folder: &Path) -> Result<Value> {
        let path = self.backup_path(folder)?;
        check(fs::read_dir(folder)?.next().is_none())?;
        drafts::validate_index(&self.reader(&self.path)?)?;
        let mut graph = self.writer()?;
        let generation = graph.generation()?;
        graph.export_logical(&path)?;
        Ok(json!({"sha256":self.checksum(&path)?,"generation":generation}))
    }

    fn restore(&self, folder: &Path, expected: &str) -> Result<Value> {
        let backup = self.backup_path(folder)?;
        check(!self.path.try_exists()? && self.checksum(&backup)? == expected)?;
        check(
            fs::read_dir(&self.selection.root)?
                .take(32)
                .collect::<io::Result<Vec<_>>>()?
                .len()
                < 32,
        )?;
        let stage = folder.join("restore-stage");
        // A failed or interrupted stage stays private for owner inspection.
        let mut graph = SqliteMemory::restore_logical(&stage, &self.owner, &backup)?;
        graph.verify()?;
        let generation = graph.generation()?;
        drop(graph);
        drafts::validate_index(&self.reader(&stage)?)?;
        check(self.checksum(&backup)? == expected)?;
        fs::File::open(stage.join("memory.db"))?.sync_all()?;
        fs::File::open(&stage)?.sync_all()?;
        renameat_with(CWD, &stage, CWD, &self.path, RenameFlags::NOREPLACE)?;
        self.guard.sync_all()?;
        fs::File::open(folder)?.sync_all()?;
        self.reader(&self.path)?;
        Ok(json!({"restored":true,"generation":generation}))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request<T> {
    project: String,
    scope: String,
    action: T,
}

fn selected<T: DeserializeOwned>() -> Result<(Locked, SqliteReader, i64, T)> {
    let frame = input::read_frame(LIMIT)?;
    check(frame.iter().find(|b| !b.is_ascii_whitespace()) == Some(&b'{'))?;
    let request: Request<T> = serde_json::from_slice(&frame)?;
    let locked = Locked::acquire()?;
    check(locked.selection.project == request.project && locked.selection.scope == request.scope)?;
    let reader = locked.reader(&locked.path)?;
    let (generation, _) = reader.field_index(SUBJECT)?;
    Ok((locked, reader, generation, request.action))
}

pub(super) fn run() -> Result<Value> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    match args.as_slice() {
        [mode] if mode == "--selected" => {
            let (locked, reader, generation, action) = selected()?;
            drafts::apply(&locked, reader, generation, action)
        }
        [mode] if mode == "--evidence" => {
            let (locked, reader, generation, request) = selected()?;
            drafts::evidence::query(&locked, reader, generation, request)
        }
        [mode] if mode == "--apply-import" => {
            let (locked, reader, generation, request) = selected()?;
            drafts::interchange::apply(&locked, reader, generation, request)
        }
        [mode] if mode == "--record-review" => {
            let (locked, reader, generation, decision) = selected()?;
            drafts::record(&locked, reader, generation, decision)
        }
        [mode, folder] if mode == "--backup" => Locked::acquire()?.backup(Path::new(folder)),
        [mode, folder, sha] if mode == "--restore" => {
            Locked::acquire()?.restore(Path::new(folder), sha.to_str().ok_or("checksum")?)
        }
        _ => Err("arguments".into()),
    }
}
