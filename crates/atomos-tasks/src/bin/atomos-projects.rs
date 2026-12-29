#![forbid(unsafe_code)]
//! Explicit, private workspace catalog. No legacy graph or sample worker access.
use atomos_tools::digest;
use rusqlite::{params, Connection, OpenFlags, OptionalExtension};
use rustix::fs::{flock, statvfs, FlockOperation};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    env,
    fs::{self, File},
    io::{self, Write},
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
};

#[cfg(feature = "project-changes")]
#[path = "atomos-projects/artifacts.rs"]
mod artifacts;
#[cfg(feature = "workspace-work")]
#[path = "atomos-projects/association.rs"]
mod association;
#[cfg(feature = "browser-plan")]
#[path = "atomos-projects/browser.rs"]
mod browser;
#[cfg(feature = "project-changes")]
#[path = "atomos-projects/changes.rs"]
mod changes;
#[cfg(feature = "chat-session")]
#[path = "atomos-projects/dialog.rs"]
mod dialog;
#[cfg(feature = "project-execution")]
#[path = "atomos-projects/execution.rs"]
mod execution;
#[path = "atomos-projects/history.rs"]
mod history;
#[cfg(feature = "workspace-work")]
#[path = "atomos-projects/hosted.rs"]
mod hosted;
#[cfg(feature = "workspace-work")]
#[path = "atomos-projects/inbox.rs"]
mod inbox;
#[path = "shared/input.rs"]
mod input;
#[cfg(all(feature = "workspace-work", feature = "private-discovery"))]
#[path = "atomos-projects/intake.rs"]
mod intake;
#[cfg(all(feature = "workspace-work", feature = "private-discovery"))]
#[path = "shared/progress.rs"]
mod progress;
#[cfg(feature = "provider-replay")]
#[path = "atomos-projects/replay.rs"]
mod replay;
#[path = "atomos-projects/repository.rs"]
mod repository;
#[cfg(feature = "project-execution")]
#[path = "atomos-projects/schedule.rs"]
mod schedule;
#[cfg(feature = "sdk-chat")]
#[path = "atomos-projects/sdk_chat.rs"]
mod sdk_chat;
#[cfg(feature = "workspace-work")]
#[path = "atomos-projects/work.rs"]
mod work;
#[cfg(feature = "chat-session")]
#[path = "atomos-projects/workspace.rs"]
mod workspace;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const DB: &str = "projects.db";
const LIMIT: usize = 4096;
const SCHEMA: &str = "
CREATE TABLE catalog(root TEXT PRIMARY KEY,owner INTEGER NOT NULL,policy INTEGER NOT NULL) STRICT;
CREATE TABLE project(
 id TEXT PRIMARY KEY, request_key TEXT UNIQUE NOT NULL, intent TEXT NOT NULL,
 name TEXT NOT NULL, revision INTEGER NOT NULL DEFAULT 1,
 checkout TEXT UNIQUE NOT NULL, origin TEXT, stage TEXT, origin_pin TEXT, candidate TEXT, binding TEXT
) STRICT;
CREATE TABLE history(
 project TEXT NOT NULL REFERENCES project(id), position INTEGER NOT NULL,
 kind TEXT NOT NULL, PRIMARY KEY(project,position)
) STRICT;";

#[derive(Deserialize, Serialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    Init,
    Create {
        key: String,
        name: String,
    },
    Bind {
        key: String,
        name: String,
        checkout: String,
        origin: Option<String>,
    },
    Status {
        key: String,
    },
    Open {
        id: String,
    },
    Rename {
        id: String,
        revision: i64,
        name: String,
    },
    List,
    EnableHistory,
    #[cfg(feature = "project-execution")]
    EnableExecution {},
    #[cfg(feature = "workspace-work")]
    EnableWorkspaceWork {
        id: String,
    },
    #[cfg(feature = "project-execution")]
    EnableSchedules {},
    #[cfg(feature = "project-execution")]
    Schedule {
        id: String,
        action: schedule::Action,
    },
    #[cfg(feature = "project-execution")]
    #[serde(skip)]
    Supervised,
    #[cfg(feature = "project-execution")]
    Assignment {
        id: String,
        task: String,
        action: execution::Action,
    },
    #[cfg(feature = "project-execution")]
    Work {},
    #[cfg(feature = "project-changes")]
    EnableChanges,
    #[cfg(feature = "project-changes")]
    Change {
        id: String,
        change: String,
        action: changes::Action,
    },
    #[cfg(feature = "provider-replay")]
    EnableReplay,
    #[cfg(feature = "provider-replay")]
    Replay {
        id: String,
        action: replay::Action,
    },
    #[cfg(feature = "offline-chat")]
    #[serde(skip)]
    Chat {
        id: String,
        action: replay::Chat,
    },
    Conversation {
        id: String,
        action: history::Action,
    },
}

fn check(ok: bool) -> Result<()> {
    if !ok {
        return Err("refused".into());
    }
    Ok(())
}

fn key(value: &str) -> Result<()> {
    check(
        value.len() == 32
            && value
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
    )
}

fn label(name: &str) -> Result<()> {
    check(
        (1..=64).contains(&name.len())
            && name.trim() == name
            && !name.chars().any(char::is_control),
    )
}

