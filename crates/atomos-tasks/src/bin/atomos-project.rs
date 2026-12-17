#![forbid(unsafe_code)]
//! Owner-invoked project records. Only --evidence can query a local worker proof.
use atomos_memory::{Fact, Identity, MemoryReader, MemoryStore, Value as Stored};
use atomos_tools::{check_local_filesystem, digest};
use rustix::fs::{flock, statvfs, FlockOperation};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    env, fs,
    io::{self, Write},
    os::unix::fs::{DirBuilderExt, MetadataExt},
    path::Path,
};

#[path = "shared/input.rs"]
mod input;
#[cfg(feature = "instance-read")]
#[path = "atomos-project/instance.rs"]
mod instance;
#[path = "atomos-project/records.rs"]
mod records;
#[cfg(feature = "project-specs")]
#[path = "atomos-project/selected.rs"]
mod selected;

const SUBJECT: &str = "project";
const LIMIT: usize = 4096;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    Records {
        project: String,
        scope: String,
        action: records::Action,
    },
    Create {
        project: String,
    },
    Open {
        project: String,
    },
    Index {
        project: String,
        scope: String,
    },
    Remember {
        project: String,
        scope: String,
        key: String,
        generation: i64,
        text: String,
    },
    Recall {
        project: String,
        scope: String,
        key: String,
    },
    Correct {
        project: String,
        scope: String,
        key: String,
        revision: i64,
        text: String,
    },
    Forget {
        project: String,
        scope: String,
        key: String,
        revision: i64,
    },
}

fn check(ok: bool) -> Result<()> {
    if !ok {
        return Err("refused".into());
    }
    Ok(())
}

fn name(s: &str) -> Result<()> {
    check(
        (1..=32).contains(&s.len())
            && s.as_bytes()[0].is_ascii_lowercase()
            && s.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_')),
    )
}

fn read_request() -> Result<Request> {
    check(env::args_os().len() == 1)?;
    Ok(serde_json::from_slice(&input::read_frame(LIMIT)?)?)
}

fn directory(path: &Path, uid: u32) -> Result<fs::Metadata> {
    let m = fs::symlink_metadata(path)?;
    check(m.is_dir() && m.uid() == uid && m.mode() & 0o777 == 0o700)?;
    check_local_filesystem(path).map_err(|_| "filesystem")?;
    Ok(m)
}

fn check_store(path: &Path, uid: u32) -> Result<()> {
    directory(path, uid)?;
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        check(entry.file_name() == "memory.db" || entry.file_name() == "memory.db-journal")?;
        let m = fs::symlink_metadata(entry.path())?;
        check(m.is_file() && m.uid() == uid && m.nlink() == 1 && m.mode() & 0o777 == 0o600)?;
    }
    Ok(())
}

fn space(path: &Path) -> Result<()> {
    let v = statvfs(path)?;
    check(v.f_bavail.saturating_mul(v.f_frsize) >= 16 << 20)
}

fn binding(id: &Identity) -> String {
    digest(format!("notes-v1:{}:{}", id.owner_scope, id.agent_id).as_bytes())
}

fn receipt(f: &Fact) -> Value {
    json!({"key":f.predicate,"revision":f.revision,"recorded_at":f.recorded_at,
           "source_id":f.source_id,"provenance":"owner_local","supersedes":f.supersedes})
}

fn project_owner(uid: u32, m: &fs::Metadata, project: &str) -> String {
    digest(format!("projects-v1:{uid}:{}:{}:{project}", m.dev(), m.ino()).as_bytes())
}