fn space(root: &Path) -> Result<()> {
    let v = statvfs(root)?;
    check(v.f_bavail.saturating_mul(v.f_frsize) >= 16 << 20)
}

fn catalog(root: &Path, init: bool, read_only: bool) -> Result<Connection> {
    let uid = rustix::process::geteuid();
    check(
        uid == rustix::process::getuid()
            && uid.as_raw() != 0
            && root.metadata()?.mode() & 0o777 == 0o700,
    )?;
    let identity = repository::directory(root)?;
    for p in root.ancestors() {
        check(
            !(p.join(".git").try_exists()?
                || p.join("HEAD").try_exists()? && p.join("objects").try_exists()?),
        )?;
    }
    if init {
        check(fs::read_dir(root)?.next().is_none())?;
        space(root)?;
        File::options()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(DB)?;
    }
    let m = fs::symlink_metadata(DB)?;
    check(
        m.is_file()
            && m.uid() == uid.as_raw()
            && m.nlink() == 1
            && m.mode() & 0o777 == 0o600
            && m.len() <= 4 << 20,
    )?;
    let access = if read_only {
        check(!init)?;
        OpenFlags::SQLITE_OPEN_READ_ONLY
    } else {
        OpenFlags::SQLITE_OPEN_READ_WRITE
    };
    let mut db = Connection::open_with_flags(DB, access | OpenFlags::SQLITE_OPEN_NOFOLLOW)?;
    db.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA foreign_keys=ON;")?;
    if !init {
        check(
            db.query_row(
                "SELECT count(*) FROM catalog WHERE root=?1 AND owner=?2 AND policy=1",
                params![identity, uid.as_raw()],
                |r| r.get::<_, i64>(0),
            )? == 1,
        )?;
    }
    db.execute_batch(
        "PRAGMA synchronous=FULL;
        PRAGMA journal_mode=DELETE; PRAGMA page_size=4096; PRAGMA max_page_count=1024;",
    )?;
    if init {
        let tx = db.transaction()?;
        tx.execute_batch(SCHEMA)?;
        tx.execute(
            "INSERT INTO catalog VALUES(?1,?2,1)",
            params![identity, uid.as_raw()],
        )?;
        tx.commit()?;
        File::open(root)?.sync_all()?;
    }
    Ok(db)
}

fn open(db: &Connection, id: &str) -> Result<Value> {
    key(id)?;
    #[cfg(feature = "workspace-work")]
    if let Some(info) = hosted::identity(db, id)? {
        return Ok(info);
    }
    let (name, revision, checkout, origin, pin): (String, i64, String, Option<String>, String) = db
        .query_row(
            "SELECT name,revision,checkout,origin,binding FROM project
         WHERE id=? AND binding IS NOT NULL AND EXISTS(
         SELECT 1 FROM history WHERE project=id AND position=1 AND kind='project_created')",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )?;
    check(repository::verify(Path::new(&checkout), origin.as_deref())? == pin)?;
    Ok(
        json!({"state":"verified","id":id,"name":name,"revision":revision,"local_origin":origin.is_some()}),
    )
}

fn publish(db: &Connection, id: &str, pin: &str) -> Result<()> {
    check(
        db.execute(
            "UPDATE project SET binding=?1 WHERE id=?2 AND binding IS NULL",
            params![pin, id],
        )? == 1,
    )?;
    db.execute(
        "INSERT INTO history(project,position,kind) VALUES(?1,1,'project_created')",
        [id],
    )?;
    if db.query_row("PRAGMA main.user_version", [], |r| r.get::<_, i64>(0))? >= 1 {
        db.execute("UPDATE history SET recorded_s=CAST(strftime('%s','now') AS INTEGER) WHERE project=? AND position=1", [id])?;
        history::rotate(db)?;
    }
    Ok(())
}

fn mkdir(path: &Path) -> Result<()> {
    fs::DirBuilder::new().mode(0o700).create(path)?;
    File::open(path.parent().ok_or("parent")?)?.sync_all()?;
    Ok(())
}

// Keep the local project overview outside Git. The worker builds branch
// documentation separately from the approved files, never from this label.
fn starter(project: &Path, name: &str) -> Result<()> {
    let path = project.join("README.md");
    let body = format!("# Project overview\n\n    {name}\n\nThe private working repository is in `checkout/`. Describe the first goal in the project conversation. You can plan and build locally before connecting GitHub.\n\n## OpenSpec\n\nEach generated branch documents its behavior, acceptance scenarios and relevant specifications in its README. Review interface examples using sample data.\n");
    match File::options()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)
    {
        Ok(mut file) => {
            file.write_all(body.as_bytes())?;
            file.sync_all()?;
        }
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
            let m = path.symlink_metadata()?;
            check(
                m.is_file()
                    && m.nlink() == 1
                    && m.uid() == rustix::process::geteuid().as_raw()
                    && m.len() == body.len() as u64
                    && fs::read(&path)? == body.as_bytes(),
            )?;
        }
        Err(e) => return Err(e.into()),
    }
    File::open(project)?.sync_all()?;
    Ok(())
}

fn create(
    db: &mut Connection,
    root: &Path,
    request: &Request,
    workspace: Option<&str>,
) -> Result<Value> {
    create_checked(db, root, request, workspace, |_, _| Ok(()))
}

fn create_checked(
    db: &mut Connection,
    root: &Path,
    request: &Request,
    workspace: Option<&str>,
    before_insert: impl FnOnce(&Connection, &str) -> Result<()>,
) -> Result<Value> {
    #[cfg(not(feature = "chat-session"))]
    let _ = before_insert;
    let (token, name, existing) = match request {
        Request::Create { key, name } => (key, name, None),
        Request::Bind {
            key,
            name,
            checkout,
            origin,
        } => (key, name, Some((checkout, origin))),
        _ => return Err("operation".into()),
    };
    label(name)?;
    key(token)?;
    let intent = digest(&serde_json::to_vec(request)?);
    let prior: Option<(String, String, bool)> = db
        .query_row(
            "SELECT id,intent,binding IS NOT NULL FROM project WHERE request_key=?",
            [token],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    #[cfg(feature = "workspace-work")]
    if hosted::enabled(db)? {
        check(prior.as_ref().is_some_and(|v| v.2))?;
    }
    let id = if let Some((id, saved, active)) = prior {
        check(intent == saved)?;
        #[cfg(feature = "chat-session")]
        if let Some(anchor) = workspace {
            workspace::member(db, anchor, &id)?;
        }
        if active {
            return open(db, &id);
        }
        check(existing.is_none())?;
        id
    } else {
        space(root)?;
        check(db.query_row("SELECT count(*) FROM project", [], |r| r.get::<_, i64>(0))? < 32)?;
        let id: String = db.query_row("SELECT lower(hex(randomblob(16)))", [], |r| r.get(0))?;
        let project = root.join(&id);
        let (checkout, origin) = if let Some((checkout, origin)) = existing {
            for path in std::iter::once(checkout).chain(origin.iter()) {
                let p = Path::new(path);
                check(!p.starts_with(root) && !root.starts_with(p))?;
            }
            (PathBuf::from(checkout), origin.clone())
        } else {
            let url = project.join("origin.git");
            let url = url.to_str().ok_or("path")?;
            repository::local_url(url)?;
            (project.join("checkout"), Some(url.to_owned()))
        };
        let tx = db.transaction()?;
        tx.execute(
            "INSERT INTO project(id,request_key,intent,name,checkout,origin) VALUES(?,?,?,?,?,?)",
            params![
                id,
                token,
                intent,
                name,
                checkout.to_str().ok_or("path")?,
                origin
            ],
        )?;
        #[cfg(not(feature = "chat-session"))]
        check(workspace.is_none())?;
        #[cfg(feature = "chat-session")]
        if let Some(anchor) = workspace {
            workspace::enroll(&tx, anchor, &id)?;
            before_insert(&tx, &id)?;
        }
        if existing.is_some() {
            let pin = repository::verify(&checkout, origin.as_deref())?;
            publish(&tx, &id, &pin)?;
            tx.commit()?;
            return open(db, &id);
        }
        tx.commit()?;
        id
    };

    // Intent precedes all filesystem writes. Never adopt an unexpected directory.
    key(&id)?;
    space(root)?;
    let project = root.join(&id);
    let checkout = project.join("checkout");
    let bare = project.join("origin.git");
    let stage: Option<String> = db.query_row(
        "SELECT stage FROM project WHERE id=? AND checkout=? AND origin=?",
        params![id, checkout.to_str(), bare.to_str()],
        |r| r.get(0),
    )?;
    let pin = if let Some(pin) = stage {
        pin
    } else {
        for path in [&project, &checkout, &checkout.join(".git"), &bare] {
            mkdir(path)?;
        }
        let pin = repository::stage_pin(&checkout, &bare)?;
        db.execute("UPDATE project SET stage=? WHERE id=?", params![pin, id])?;
        pin
    };
    let saved: Option<String> =
        db.query_row("SELECT candidate FROM project WHERE id=?", [&id], |r| {
            r.get(0)
        })?;
    let binding = if let Some(expected) = saved {
        check(repository::verify(&checkout, bare.to_str())? == expected)?;
        expected
    } else {
        let saved_origin: Option<String> =
            db.query_row("SELECT origin_pin FROM project WHERE id=?", [&id], |r| {
                r.get(0)
            })?;
        let origin_pin = if let Some(saved) = saved_origin {
            saved
        } else {
            let remote = repository::prepare_origin(&checkout, &bare, &pin)?;
            db.execute(
                "UPDATE project SET origin_pin=? WHERE id=?",
                params![remote, id],
            )?;
            remote
        };
        let observed = repository::provision(&checkout, &bare, &pin, &origin_pin)?;
        db.execute(
            "UPDATE project SET candidate=? WHERE id=?",
            params![observed, id],
        )?;
        observed
    };
    starter(&project, name)?;
    let tx = db.transaction()?;
    publish(&tx, &id, &binding)?;
    tx.commit()?;
    open(db, &id)
}

// Only the operator supplies the selection. Keep the IDs out of the reader
// command line and the user's access token out of the catalog service.
#[cfg(feature = "workspace-work")]
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DiscoverySelection {
    anchor: String,
    selection: ProjectAccess,
    expires_at: i64,
}

#[cfg(feature = "workspace-work")]
#[derive(Deserialize)]
#[serde(untagged)]
enum ProjectAccess {
    Fixed(Vec<String>),
    Workspace(String),
}

#[cfg(feature = "workspace-work")]
impl DiscoverySelection {
    fn load(path: &str) -> Result<Self> {
        use rustix::fs::OFlags;
        use std::io::Read;
        check(Path::new(path).is_absolute())?;
        let file = File::options()
            .read(true)
            .custom_flags((OFlags::NOFOLLOW | OFlags::NONBLOCK).bits() as i32)
            .open(path)?;
        let meta = file.metadata()?;
        check(
            meta.is_file()
                && meta.nlink() == 1
                && meta.len() <= 2048
                && (meta.uid() == 0 || meta.uid() == rustix::process::geteuid().as_raw())
                && matches!(meta.mode() & 0o7777, 0o400 | 0o440 | 0o600 | 0o640),
        )?;
        let mut data = Vec::new();
        file.take(2049).read_to_end(&mut data)?;
        check(data.len() as u64 == meta.len())?;
        let value: Self = serde_json::from_slice(&data)?;
        key(&value.anchor)?;
        match &value.selection {
            ProjectAccess::Fixed(ids) => check((1..=8).contains(&ids.len()))?,
            ProjectAccess::Workspace(mode) => check(matches!(
                mode.as_str(),
                "active_and_new" | "active_with_progress"
            ))?,
        }
        value.current()?;
        Ok(value)
    }

    fn fixed(&self) -> Result<&[String]> {
        match &self.selection {
            ProjectAccess::Fixed(ids) => Ok(ids),
            ProjectAccess::Workspace(_) => Err("fixed selection required".into()),
        }
    }

    fn current(&self) -> Result<()> {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?;
        check(i64::try_from(now.as_secs())? < self.expires_at)
    }
}

#[cfg(feature = "workspace-work")]
fn selected_projects(db: &Connection, anchor: &str, scope: &[String]) -> Result<Vec<Value>> {
    check((1..=8).contains(&scope.len()))?;
    let mut seen = std::collections::BTreeSet::new();
    let mut projects = Vec::new();
    for selected in scope {
        let (id, generation) = selected.split_once('@').ok_or("scope")?;
        check(seen.insert(id))?;
        workspace::member(db, anchor, id)?;
        check(workspace::trash_revision(db, id)?.to_string() == generation)?;
        let item = open(db, id)?;
        let name = item["name"].as_str().ok_or("name")?;
        label(name)?;
        projects.push(json!({"id":id,"name":name}));
    }
    Ok(projects)
}

#[cfg(all(feature = "workspace-work", feature = "private-discovery"))]
fn active_projects(db: &Connection, anchor: &str) -> Result<Vec<Value>> {
    // Snapshot membership under the same catalog lock as identity checks.
    // A restore is not a new project. Never silently re-enroll it.
    let mut ids = vec![anchor.to_owned()];
    if workspace::exists(db, "workspace_member")? {
        let mut q = db.prepare(
            "SELECT project FROM workspace_member WHERE anchor=? ORDER BY project LIMIT 257",
        )?;
        ids.extend(
            q.query_map([anchor], |r| r.get::<_, String>(0))?
                .collect::<rusqlite::Result<Vec<_>>>()?,
        );
    }
    check(ids.len() <= 257)?;
    let mut projects = Vec::new();
    for id in ids {
        key(&id)?;
        let revision = workspace::trash_revision(db, &id)?;
        check(revision >= 0)?;
        if revision != 0 {
            continue;
        }
        check(projects.len() < 33)?;
        workspace::member(db, anchor, &id)?;
        let item = open(db, &id)?;
        let name = item["name"].as_str().ok_or("name")?;
        label(name)?;
        projects.push(json!({"id":id,"name":name}));
    }
    Ok(projects)
}

#[cfg(all(feature = "workspace-work", feature = "private-discovery"))]
fn discovery(flag: &str, anchor: &str, args: &[String]) -> Result<Value> {
    let review = flag == "--discovery-review";
    let scope = if review {
        args
    } else {
        let (peer, scope) = args.split_first().ok_or("peer")?;
        let uid: u32 = peer.parse()?;
        check(
            uid != 0
                && rustix::net::sockopt::socket_peercred(io::stdin())?
                    .uid
                    .as_raw()
                    == uid,
        )?;
        scope
    };
    let selected = if flag == "--discovery-selected" {
        check(scope.is_empty())?;
        Some(DiscoverySelection::load(anchor)?)
    } else {
        None
    };
    let active = selected
        .as_ref()
        .is_some_and(|s| matches!(s.selection, ProjectAccess::Workspace(_)));
    let (anchor, scope) = match &selected {
        Some(s) if active => (s.anchor.as_str(), &[][..]),
        Some(s) => (s.anchor.as_str(), s.fixed()?),
        None => (anchor, scope),
    };
    check(active || (1..=8).contains(&scope.len()))?;
    // Only the progress reader accepts input. A closed write half means
    // discovery. The sole selector is exactly one canonical project ID.
    let detailed = selected.as_ref().is_some_and(
        |s| matches!(&s.selection, ProjectAccess::Workspace(m) if m == "active_with_progress"),
    );
    let mut target = String::new();
    if detailed {
        use rustix::net::sockopt::{set_socket_timeout, Timeout};
        use std::io::Read;
        set_socket_timeout(
            io::stdin(),
            Timeout::Recv,
            Some(std::time::Duration::from_secs(1)),
        )?;
        io::stdin().take(33).read_to_string(&mut target)?;
        if !target.is_empty() {
            key(&target)?;
        }
    }
    let (_lock, _, db, ready) = acquire_catalog(false, false, true, true)?;
    check(ready && work::enabled(&db, anchor)?)?;
    open(&db, anchor)?;
    if let Some(s) = selected.as_ref().filter(|_| active) {
        let projects = active_projects(&db, anchor)?;
        let mode = if detailed { "progress" } else { "active" };
        let binding = format!(
            "{mode}:{}",
            digest(format!("discovery-{mode}-v1\n{anchor}\n{}", s.expires_at).as_bytes())
        );
        if !target.is_empty() {
            if !projects.iter().any(|p| p["id"] == target) {
                // No identity or data. The probe requires a full bound Report.
                return Ok(json!({"denied":true}));
            }
            let view = work::project_progress(&db, &target)?;
            let snapshot = digest(&serde_json::to_vec(&view)?);
            s.current()?;
            return Ok(json!({"binding":binding,"snapshot":snapshot,"progress":view}));
        }
        s.current()?;
        return Ok(json!({"binding":binding,"projects":projects}));
    }
    if review {
        let mut pins = Vec::new();
        for id in scope {
            workspace::member(&db, anchor, id)?;
            pins.push(format!("{id}@{}", workspace::trash_revision(&db, id)?));
        }
        let projects = selected_projects(&db, anchor, &pins)?;
        return Ok(json!({"anchor":anchor,"projects":projects,"selection":pins}));
    }
    let projects = selected_projects(&db, anchor, scope)?;
    if let Some(s) = &selected {
        s.current()?;
        let binding = digest(
            format!(
                "discovery-v1\n{anchor}\n{}\n{}",
                s.expires_at,
                scope.join("\n")
            )
            .as_bytes(),
        );
        return Ok(json!({"binding":binding,"projects":projects}));
    }
    Ok(json!({"projects":projects}))
}

fn run() -> Result<(Value, usize)> {
    #[cfg(feature = "workspace-work")]
    if let Some(flag @ ("--association-status" | "--review-association" | "--associate-legacy")) =
        env::args().nth(1).as_deref()
    {
        check(env::args().count() == 2)?;
        return Ok((association::run(flag)?, 4096));
    }
    #[cfg(feature = "workspace-work")]
    if matches!(
        env::args().nth(1).as_deref(),
        Some("--enable-hosted" | "--hosted-broker")
    ) {
        return Ok((hosted::run(&env::args().skip(1).collect::<Vec<_>>())?, 4096));
    }
    #[cfg(all(feature = "workspace-work", feature = "private-discovery"))]
    if env::args().nth(1).as_deref() == Some("--mcp-intake") {
        return Ok((intake::serve()?, 8192));
    }
    #[cfg(all(feature = "workspace-work", feature = "private-discovery"))]
    if let [flag, anchor, args @ ..] = env::args().skip(1).collect::<Vec<_>>().as_slice() {
        if matches!(
            flag.as_str(),
            "--discovery-read" | "--discovery-selected" | "--discovery-review"
        ) {
            let reply = discovery(flag, anchor, args)?;
            let limit = if reply.get("progress").is_some() {
                progress::READ_LIMIT
            } else if reply["binding"]
                .as_str()
                .is_some_and(|b| b.starts_with("active:") || b.starts_with("progress:"))
            {
                8192
            } else {
                4096
            };
            return Ok((reply, limit));
        }
    }
    #[cfg(feature = "workspace-work")]
    if let [flag, anchor, repo, repository, alias, scope @ ..] =
        env::args().skip(1).collect::<Vec<_>>().as_slice()
    {
        if matches!(
            flag.as_str(),
            "--issue-inbox" | "--issue-inbox-discovery" | "--issue-inbox-selected"
        ) {
            let selection = match (flag.as_str(), scope) {
                ("--issue-inbox-selected", [path]) => Some(path.as_str()),
                ("--issue-inbox" | "--issue-inbox-discovery", []) => None,
                _ => return Err("scope".into()),
            };
            return Ok((
                inbox::control(
                    anchor,
                    repo.parse()?,
                    repository,
                    alias,
                    flag != "--issue-inbox",
                    selection,
                )?,
                8192,
            ));
        }
    }
    // Explicit local maintenance only. Reads and restores never modify a project.
    #[cfg(feature = "workspace-work")]
    if env::args_os().len() == 4 && env::args().nth(1).as_deref() == Some("--project-readme") {
        let anchor = env::args().nth(2).ok_or("anchor")?;
        let id = env::args().nth(3).ok_or("project")?;
        let (_lock, root, db, enabled) = acquire(false, false, true)?;
        check(enabled && work::enabled(&db, &anchor)?)?;
        open(&db, &anchor)?;
        workspace::member(&db, &anchor, &id)?;
        let project = open(&db, &id)?;
        let dir = root.join(&id);
        repository::directory(&dir)?;
        let (checkout,origin):(String,String)=db.query_row(
            "SELECT checkout,origin FROM project WHERE id=? AND stage IS NOT NULL AND candidate IS NOT NULL",
            [&id],|r|Ok((r.get(0)?,r.get(1)?)))?;
        check(
            dir.join("checkout") == Path::new(&checkout)
                && dir.join("origin.git") == Path::new(&origin),
        )?;
        space(&root)?;
        starter(&dir, project["name"].as_str().ok_or("name")?)?;
        return Ok((json!({"state":"documented"}), 8192));
    }
    #[cfg(feature = "workspace-work")]
    if matches!(
        env::args().nth(1).as_deref(),
        Some("--publication-control" | "--publication-admin")
    ) {
        let args: Vec<_> = env::args().collect();
        let admin = args[1] == "--publication-admin";
        check(args.len() == if admin { 3 } else { 4 })?;
        let result = work::implementation::commit::github::control(&args[2], args.get(3))?;
        // Only the assigned private publisher receives the tested app package.
        let limit = if !admin && result.get("application") == Some(&Value::Bool(true)) {
            256 * 1024
        } else {
            history::PAGE_BYTES
        };
        return Ok((result, limit));
    }
    #[cfg(feature = "workspace-work")]
    if env::args_os().len() == 3
        && env::args()
            .nth(1)
            .as_deref()
            .is_some_and(|s| matches!(s, "--planning-rehearsal" | "--import-plan"))
    {
        let anchor = env::args().nth(2).ok_or("anchor")?;
        return Ok((
            work::assisted::control(
                &anchor,
                env::args().nth(1).as_deref() == Some("--import-plan"),
            )?,
            history::PAGE_BYTES,
        ));
    }
    #[cfg(feature = "workspace-work")]
    if env::args_os().len() == 3 && env::args().nth(1).as_deref() == Some("--planner-control") {
        let anchor = env::args().nth(2).ok_or("anchor")?;
        return Ok((work::assisted::worker::run(&anchor)?, history::PAGE_BYTES));
    }
    #[cfg(feature = "conversation-build")]
    if env::args_os().len() == 3 {
        let anchor = env::args().nth(2).ok_or("anchor")?;
        match env::args().nth(1).as_deref() {
            Some("--utility-control") => {
                return Ok((work::assisted::worker::browser_utility(&anchor)?, 8192))
            }
            Some("--conversation-control") => {
                return Ok((work::assisted::worker::process(&anchor, true)?, 8192))
            }
            Some("--check-conversation") => {
                return Ok((
                    work::implementation::commit::program::conversation::build(&anchor)?,
                    8192,
                ))
            }
            _ => (),
        }
    }
    #[cfg(feature = "offline-program")]
    if env::args_os().len() == 3 && env::args().nth(1).as_deref() == Some("--program-control") {
        let anchor = env::args().nth(2).ok_or("anchor")?;
        return Ok((
            work::implementation::commit::program::control(&anchor)?,
            16384,
        ));
    }
    #[cfg(feature = "workspace-work")]
    if env::args_os().len() == 3 && env::args().nth(1).as_deref() == Some("--checked-preview") {
        let anchor = env::args().nth(2).ok_or("anchor")?;
        return Ok((
            work::implementation::commit::records::preview::control(&anchor)?,
            8192,
        ));
    }
    #[cfg(feature = "workspace-work")]
    if env::args_os().len() == 3 && env::args().nth(1).as_deref() == Some("--writing-control") {
        let anchor = env::args().nth(2).ok_or("anchor")?;
        return Ok((work::implementation::commit::writing(&anchor)?, 8192));
    }
    #[cfg(feature = "workspace-work")]
    if env::args_os().len() == 3 && env::args().nth(1).as_deref() == Some("--commit-control") {
        let anchor = env::args().nth(2).ok_or("anchor")?;
        return Ok((work::implementation::commit::control(&anchor)?, 8192));
    }
    #[cfg(feature = "chat-session")]
    if matches!(
        env::args().nth(1).as_deref(),
        Some("--workspace" | "--workspace-session")
    ) {
        return workspace::run().map(|v| (v, history::PAGE_BYTES));
    }
    #[cfg(feature = "chat-session")]
    if env::args_os().len() == 3 && env::args().nth(1).as_deref() == Some("--chat-session") {
        let id = env::args().nth(2).ok_or("project")?;
        let action = serde_json::from_slice(&input::read_frame(history::FRAME)?)?;
        let (_lock, root, mut db, enabled) = acquire(false, false, true)?;
        check(enabled)?;
        open(&db, &id)?;
        return Ok((
            dialog::owner(&mut db, &root, &id, action)?,
            history::PAGE_BYTES,
        ));
    }
    #[cfg(feature = "browser-plan")]
    if env::args_os().len() == 3 && env::args().nth(1).as_deref() == Some("--browser-turn") {
        let id = env::args().nth(2).ok_or("project")?;
        let action = serde_json::from_slice(&input::read_frame(history::FRAME)?)?;
        let (_lock, root, mut db, enabled) = acquire(false, false, true)?;
        check(enabled)?;
        open(&db, &id)?;
        return Ok((
            browser::owner(&mut db, &root, &id, action)?,
            history::PAGE_BYTES,
        ));
    }
    #[cfg(feature = "sdk-chat")]
    if env::args_os().len() == 3 {
        if let Some(mode @ ("--sdk-once" | "--sdk-worker")) = env::args().nth(1).as_deref() {
            let id = env::args().nth(2).ok_or("project")?;
            return replay::worker(&id, mode == "--sdk-worker").map(|v| (v, 8192));
        }
    }
    #[cfg(feature = "project-execution")]
    if env::args_os().len() == 2
        && env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--supervise"))
    {
        return supervise(|| Ok(locked(Request::Supervised, true)?.0 != false));
    }
    #[cfg(feature = "workspace-work")]
    if let [flag, anchor, task] = env::args().skip(1).collect::<Vec<_>>().as_slice() {
        if flag == "--collection-once" {
            key(anchor)?;
            check(task.len() == 64 && task.bytes().all(|c| c.is_ascii_hexdigit()))?;
            let (_lock, root, mut db, ready) = acquire(false, false, true)?;
            check(ready && work::enabled(&db, anchor)?)?;
            let advanced =
                work::implementation::commit::collection::step(&mut db, &root, anchor, Some(task))?;
            return Ok((json!({"advanced":advanced}), 128));
        }
    }
    #[cfg(feature = "workspace-work")]
    if env::args_os().len() == 3 && env::args().nth(1).as_deref() == Some("--workspace-worker") {
        let anchor = env::args().nth(2).ok_or("project")?;
        key(&anchor)?;
        return supervise(|| work::step(&anchor));
    }
    #[cfg(feature = "offline-chat")]
    if env::args_os().len() == 3 && env::args().nth(1).as_deref() == Some("--offline-chat") {
        let id = env::args().nth(2).ok_or("project")?;
        let action = serde_json::from_slice(&input::read_frame(LIMIT)?)?;
        return locked(Request::Chat { id, action }, true);
    }
    check(env::args_os().len() == 1)?;
    let bytes = input::read_frame(history::FRAME)?;
    let request: Request = serde_json::from_slice(&bytes)?;
    let conversation = matches!(request, Request::Conversation { .. });
    #[cfg(feature = "provider-replay")]
    let conversation = conversation || matches!(request, Request::Replay { .. });
    #[cfg(feature = "project-changes")]
    let conversation = conversation || matches!(request, Request::Change { .. });
    check(conversation || bytes.len() <= LIMIT)?;
    #[cfg(feature = "project-execution")]
    if matches!(request, Request::Work {}) {
        // Each step takes a fresh lease, so other clients can inspect or
        // cancel between steps. There is no schedule or resident listener.
        let mut steps = 0;
        while steps < 32 {
            let (result, _) = locked(Request::Work {}, true)?;
            if result == false {
                break;
            }
            steps += 1;
        }
        return Ok((json!({"steps":steps,"limit_reached":steps==32}), 8192));
    }
    #[cfg(feature = "project-execution")]
    let conversation = conversation
        || matches!(
            request,
            Request::Assignment { .. } | Request::Schedule { .. }
        );
    locked(request, conversation)
}

fn acquire(
    init: bool,
    enable: bool,
    conversation: bool,
) -> Result<(File, PathBuf, Connection, bool)> {
    acquire_catalog(init, enable, conversation, false)
}

fn acquire_catalog(
    init: bool,
    enable: bool,
    conversation: bool,
    read_only: bool,
) -> Result<(File, PathBuf, Connection, bool)> {
    let root = env::current_dir()?;
    let lock = File::open(&root)?;
    // Serialize short-lived conversation clients without changing fail-fast catalog operations.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    loop {
        match flock(&lock, FlockOperation::NonBlockingLockExclusive) {
            Ok(()) => break,
            Err(rustix::io::Errno::AGAIN)
                if conversation && std::time::Instant::now() < deadline =>
            {
                std::thread::sleep(std::time::Duration::from_millis(10))
            }
            Err(e) => return Err(e.into()),
        }
    }
    let mut db = catalog(&root, init, read_only)?;
    let enabled = history::attach(&mut db, &root, enable)?;
    if read_only {
        check(
            enabled
                && db.is_readonly(rusqlite::DatabaseName::Main)?
                && db.is_readonly(rusqlite::DatabaseName::Attached("guard"))?,
        )?;
        db.execute_batch("PRAGMA query_only=ON")?;
    }
    Ok((lock, root, db, enabled))
}