fn execute(request: Request) -> Result<Value> {
    use Request::*;
    let (project, expected) = match &request {
        Create { project } | Open { project } => (project, None),
        Records { project, scope, .. } | Index { project, scope } => (project, Some(scope)),
        Remember {
            project,
            scope,
            key,
            ..
        }
        | Recall {
            project,
            scope,
            key,
        }
        | Correct {
            project,
            scope,
            key,
            ..
        }
        | Forget {
            project,
            scope,
            key,
            ..
        } => {
            name(key)?;
            (project, Some(scope))
        }
    };
    name(project)?;
    let uid = rustix::process::geteuid().as_raw();
    check(uid != 0 && uid == rustix::process::getuid().as_raw())?;
    let root = env::current_dir()?;
    let m = directory(&root, uid)?;
    // Serialize these short commands, including directory admission and journal checks.
    let guard = fs::File::open(&root)?;
    flock(&guard, FlockOperation::NonBlockingLockExclusive)?;
    let path = root.join(project);
    let owner = project_owner(uid, &m, project);
    if matches!(request, Create { .. }) {
        space(&root)?;
        check(
            fs::read_dir(&root)?
                .take(32)
                .collect::<io::Result<Vec<_>>>()?
                .len()
                < 32,
        )?;
        fs::DirBuilder::new().mode(0o700).create(&path)?;
        let mut graph = atomos_memory::init(&path, &owner, project)?;
        graph.add_entity(SUBJECT, project, "project")?;
        fs::File::open(&path)?.sync_all()?;
        guard.sync_all()?;
    }
    check_store(&path, uid)?;
    let reader = atomos_memory::open_reader(&path, &owner)?;
    let scope = binding(reader.identity());
    if let Some(expected) = expected {
        check(*expected == scope)?;
    }
    match request {
        Create { .. } | Open { .. } => {
            // An interrupted initialization is never accepted as a ready project.
            reader.field_index(SUBJECT)?;
            Ok(json!({"project":project,"scope":scope}))
        }
        Records { action, .. } => records::apply(action, reader, &path, &owner, &scope),
        Index { .. } => {
            let (generation, fields) = reader.field_index(SUBJECT)?;
            let mut notes = serde_json::Map::new();
            for (key, rev) in fields {
                name(&key)?;
                notes.insert(key, json!(rev));
            }
            Ok(json!({"generation":generation,"notes":notes}))
        }
        Recall { key, .. } => {
            let f = reader.recall(SUBJECT, &key)?.ok_or("missing")?;
            let mut data = receipt(&f);
            let Stored::Text(text) = f.value else {
                return Err("type".into());
            };
            data["text"] = json!(text);
            Ok(data)
        }
        _ => {
            if let Remember { generation, .. } = &request {
                let (seq, fields) = reader.field_index(SUBJECT)?;
                check(*generation == seq && fields.len() < 32)?;
            }
            drop(reader);
            if !matches!(request, Forget { .. }) {
                space(&path)?;
            }
            let mut graph = atomos_memory::open(&path, &owner)?;
            check(binding(graph.identity()) == scope)?;
            match request {
                Remember {
                    key,
                    text,
                    generation,
                    ..
                } => Ok(receipt(&graph.remember_after(
                    SUBJECT,
                    &key,
                    generation,
                    Stored::Text(text),
                )?)),
                Correct {
                    key,
                    text,
                    revision,
                    ..
                } => Ok(receipt(&graph.correct(
                    SUBJECT,
                    &key,
                    revision,
                    Stored::Text(text),
                )?)),
                Forget { key, revision, .. } => {
                    let removed = graph.forget_revision(SUBJECT, &key, revision)?;
                    Ok(json!({"removed_revisions":removed}))
                }
                _ => Err("operation".into()),
            }
        }
    }
}

fn respond(value: Value) -> Result<()> {
    let mut out = serde_json::to_vec(&value)?;
    out.push(b'\n');
    check(out.len() <= LIMIT)?;
    io::stdout().lock().write_all(&out)?;
    Ok(())
}

fn run() -> Result<()> {
    #[cfg(feature = "project-specs")]
    if matches!(
        env::args_os().nth(1).as_deref().and_then(|a| a.to_str()),
        Some(
            "--selected"
                | "--apply-import"
                | "--evidence"
                | "--record-review"
                | "--backup"
                | "--restore"
        )
    ) {
        return respond(selected::run()?);
    }
    #[cfg(feature = "instance-read")]
    if env::args_os().len() > 1 {
        return instance::run();
    }
    respond(execute(read_request()?)?)
}

fn main() {
    if run().is_err() {
        let _ = writeln!(io::stderr(), "project request refused or incomplete");
        std::process::exit(1);
    }
}