fn locked(request: Request, conversation: bool) -> Result<(Value, usize)> {
    let (_lock, root, mut db, enabled) = acquire(
        matches!(request, Request::Init),
        matches!(request, Request::EnableHistory),
        conversation,
    )?;
    let reply = match request {
        #[cfg(feature = "workspace-work")]
        Request::EnableWorkspaceWork { id } => work::enable(&mut db, &root, &id),
        Request::EnableHistory => Ok(json!({"state":"enabled"})),
        #[cfg(feature = "provider-replay")]
        Request::EnableReplay => {
            check(enabled)?;
            replay::enable(&mut db, &root)
        }
        #[cfg(feature = "provider-replay")]
        Request::Replay { id, action } => {
            check(enabled)?;
            open(&db, &id)?;
            replay::apply(&mut db, &root, &id, action)
        }
        #[cfg(feature = "project-changes")]
        Request::EnableChanges => {
            check(enabled)?;
            changes::enable(&mut db, &root)
        }
        #[cfg(feature = "project-changes")]
        Request::Change { id, change, action } => {
            check(enabled)?;
            open(&db, &id)?;
            changes::apply(&mut db, &root, &id, &change, action)
        }
        #[cfg(feature = "project-execution")]
        Request::EnableSchedules {} => {
            check(enabled)?;
            schedule::enable(&mut db, &root)
        }
        #[cfg(feature = "project-execution")]
        Request::Schedule { id, action } => schedule::apply(&mut db, &root, &id, action),
        #[cfg(feature = "project-execution")]
        Request::Supervised => {
            check(schedule::enabled(&db)?)?;
            Ok(json!(execution::step(&mut db, &root)?))
        }
        #[cfg(feature = "project-execution")]
        Request::EnableExecution {} => {
            check(enabled)?;
            execution::enable(&mut db, &root)
        }
        #[cfg(feature = "project-execution")]
        Request::Assignment { id, task, action } => {
            check(enabled)?;
            execution::apply(&mut db, &root, &id, &task, action)
        }
        #[cfg(feature = "project-execution")]
        Request::Work {} => Ok(json!(execution::step(&mut db, &root)?)),
        #[cfg(feature = "offline-chat")]
        Request::Chat { id, action } => {
            check(enabled)?;
            let project = open(&db, &id)?;
            replay::chat(&mut db, &root, &id, project["name"].clone(), action)
        }
        Request::Conversation { id, action } => {
            check(enabled)?;
            open(&db, &id)?;
            history::apply(&mut db, &root, &id, action)
        }
        Request::Init => Ok(json!({"state":"initialized"})),
        Request::Create { .. } | Request::Bind { .. } => create(&mut db, &root, &request, None),
        Request::Status { key: token } => {
            key(&token)?;
            #[cfg(feature = "workspace-work")]
            if let Some(info) = hosted::receipt(&db, &token)? {
                return Ok((info, 4096));
            }
            let row: Option<(String, bool)> = db
                .query_row(
                    "SELECT id,binding IS NOT NULL FROM project WHERE request_key=?",
                    [token],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            match row {
                None => Ok(json!({"state":"missing"})),
                Some((_, false)) => Ok(json!({"state":"pending"})),
                Some((id, true)) => open(&db, &id),
            }
        }
        Request::Open { id } => open(&db, &id),
        Request::Rename { id, revision, name } => {
            label(&name)?;
            open(&db, &id)?;
            space(&root)?;
            check(
                db.execute(
                    "UPDATE project SET name=?,revision=revision+1 WHERE id=? AND revision=?",
                    params![name, id, revision],
                )? == 1,
            )?;
            open(&db, &id)
        }
        Request::List => {
            let mut stmt = db.prepare(
                "SELECT id,name FROM project WHERE binding IS NOT NULL ORDER BY id LIMIT 32",
            )?;
            let rows = stmt.query_map([], |r| {
                Ok(json!({"id":r.get::<_,String>(0)?,"name":r.get::<_,String>(1)?}))
            })?;
            Ok(
                json!({"state":"unverified_index","items":rows.collect::<rusqlite::Result<Vec<_>>>()?}),
            )
        }
    }?;
    Ok((
        reply,
        if conversation {
            history::PAGE_BYTES
        } else {
            8192
        },
    ))
}

// Started and restarted by an independent supervisor. No listening socket
// or lock across sleeps. Only the explicitly upgraded catalog is eligible.
#[cfg(feature = "project-execution")]
fn supervise(mut next: impl FnMut() -> Result<bool>) -> Result<(Value, usize)> {
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    };
    let stop = Arc::new(AtomicBool::new(false));
    for signal in [signal_hook::consts::SIGTERM, signal_hook::consts::SIGINT] {
        signal_hook::flag::register(signal, Arc::clone(&stop))?;
    }
    while !stop.load(Ordering::Relaxed) {
        for _ in 0..32 {
            if stop.load(Ordering::Relaxed) || !next()? {
                break;
            }
        }
        if !stop.load(Ordering::Relaxed) {
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    }
    Ok((json!({"state":"stopped"}), 8192))
}

fn main() {
    let result = run().and_then(|(v, limit)| {
        let mut data = serde_json::to_vec(&v)?;
        data.push(b'\n');
        check(data.len() <= limit)?;
        io::stdout().lock().write_all(&data)?;
        Ok(())
    });
    if result.is_err() {
        eprintln!("project catalog request refused or incomplete");
        std::process::exit(1);
    }
}
