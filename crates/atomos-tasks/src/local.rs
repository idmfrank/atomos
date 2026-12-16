//! Durable, explicitly scoped local actions. No planner or administrative API.
use crate::worker::{
    Clock, Command, Envelope, Handle, Response, ServiceError, Worker, CHANNEL_CAP,
};
use crate::{
    charge, fail, params, task, token, transition, unresolved, Error, Result, Runtime, State, Task,
    MAX_ACTIONS, MAX_PENDING,
};
use atomos_tools::{digest, Budget, Limits, Output, Request, Workspace};
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    fs,
    io::{Read, Write},
    os::{
        fd::{AsFd, AsRawFd},
        unix::fs::MetadataExt,
    },
    path::{Path, PathBuf},
    process::{Child, ChildStderr, ChildStdin, ChildStdout, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    thread,
    time::{Duration, Instant},
};

mod registry;
mod report;
mod schedule;
mod scripted;
pub use schedule::{occurrence_key, ScheduleCommand, ScheduleSpec};
#[cfg(feature = "local-tools-tests")]
pub use registry::shortfall;
pub use registry::{ReportProcedure, SAMPLE_GOAL};
use report::Route;
pub use report::ReportAudit;
pub use scripted::{MockScenario, MockTrace};

const LOCAL_DEADLINE_MS: i64 = 5000;
pub const POLICY: &str = "local-worker-v1";

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub workspace: PathBuf,
    pub binary: PathBuf,
    pub max_bytes: u64,
    pub max_entries: usize,
    pub reserve_bytes: u64,
}
impl std::fmt::Debug for Config {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("LocalConfig(<private>)")
    }
}
#[derive(Clone)]
struct Scope {
    config: Config,
    binding: String,
    binary_stamp: String,
    root_identity: (u64, u64),
}
fn stamp(m: &fs::Metadata) -> String {
    format!(
        "{}:{}:{}:{}:{}:{}:{}:{}:{}:{}",
        m.dev(),
        m.ino(),
        m.len(),
        m.mtime(),
        m.mtime_nsec(),
        m.ctime(),
        m.ctime_nsec(),
        m.mode(),
        m.nlink(),
        m.uid()
    )
}
fn budget() -> Result<Budget> {
    Budget::new(Arc::new(AtomicBool::new(false)), Duration::from_secs(4))
        .map_err(|_| Error::Invalid)
}
fn workspace_role(root: &Path, home: &Path) -> Result<()> {
    let ssh = home.join(".ssh");
    if home.starts_with(root) || root.starts_with(&ssh) || ssh.starts_with(root) {
        return Err(Error::Invalid);
    }
    Ok(())
}
fn owner_home() -> Result<PathBuf> {
    let uid = rustix::process::getuid().as_raw();
    let mut data = String::new();
    fs::File::open("/etc/passwd")?
        .take(1048577)
        .read_to_string(&mut data)?;
    if data.len() > 1048576 {
        return Err(Error::Invalid);
    }
    for line in data.lines() {
        let fields: Vec<_> = line.split(':').collect();
        if fields.len() == 7 && fields[2].parse::<u32>().ok() == Some(uid) {
            let home = PathBuf::from(fields[5]);
            return if home.is_absolute() {
                Ok(home)
            } else {
                Err(Error::Invalid)
            };
        }
    }
    Err(Error::Invalid)
}
impl Scope {
    fn open(config: Config) -> Result<Self> {
        workspace_role(&config.workspace, &owner_home()?)?;
        let limits = Limits {
            bytes: config.max_bytes,
            entries: config.max_entries,
            reserve_bytes: config.reserve_bytes,
        };
        let w = Workspace::open(&config.workspace, limits).map_err(|_| Error::Invalid)?;
        w.execute(Request::List { path: ".".into() }, &budget()?)
            .map_err(|_| Error::Invalid)?;
        // Binary/configuration are trusted operator input; never request parameters.
        atomos_tools::check_local_filesystem(&config.binary).map_err(|_| Error::Invalid)?;
        if !config.binary.is_absolute()
            || config.binary.components().any(|p| {
                matches!(
                    p,
                    std::path::Component::ParentDir | std::path::Component::CurDir
                )
            })
        {
            return Err(Error::Invalid);
        }
        let fd = rustix::fs::openat2(
            rustix::fs::CWD,
            &config.binary,
            rustix::fs::OFlags::RDONLY | rustix::fs::OFlags::CLOEXEC | rustix::fs::OFlags::NONBLOCK,
            rustix::fs::Mode::empty(),
            rustix::fs::ResolveFlags::NO_SYMLINKS | rustix::fs::ResolveFlags::NO_MAGICLINKS,
        )
        .map_err(|_| Error::Invalid)?;
        let mut admitted = fs::File::from(fd);
        let m = admitted.metadata()?;
        let binary_stamp = stamp(&m);
        if !m.is_file()
            || m.nlink() != 1
            || m.mode() & 0o6022 != 0
            || m.len() > 16 * 1024 * 1024
            || (m.uid() != 0 && m.uid() != fs::metadata("/proc/self")?.uid())
        {
            return Err(Error::Invalid);
        }
        let mut bytes = Vec::new();
        (&mut admitted)
            .take(16 * 1024 * 1024 + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() > 16 * 1024 * 1024
            || !bytes.starts_with(b"\x7fELF")
            || stamp(&admitted.metadata()?) != binary_stamp
        {
            return Err(Error::Conflict);
        }
        let binary = digest(&bytes);
        let m = fs::metadata(&config.workspace)?;
        let binding=json!({"config":config,"device":m.dev(),"inode":m.ino(),"binary":binary,"policy":atomos_tools::POLICY}).to_string();
        if binding.len() > 8192 {
            return Err(Error::Invalid);
        }
        Ok(Self {
            config,
            binding,
            binary_stamp,
            root_identity: (m.dev(), m.ino()),
        })
    }
    fn check(&self) -> Result<()> {
        atomos_tools::check_local_filesystem(&self.config.binary).map_err(|_| Error::Invalid)?;
        let binary = fs::symlink_metadata(&self.config.binary)?;
        let root = fs::symlink_metadata(&self.config.workspace)?;
        if stamp(&binary) != self.binary_stamp
            || !root.is_dir()
            || (root.dev(), root.ino()) != self.root_identity
            || root.mode() & 0o077 != 0
        {
            return Err(Error::Conflict);
        }
        Ok(())
    }
    fn workspace(&self) -> Result<Workspace> {
        self.check()?;
        Workspace::open(
            &self.config.workspace,
            Limits {
                bytes: self.config.max_bytes,
                entries: self.config.max_entries,
                reserve_bytes: self.config.reserve_bytes,
            },
        )
        .map_err(|_| Error::Invalid)
    }
    fn absent(&self, path: &str) -> Result<()> {
        match self
            .workspace()?
            .execute(Request::Read { path: path.into() }, &budget()?)
        {
            Err(atomos_tools::Error::Missing) => Ok(()),
            _ => Err(Error::Conflict),
        }
    }
    fn file_hash(&self, path: &str, sha: &str) -> Result<()> {
        match self
            .workspace()?
            .execute(Request::Read { path: path.into() }, &budget()?)
            .map_err(|_| Error::Ambiguous)?
        {
            Output::Text { sha256, .. } if sha256 == sha => Ok(()),
            _ => Err(Error::Conflict),
        }
    }
    fn recovery(&self, name: &str, sha: &str) -> Result<()> {
        if self
            .workspace()?
            .recovery_digest(name, &budget()?)
            .map_err(|_| Error::Ambiguous)?
            != sha
        {
            return Err(Error::Conflict);
        }
        Ok(())
    }
    fn preflight(&self, req: &Request) -> Result<()> {
        match req {
            Request::Create { path, .. } => self.absent(path),
            Request::Mkdir { path } => match self
                .workspace()?
                .execute(Request::List { path: path.clone() }, &budget()?)
            {
                Err(atomos_tools::Error::Missing) => Ok(()),
                _ => Err(Error::Conflict),
            },
            Request::Replace {
                path,
                expected_sha256,
                ..
            }
            | Request::Trash {
                path,
                expected_sha256,
            } => self.file_hash(path, expected_sha256),
            Request::Move {
                path,
                destination,
                expected_sha256,
            } => {
                self.file_hash(path, expected_sha256)?;
                self.absent(destination)
            }
            Request::Restore {
                recovery,
                destination,
                expected_sha256,
            } => {
                self.recovery(recovery, expected_sha256)?;
                self.absent(destination)
            }
            _ => {
                self.check()?;
                Ok(())
            }
        }
    }
    fn verify(&self, req: &Request, receipt: &str) -> Result<()> {
        let wire: Value = serde_json::from_str(receipt).map_err(|_| Error::Invalid)?;
        if wire.get("ok") != Some(&Value::Bool(true))
            || wire.get("policy").and_then(Value::as_str) != Some(atomos_tools::POLICY)
            || wire.as_object().map(|o| o.len()) != Some(3)
        {
            return Err(Error::Ambiguous);
        }
        let out = wire.get("output").ok_or(Error::Ambiguous)?;
        let expected = match req {
            Request::Create { path, text } => {
                let current = self
                    .workspace()?
                    .execute(Request::Read { path: path.clone() }, &budget()?)
                    .map_err(|_| Error::Ambiguous)?;
                match current {
                    Output::Text {
                        text: actual,
                        sha256,
                    } if actual == *text && sha256 == digest(text.as_bytes()) => {}
                    _ => return Err(Error::Ambiguous),
                }
                json!({"result":"changed","sha256":digest(text.as_bytes()),"recovery":null})
            }
            Request::Replace {
                path,
                text,
                expected_sha256,
            } => {
                self.file_hash(path, &digest(text.as_bytes()))?;
                let token = out
                    .get("recovery")
                    .and_then(Value::as_str)
                    .ok_or(Error::Ambiguous)?;
                if !token.ends_with(".bak") {
                    return Err(Error::Ambiguous);
                }
                self.recovery(token, expected_sha256)?;
                json!({"result":"changed","sha256":digest(text.as_bytes()),"recovery":token})
            }
            Request::Move {
                path,
                destination,
                expected_sha256,
            } => {
                self.file_hash(destination, expected_sha256)?;
                self.absent(path)?;
                json!({"result":"changed","sha256":expected_sha256,"recovery":null})
            }
            Request::Trash {
                path,
                expected_sha256,
            } => {
                self.absent(path)?;
                let token = out
                    .get("recovery")
                    .and_then(Value::as_str)
                    .ok_or(Error::Ambiguous)?;
                if !token.ends_with(".trash") {
                    return Err(Error::Ambiguous);
                }
                self.recovery(token, expected_sha256)?;
                json!({"result":"changed","sha256":expected_sha256,"recovery":token})
            }
            Request::Restore {
                recovery,
                destination,
                expected_sha256,
            } => {
                self.file_hash(destination, expected_sha256)?;
                if !matches!(
                    self.workspace()?.recovery_digest(recovery, &budget()?),
                    Err(atomos_tools::Error::Missing)
                ) {
                    return Err(Error::Ambiguous);
                }
                json!({"result":"changed","sha256":expected_sha256,"recovery":null})
            }
            Request::Mkdir { path } => {
                self.workspace()?
                    .execute(Request::List { path: path.clone() }, &budget()?)
                    .map_err(|_| Error::Ambiguous)?;
                json!({"result":"changed","sha256":null,"recovery":null})
            }
            Request::Inspect {} => {
                let actual = self
                    .workspace()?
                    .execute(Request::Inspect {}, &budget()?)
                    .map_err(|_| Error::Ambiguous)?;
                let actual = serde_json::to_value(actual).map_err(|_| Error::Invalid)?;
                if out.as_object().map(|o| o.len()) != Some(6)
                    || out.get("result").and_then(Value::as_str) != Some("inspection")
                    || out.get("workspace_total_bytes") != actual.get("workspace_total_bytes")
                    || out.get("memory_total_kib") != actual.get("memory_total_kib")
                    || out
                        .get("workspace_available_bytes")
                        .and_then(Value::as_u64)
                        .zip(out.get("workspace_total_bytes").and_then(Value::as_u64))
                        .is_none_or(|(a, b)| a > b)
                    || out
                        .get("memory_available_kib")
                        .and_then(Value::as_u64)
                        .zip(out.get("memory_total_kib").and_then(Value::as_u64))
                        .is_none_or(|(a, b)| a > b)
                    || out
                        .get("cpu_ticks")
                        .and_then(Value::as_array)
                        .is_none_or(|v| {
                            v.is_empty() || v.len() > 10 || v.iter().any(|x| x.as_u64().is_none())
                        })
                {
                    return Err(Error::Ambiguous);
                }
                return Ok(());
            }
            _ => serde_json::to_value(
                self.workspace()?
                    .execute(req.clone(), &budget()?)
                    .map_err(|_| Error::Ambiguous)?,
            )
            .map_err(|_| Error::Invalid)?,
        };
        if *out != expected {
            return Err(Error::Ambiguous);
        }
        Ok(())
    }
}
pub(crate) fn request(req: &Request) -> Result<String> {
    fn path(p: &str) -> Result<()> {
        atomos_tools::validate_path(p).map_err(|_| Error::Invalid)
    }
    fn sha(s: &str) -> Result<()> {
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
    fn text(s: &str) -> Result<()> {
        if s.len() > 8192 {
            Err(Error::Invalid)
        } else {
            Ok(())
        }
    }
    match req {
        Request::Initialize {} => return Err(Error::Invalid),
        Request::Inspect {} | Request::SampleReport {} => {}
        Request::Read { path: p } | Request::Mkdir { path: p } => path(p)?,
        Request::List { path: p } => {
            if p != "." {
                path(p)?
            }
        }
        Request::Find { name_contains: s } => {
            if s.is_empty()
                || s.len() > 64
                || !s
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
            {
                return Err(Error::Invalid);
            }
        }
        Request::Create { path: p, text: t } => {
            path(p)?;
            text(t)?
        }
        Request::Replace {
            path: p,
            text: t,
            expected_sha256: s,
        } => {
            path(p)?;
            text(t)?;
            sha(s)?
        }
        Request::Move {
            path: p,
            destination: d,
            expected_sha256: s,
        } => {
            path(p)?;
            path(d)?;
            sha(s)?
        }
        Request::Trash {
            path: p,
            expected_sha256: s,
        } => {
            path(p)?;
            sha(s)?
        }
        Request::Restore {
            recovery: r,
            destination: d,
            expected_sha256: s,
        } => {
            path(d)?;
            sha(s)?;
            let (name, ext) = r.split_once('.').ok_or(Error::Invalid)?;
            if name.len() != 32
                || !name.bytes().all(|b| b.is_ascii_hexdigit())
                || !matches!(ext, "bak" | "trash")
            {
                return Err(Error::Invalid);
            }
        }
    }
    let s = serde_json::to_string(req).map_err(|_| Error::Invalid)?;
    if s.len() > 65536 {
        return Err(Error::Invalid);
    }
    Ok(s)
}

impl Runtime {
    fn local_submit(
        &mut self,
        key: &str,
        goal: &str,
        req: &Request,
        scope: &Scope,
        now: i64,
    ) -> Result<Task> {
        self.submit_plan(key, goal, req, Route::Direct, scope, now)
    }

    fn submit_plan(
        &mut self,
        key: &str,
        goal: &str,
        req: &Request,
        route: Route,
        scope: &Scope,
        now: i64,
    ) -> Result<Task> {
        if !self.local_schema {
            return Err(Error::State);
        }
        token(key, 128)?;
        if key.starts_with("scheduled:") != matches!(route, Route::Scheduled(..)) {
            return Err(Error::Invalid);
        }
        if goal.trim().is_empty()
            || goal.len() > 8192
            || goal
                .chars()
                .any(|c| c.is_control() && !matches!(c, '\n' | '\t'))
        {
            return Err(Error::Invalid);
        }
        let wire = request(req)?;
        let report = registry::SAMPLE_REPORT.accepts(req);
        if route != Route::Direct && !report {
            return Err(Error::Invalid);
        }
        self.write(now, |c| {
            let prior: Option<i64> = c
                .query_row("SELECT id FROM task WHERE submission_key=?1", [key], |r| r.get(0))
                .optional()?;
            if let Some(id) = prior {
                let existing = task(c, id)?;
                let plan: Option<(String, String)> = c
                    .query_row(
                        "SELECT binding,request FROM local_plan WHERE task_id=?1",
                        [id],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .optional()?;
                let (binding, original) = plan.ok_or(Error::Conflict)?;
                if existing.goal != goal || original != wire {
                    return Err(Error::Conflict);
                }
                if binding != scope.binding {
                    if !report {
                        return Err(Error::Conflict);
                    }
                    let audit = report::validate(c, &existing, scope, &binding)?;
                    if !route.matches(&audit) {
                        return Err(Error::Conflict);
                    }
                } else if route != Route::Direct {
                    // A legacy unbound report cannot acquire a new route.
                    return Err(Error::Conflict);
                }
                return Ok(existing);
            }
            let pending: i64 = c.query_row(
                "SELECT count(*) FROM task WHERE state IN ('queued','waiting_approval','interrupted')",
                [],
                |r| r.get(0),
            )?;
            if pending >= MAX_PENDING {
                return Err(Error::Capacity);
            }
            c.execute(
                "INSERT INTO task(submission_key,goal,state) VALUES(?1,?2,'queued')",
                params![key, goal],
            )?;
            let id = c.last_insert_rowid();
            let (binding, allowed) = if report {
                report::issue(c, id, scope, route)?
            } else {
                (scope.binding.clone(), true)
            };
            c.execute("INSERT INTO local_plan VALUES(?1,?2,?3)", params![id, binding, wire])?;
            if let Route::Scheduled(generation, slot) = route {
                schedule::record(c, generation, slot, id)?;
            }
            if !allowed {
                // Persist the refusal under this key without making the task runnable.
                fail(c, id, "fixture_mismatch", now)?;
            } else {
                transition(c, id, State::Queued, now)?;
            }
            task(c, id)
        })
    }
    fn recorded_summary(&self, id: i64) -> Result<Value> {
        if !self.is_local(id)? {
            return Err(Error::State);
        }
        let wire: String = self.conn.query_row(
            "SELECT request FROM local_plan WHERE task_id=?1",
            [id],
            |r| r.get(0),
        )?;
        let request: Value = serde_json::from_str(&wire).map_err(|_| Error::Invalid)?;
        let op = request
            .get("op")
            .and_then(Value::as_str)
            .ok_or(Error::Invalid)?;
        if op.is_empty()
            || op.len() > 32
            || !op.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
        {
            return Err(Error::Invalid);
        }
        if op == "sample_report" {
            if let Some(trace) = report::saved(&self.conn, id)?.and_then(|audit| audit.mock) {
                let explanation = trace.explanation().ok_or(Error::Conflict)?;
                return Ok(json!({
                    "op":op, "route":"mock", "model_calls":0,
                    "simulated_explanation":explanation
                }));
            }
            return Ok(json!({"op":op,"route":"local","model_calls":0}));
        }
        let mut summary = json!({"op":op});
        for (field, max) in [("path", 256), ("destination", 256), ("name_contains", 64)] {
            if let Some(value) = request.get(field) {
                let value = value.as_str().ok_or(Error::Invalid)?;
                if value.len() > max {
                    return Err(Error::Invalid);
                }
                summary[field] = Value::String(value.into());
            }
        }
        Ok(summary)
    }
    fn is_report_plan(&self, id: i64) -> Result<bool> {
        let wire = request(&Request::SampleReport {})?;
        Ok(self.conn.query_row(
            "SELECT binding GLOB 'report:*' OR request=?2 FROM local_plan WHERE task_id=?1",
            params![id, wire],
            |r| r.get(0),
        )?)
    }
    fn plan(&self, id: i64, scope: &Scope) -> Result<Request> {
        if !self.is_local(id)? {
            return Err(Error::State);
        }
        let (binding, wire): (String, String) = self.conn.query_row(
            "SELECT binding,request FROM local_plan WHERE task_id=?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let req = serde_json::from_str(&wire).map_err(|_| Error::Invalid)?;
        request(&req)?;
        if registry::SAMPLE_REPORT.accepts(&req) {
            // No implicit upgrade of a pre-policy request into a new grant.
            let audit = report::validate(&self.conn, &self.get(id)?, scope, &binding)?;
            if audit.procedure.is_some() {
                scope.check().map_err(|_| Error::Conflict)?;
            }
            if audit.decision != "allow" {
                return Err(Error::Conflict);
            }
        } else if binding != scope.binding {
            return Err(Error::Conflict);
        }
        Ok(req)
    }
    fn local_prepare(&mut self, id: i64, now: i64) -> Result<i64> {
        self.write(now,|c|{
   let t=task(c,id)?;if t.state!=State::Running || unresolved(c,id)?!=0{return Err(Error::State)}
   if charge(c,id,now)? || t.dispatches>=MAX_ACTIONS {fail(c,id,"task_time",now)?;return Ok(0)}
   if t.dispatches!=0 {return Err(Error::Ambiguous)}
   c.execute("INSERT INTO action(task_id,kind,item,argument,expected,state,intent_time) VALUES(?1,'tool','local-file',0,0,'prepared',?2)",params![id,now])?;
   let aid=c.last_insert_rowid();c.execute("UPDATE task SET dispatches=dispatches+1 WHERE id=?1",[id])?;Ok(aid)
  }).and_then(|a|if a==0{Err(Error::Budget)}else{Ok(a)})
    }
    fn report_proof(&self, id: i64, scope: &Scope, now: i64) -> Result<Response> {
        scope.check()?;
        let task = self.get(id)?;
        if task.state != State::Completed || task.dispatches != 1
            || !matches!(self.plan(id, scope)?, Request::SampleReport {})
        {
            return Err(Error::State);
        }
        let audit = report::saved(&self.conn, id)?.ok_or(Error::Invalid)?;
        if audit.mock.is_some() || audit.decision != "allow" {
            return Err(Error::Conflict);
        }
        let (completed_ms, saved): (i64, String) = self.conn.query_row(
            "SELECT e.time, r.output FROM action a
             JOIN local_receipt r ON r.action_id=a.id
             JOIN event e ON e.task_id=a.task_id AND e.state='completed'
             WHERE a.task_id=?1 AND a.kind='tool' AND a.state='verified'
             AND a.intent_time <= e.time AND e.time <= ?2",
            params![id, now],
            |row| Ok((row.get(0)?, row.get(1)?)),
        ).optional()?.ok_or(Error::Ambiguous)?;
        let wire: Value = serde_json::from_str(&saved).map_err(|_| Error::Invalid)?;
        if wire != json!({"ok":true, "policy":atomos_tools::POLICY, "output":{
            "result":"sample_report", "status":"Failed",
            "evidence":"Expected 12 records, received 9."
        }}) {
            return Err(Error::Ambiguous);
        }
        let binding = digest(json!([audit.agent, id, completed_ms, saved]).to_string().as_bytes());
        Ok(Response::ReportProof { binding, completed_ms, checked_ms: now })
    }

    fn receipt(&self, id: i64) -> Result<Option<String>> {
        if !self.healthy {
            return Err(Error::Unhealthy);
        }
        if !self.is_local(id)? {
            return Err(Error::State);
        }
        Ok(self.conn.query_row("SELECT output FROM local_receipt JOIN action ON action.id=action_id WHERE task_id=?1",[id],|r|r.get(0)).optional()?)
    }
    fn local_dispatch_allowed(&self, id: i64, aid: i64, now: i64) -> Result<()> {
        if !self.healthy || self.get(id)?.state != State::Running {
            return Err(Error::State);
        }
        let (state, intent): (String, i64) = self.conn.query_row(
            "SELECT state,intent_time FROM action WHERE id=?1 AND task_id=?2",
            params![aid, id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        if state != "prepared" || now < intent || now - intent >= LOCAL_DEADLINE_MS {
            return Err(Error::Budget);
        }
        Ok(())
    }
    fn save_receipt(&mut self, id: i64, aid: i64, out: &str, now: i64) -> Result<()> {
        self.local_dispatch_allowed(id, aid, now)?;
        self.write(now, |c| {
            if task(c, id)?.state != State::Running {
                return Err(Error::State);
            }
            let state: String = c.query_row(
                "SELECT state FROM action WHERE id=?1 AND task_id=?2",
                params![aid, id],
                |r| r.get(0),
            )?;
            if state != "prepared" {
                return Err(Error::State);
            }
            c.execute("INSERT INTO local_receipt VALUES(?1,?2)", params![aid, out])?;
            Ok(())
        })
    }
    fn local_verified(&mut self, id: i64, aid: i64, now: i64) -> Result<()> {
        if self.get(id)?.state == State::Running {
            self.local_dispatch_allowed(id, aid, now)?;
        }
        self.write(now,|c|{
   let t=task(c,id)?;
   if !matches!(t.state,State::Running|State::Interrupted) || charge(c,id,now)? {return Err(Error::State)}
   let n=c.execute("UPDATE action SET state='verified' WHERE id=?1 AND task_id=?2 AND state IN ('prepared','interrupted') AND EXISTS(SELECT 1 FROM local_receipt WHERE action_id=?1)",params![aid,id])?;
   if n!=1{return Err(Error::Ambiguous)}Ok(())
  })
    }
}
fn nonblocking<T: AsFd>(fd: &T) -> Result<()> {
    let flags = rustix::fs::fcntl_getfl(fd).map_err(|_| Error::Invalid)?;
    rustix::fs::fcntl_setfl(fd, flags | rustix::fs::OFlags::NONBLOCK).map_err(|_| Error::Invalid)
}
struct Running {
    child: Child,
    input: Option<ChildStdin>,
    output: ChildStdout,
    error: ChildStderr,
    wire: Vec<u8>,
    sent: usize,
    out: Vec<u8>,
    err: Vec<u8>,
    deadline: Instant,
}
impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl Running {
    fn start(scope: &Scope, req: &Request) -> Result<Self> {
        scope.check()?;
        let c = &scope.config;
        // Pin the admitted ELF inode. A path rename between admission and exec
        // cannot substitute a different executable. CLOEXEC closes the pin
        // before the mandatory child-entry descriptor checks.
        let fd = rustix::fs::openat2(
            rustix::fs::CWD,
            &c.binary,
            rustix::fs::OFlags::RDONLY | rustix::fs::OFlags::CLOEXEC,
            rustix::fs::Mode::empty(),
            rustix::fs::ResolveFlags::NO_SYMLINKS | rustix::fs::ResolveFlags::NO_MAGICLINKS,
        )
        .map_err(|_| Error::Invalid)?;
        let mut executable = fs::File::from(fd);
        if stamp(&executable.metadata()?) != scope.binary_stamp {
            return Err(Error::Conflict);
        }
        let mut magic = [0; 4];
        executable.read_exact(&mut magic)?;
        if &magic != b"\x7fELF" {
            return Err(Error::Invalid);
        }
        let exec_path = format!("/proc/self/fd/{}", executable.as_raw_fd());
        let mut child = std::process::Command::new(exec_path)
            .args(["--child-of", &std::process::id().to_string(), "--workspace"])
            .arg(&c.workspace)
            .args([
                "--max-bytes",
                &c.max_bytes.to_string(),
                "--max-entries",
                &c.max_entries.to_string(),
                "--reserve-bytes",
                &c.reserve_bytes.to_string(),
            ])
            .env_clear()
            .current_dir("/")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let result = (|| {
            let input = child.stdin.take().ok_or(Error::State)?;
            let output = child.stdout.take().ok_or(Error::State)?;
            let error = child.stderr.take().ok_or(Error::State)?;
            nonblocking(&input)?;
            nonblocking(&output)?;
            nonblocking(&error)?;
            Ok((input, output, error))
        })();
        let (input, output, error) = match result {
            Ok(v) => v,
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(e);
            }
        };
        Ok(Self {
            child,
            input: Some(input),
            output,
            error,
            wire: request(req)?.into_bytes(),
            sent: 0,
            out: vec![],
            err: vec![],
            deadline: Instant::now() + Duration::from_secs(5),
        })
    }
    fn poll(&mut self) -> Result<Option<String>> {
        if Instant::now() >= self.deadline {
            return Err(Error::Ambiguous);
        }
        if let Some(stdin) = &mut self.input {
            match stdin.write(&self.wire[self.sent..]) {
                Ok(n) => self.sent += n,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(_) => return Err(Error::Ambiguous),
            }
            if self.sent == self.wire.len() {
                self.input = None
            }
        }
        fn drain(reader: &mut impl Read, bytes: &mut Vec<u8>, limit: usize) -> Result<()> {
            let mut buf = [0; 4096];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        if bytes.len() + n > limit {
                            return Err(Error::Capacity);
                        }
                        bytes.extend_from_slice(&buf[..n])
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                    Err(_) => return Err(Error::Ambiguous),
                }
            }
            Ok(())
        }
        drain(&mut self.output, &mut self.out, 65536 - self.err.len())?;
        drain(&mut self.error, &mut self.err, 65536 - self.out.len())?;
        if let Some(status) = self.child.try_wait()? {
            drain(&mut self.output, &mut self.out, 65536 - self.err.len())?;
            drain(&mut self.error, &mut self.err, 65536 - self.out.len())?;
            if status.code() == Some(1) && self.err.is_empty() {
                // Only an explicit workspace refusal is conclusive. A killed or
                // malformed child still takes the uncertain recovery path.
                if let Ok(reply) = serde_json::from_slice::<Value>(&self.out) {
                    if ["denied", "missing", "capacity", "conflict"]
                        .iter()
                        .any(|reason| reply == json!({"ok":false,"error":reason}))
                    {
                        return Err(Error::Invalid);
                    }
                }
            }
            if !status.success() || !self.err.is_empty() {
                return Err(Error::Ambiguous);
            }
            let out = String::from_utf8(self.out.clone()).map_err(|_| Error::Ambiguous)?;
            let v: Value = serde_json::from_str(&out).map_err(|_| Error::Ambiguous)?;
            if v.get("ok") != Some(&Value::Bool(true)) {
                return Err(Error::Ambiguous);
            }
            return Ok(Some(out));
        }
        Ok(None)
    }
}
enum Phase {
    Prepare,
    Launch(i64),
    Run(i64, Running),
    Verify(i64),
    Complete,
}
impl Worker {
    pub fn start_local(
        path: &Path,
        owner: &str,
        config: Config,
    ) -> std::result::Result<Self, ServiceError> {
        // Registered work must never include the coordinator or its executable.
        if path.starts_with(&config.workspace)
            || config.workspace.starts_with(path)
            || config.binary.starts_with(&config.workspace)
        {
            return Err(ServiceError::Invalid);
        }
        let scope = Scope::open(config)?;
        atomos_tools::check_local_filesystem(path).map_err(|_| Error::Invalid)?;
        let path = path.to_owned();
        let owner = owner.to_owned();
        let stop = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::sync_channel(CHANNEL_CAP);
        let (ready_tx, ready_rx) = mpsc::sync_channel(1);
        let handle = Handle {
            tx,
            stop: stop.clone(),
            local_scope: Some(digest(scope.binding.as_bytes())),
            local_owner: Some(owner.clone()),
        };
        let thread = thread::spawn(move || {
            let setup = (|| {
                let mut r = Runtime::open(&path, &owner, POLICY)?;
                if !r.local_schema {
                    return Err(Error::State);
                }
                let clock = Clock::new()?;
                for id in r.recover(clock.now()?)? {
                    if r.get(id)?.state == State::Cancelling {
                        r.finish_cancel(id, clock.now()?)?
                    }
                }
                schedule::recover(&mut r, clock.now()?)?;
                Ok((r, clock))
            })();
            let (r, clock) = match setup {
                Ok(v) => {
                    let _ = ready_tx.send(Ok(()));
                    v
                }
                Err(e) => {
                    let _ = ready_tx.send(Err(e));
                    return Err(e);
                }
            };
            run(r, clock, rx, stop, scope)
        });
        match ready_rx.recv() {
            Ok(Ok(())) => Ok(Self {
                handle,
                thread: Some(thread),
            }),
            Ok(Err(e)) => {
                let _ = thread.join();
                Err(e.into())
            }
            Err(_) => {
                let _ = thread.join();
                Err(ServiceError::Stopped)
            }
        }
    }
}
fn run(
    mut r: Runtime,
    clock: Clock,
    rx: mpsc::Receiver<Envelope>,
    stop: Arc<AtomicBool>,
    scope: Scope,
) -> Result<()> {
    let mut current: Option<(i64, Phase)> = None;
    let mut scan = true;
    let mut schedule_wake = 0;
    let result = (|| {
        while !stop.load(Ordering::SeqCst) {
            match rx.recv_timeout(if current.is_some() {
                Duration::from_millis(10)
            } else {
                Duration::from_millis(100)
            }) {
                Ok(e) => {
                    if stop.load(Ordering::SeqCst) {
                        let _ = e.reply.send(Err(ServiceError::Stopped));
                        break;
                    }
                    if matches!(
                        &e.command,
                        Command::LocalSubmit { .. } | Command::MockReport { .. }
                            | Command::RunSampleCheck { .. } | Command::Cancel(_) | Command::Resume(_)
                    ) {
                        scan = true;
                    }
                    let now = clock.now()?;
                    let answer = (|| -> Result<Response> {
                        Ok(match e.command {
                            Command::Schedule(cmd) => {
                                if matches!(&cmd, ScheduleCommand::Set(_) | ScheduleCommand::Cancel(_)) {
                                    schedule_wake = 0;
                                }
                                Response::Schedule(schedule::command(&mut r, &scope, now, cmd)?)
                            }
                            Command::LocalSubmit { key, goal, request } => {
                                Response::Task(r.local_submit(&key, &goal, &request, &scope, now)?)
                            }
                            Command::RunSampleCheck { key } => {
                                scope.check()?;
                                Response::Task(r.submit_plan(
                                    &key, SAMPLE_GOAL, &Request::SampleReport {}, Route::Procedure,
                                    &scope, now,
                                )?)
                            }
                            Command::MockReport { key, goal, scenario } => Response::Task(
                                r.submit_plan(
                                    &key, &goal, &Request::SampleReport {}, Route::Mock(scenario), &scope, now,
                                )?,
                            ),
                            Command::Submit { .. } => return Err(Error::Invalid),
                            Command::Status(id) => Response::Task(r.get(id)?),
                            Command::ReportByKey { key } => {
                                let id = r.conn.query_row(
                                    "SELECT id FROM task WHERE submission_key=?1",
                                    [key],
                                    |row| row.get::<_, i64>(0),
                                ).optional()?.ok_or(Error::Missing)?;
                                if !matches!(r.plan(id, &scope)?, Request::SampleReport {})
                                    || report::saved(&r.conn, id)?.ok_or(Error::Invalid)?.mock.is_some()
                                {
                                    return Err(Error::Conflict);
                                }
                                Response::Task(r.get(id)?)
                            }
                            Command::ReportProof(id) => r.report_proof(id, &scope, now)?,
                            Command::Actions(id) => Response::Actions(r.actions(id, 0, 32)?),
                            Command::Events { after, limit } => {
                                Response::Events(r.events(after, limit)?)
                            }
                            Command::Result(id) => {
                                let result = if r.get(id)?.state == State::Completed {
                                    let saved = r.receipt(id)?.ok_or(Error::Ambiguous)?;
                                    let mut wire: Value =
                                        serde_json::from_str(&saved).map_err(|_| Error::Invalid)?;
                                    // Historical metadata is owner-readable without
                                    // authorizing dispatch under a changed scope.
                                    wire["action"] = r.recorded_summary(id)?;
                                    Some(wire.to_string())
                                } else {
                                    None
                                };
                                Response::LocalResult(result)
                            }
                            Command::Cancel(id) => {
                                r.cancel(id, now)?;
                                if current.as_ref().is_some_and(|(n, _)| *n == id) {
                                    current = None
                                }
                                if r.get(id)?.state == State::Cancelling {
                                    r.finish_cancel(id, clock.now()?)?
                                }
                                Response::Task(r.get(id)?)
                            }
                            Command::Resume(id) => {
                                if r.get(id)?.state != State::Interrupted {
                                    return Err(Error::State);
                                }
                                let req = r.plan(id, &scope)?;
                                let a = r.actions(id, 0, 32)?;
                                if a.len() != 1 {
                                    return Err(Error::Ambiguous);
                                }
                                let receipt = r.receipt(id)?.ok_or(Error::Ambiguous)?;
                                scope.verify(&req, &receipt)?;
                                if a[0].state != "verified" {
                                    r.local_verified(id, a[0].id, now)?
                                }
                                r.requeue(id, now)?;
                                Response::Task(r.get(id)?)
                            }
                        })
                    })();
                    let answer = match answer {
                        Ok(Response::Task(t)) => report::annotate(&r.conn, t).map(Response::Task),
                        other => other,
                    };
                    let fatal = matches!(
                        answer,
                        Err(Error::Storage | Error::Unhealthy | Error::Clock)
                    );
                    let _ = e.reply.send(answer.map_err(ServiceError::from));
                    if fatal {
                        return Err(Error::Unhealthy);
                    }
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
            if stop.load(Ordering::SeqCst) {
                break;
            }
            let now = clock.now()?;
            if now >= schedule_wake {
                schedule_wake = schedule::poll(&mut r, &scope, now, current.is_some())?;
                scan = true;
            }
            if current.is_none() {
                if !scan {
                    continue;
                }
                scan = false;
                if let Some(id) = r.next_queued()? {
                    match r.plan(id, &scope) {
                        Ok(_) => {}
                        Err(Error::Conflict | Error::Invalid) if r.is_report_plan(id)? => {
                            // A stale queued grant must never launch or block unrelated work.
                            let now = clock.now()?;
                            r.write(now, |c| fail(c, id, "fixture_mismatch", now))?;
                            scan = true;
                            continue;
                        }
                        Err(error) => return Err(error),
                    }
                    r.start(id, clock.now()?)?;
                    let a = r.actions(id, 0, 32)?;
                    current = Some((
                        id,
                        if a.is_empty() {
                            Phase::Prepare
                        } else if a.len() == 1 && a[0].state == "verified" {
                            Phase::Complete
                        } else {
                            return Err(Error::Ambiguous);
                        },
                    ));
                }
                continue;
            }
            let (id, phase) = current.take().ok_or(Error::State)?;
            let step = (|| -> Result<Option<Phase>> {
                let req = r.plan(id, &scope)?;
                Ok(Some(match phase {
                    Phase::Prepare => {
                        scope.preflight(&req)?;
                        Phase::Launch(r.local_prepare(id, clock.now()?)?)
                    }
                    Phase::Launch(a) => {
                        r.local_dispatch_allowed(id, a, clock.now()?)?;
                        Phase::Run(a, Running::start(&scope, &req)?)
                    }
                    Phase::Run(a, mut process) => match process.poll() {
                        Err(Error::Invalid) if registry::SAMPLE_REPORT.accepts(&req) => {
                            let now = clock.now()?;
                            r.local_dispatch_allowed(id, a, now)?;
                            r.write(now, |c| {
                                let changed = c.execute(
                                    "UPDATE action SET state='failed' WHERE id=?1 AND task_id=?2 AND state='prepared'",
                                    params![a, id],
                                )?;
                                if changed != 1 {
                                    return Err(Error::State);
                                }
                                fail(c, id, "fixture_mismatch", now)
                            })?;
                            return Ok(None);
                        }
                        Err(error) => return Err(error),
                        Ok(None) => Phase::Run(a, process),
                        Ok(Some(out)) => {
                            r.save_receipt(id, a, &out, clock.now()?)?;
                            Phase::Verify(a)
                        }
                    },
                    Phase::Verify(a) => {
                        let out = r.receipt(id)?.ok_or(Error::Ambiguous)?;
                        scope.verify(&req, &out)?;
                        r.local_verified(id, a, clock.now()?)?;
                        Phase::Complete
                    }
                    Phase::Complete => {
                        r.complete(id, clock.now()?)?;
                        return Ok(None);
                    }
                }))
            })();
            match step {
                Ok(Some(p)) => current = Some((id, p)),
                Ok(None) => {}
                Err(Error::Storage | Error::Unhealthy | Error::Clock) => {
                    return Err(Error::Unhealthy)
                }
                Err(_) => {
                    r.recover(clock.now()?)?;
                }
            }
            if current.is_none() {
                scan = true;
            }
        }
        Ok(())
    })();
    // Drop/kill/reap the in-flight child before durable stop/cancel acknowledgement.
    drop(current.take());
    stop.store(true, Ordering::SeqCst);
    let quiesce = (|| {
        for id in r.recover(clock.now()?)? {
            if r.get(id)?.state == State::Cancelling {
                r.finish_cancel(id, clock.now()?)?
            }
        }
        Ok(())
    })();
    for e in rx.try_iter() {
        let _ = e.reply.send(Err(ServiceError::Stopped));
    }
    result.and(quiesce)
}

#[cfg(all(test, feature = "local-tools-tests"))]
mod tests {
    use super::*;
    use std::{
        io::BufRead,
        os::unix::fs::PermissionsExt,
        time::{SystemTime, UNIX_EPOCH},
    };
    struct Fixture {
        base: PathBuf,
        store: PathBuf,
        config: Config,
    }
    impl Fixture {
        fn new() -> Self {
            let base = std::env::temp_dir().join(format!(
                "atomos-local-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            fs::create_dir(&base).unwrap();
            fs::set_permissions(&base, fs::Permissions::from_mode(0o700)).unwrap();
            let workspace = base.join("workspace");
            fs::create_dir(&workspace).unwrap();
            fs::set_permissions(&workspace, fs::Permissions::from_mode(0o700)).unwrap();
            Workspace::open(
                &workspace,
                Limits {
                    bytes: 1048576,
                    entries: 256,
                    reserve_bytes: 65536,
                },
            )
            .unwrap()
            .execute(Request::Initialize {}, &budget().unwrap())
            .unwrap();
            let source = PathBuf::from(
                std::env::var_os("ATOMOS_TOOLS_TEST_BINARY")
                    .expect("dedicated fixture script must build tool binary first"),
            );
            let binary = base.join("tools");
            fs::copy(source, &binary).unwrap();
            fs::set_permissions(&binary, fs::Permissions::from_mode(0o700)).unwrap();
            let config = Config {
                workspace,
                binary,
                max_bytes: 1048576,
                max_entries: 256,
                reserve_bytes: 65536,
            };
            let store = base.join("tasks");
            drop(Runtime::initialize(&store, "fixture", POLICY, 1048576).unwrap());
            Self {
                base,
                store,
                config,
            }
        }
        fn scope(&self) -> Scope {
            Scope::open(self.config.clone()).unwrap()
        }
        fn runtime(&self) -> Runtime {
            let mut r = Runtime::open(&self.store, "fixture", POLICY).unwrap();
            r.recover(1).unwrap();
            r
        }
        fn worker(&self) -> Worker {
            Worker::start_local(&self.store, "fixture", self.config.clone()).unwrap()
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.base);
        }
    }
    fn submit(h: &Handle, key: &str, request: Request) -> Task {
        match h
            .request(Command::LocalSubmit {
                key: key.into(),
                goal: "private label".into(),
                request,
            })
            .unwrap()
        {
            Response::Task(t) => t,
            _ => panic!("task response"),
        }
    }
    fn wait(h: &Handle, id: i64) -> Task {
        let due = Instant::now() + Duration::from_secs(8);
        loop {
            let t = match h.request(Command::Status(id)).unwrap() {
                Response::Task(t) => t,
                _ => panic!("task"),
            };
            if !matches!(t.state, State::Running | State::Queued) {
                return t;
            }
            assert!(Instant::now() < due);
            thread::sleep(Duration::from_millis(5));
        }
    }
    #[test]
    fn real_create_read_list_mkdir_inspection_and_duplicate_submission() {
        let f = Fixture::new();
        let w = f.worker();
        let h = w.handle();
        let ops = [
            Request::Create {
                path: "notes.txt".into(),
                text: "exact private fixture".into(),
            },
            Request::Read {
                path: "notes.txt".into(),
            },
            Request::List { path: ".".into() },
            Request::Mkdir {
                path: "folder".into(),
            },
            Request::Inspect {},
        ];
        for (i, req) in ops.into_iter().enumerate() {
            let key = format!("k{i}");
            let t = submit(&h, &key, req.clone());
            let done = wait(&h, t.id);
            assert_eq!(done.state, State::Completed);
            assert_eq!(done.dispatches, 1);
            assert_eq!(submit(&h, &key, req).id, t.id);
            assert!(matches!(
                h.request(Command::Result(t.id)).unwrap(),
                Response::LocalResult(Some(_))
            ));
        }
        assert_eq!(
            fs::read(f.config.workspace.join("notes.txt")).unwrap(),
            b"exact private fixture"
        );
        assert!(f.config.workspace.join("folder").is_dir());
        w.shutdown().unwrap();
    }
    #[test]
    fn one_direct_report_then_five_queued_mock_reports() {
        let f = Fixture::new();
        let sample = f.config.workspace.join("sample-report.txt");
        let bytes = include_bytes!("../../atomos-tools/fixtures/sample-report.txt");
        fs::write(&sample, bytes).unwrap();
        fs::set_permissions(&sample, fs::Permissions::from_mode(0o600)).unwrap();
        let w = f.worker();
        let h = w.handle();
        let goal = "Sample report status";
        let direct = h.request(Command::LocalSubmit {
            key: "direct".into(),
            goal: goal.into(),
            request: Request::SampleReport {},
        }).unwrap();
        let Response::Task(direct) = direct else { panic!("direct task") };
        let done = wait(&h, direct.id);
        assert_eq!(done.state, State::Completed);
        assert_eq!(done.dispatches, 1);
        assert!(done.report.unwrap().mock.is_none());

        let mut pending = Vec::new();
        let mut agents = std::collections::HashSet::new();
        for n in 0..5 {
            let start = Instant::now();
            let response = h.request(Command::MockReport {
                key: format!("mock-{n}"),
                goal: goal.into(),
                scenario: MockScenario::Explain,
            }).unwrap();
            let Response::Task(t) = response else { panic!("mock task") };
            let audit = t.report.unwrap();
            assert!(agents.insert(audit.agent));
            assert_eq!(audit.proposer, "scripted_provider");
            assert_eq!(audit.decision, "allow");
            pending.push((t.id, start, start.elapsed()));
        }
        for (id, start, accepted) in pending {
            let done = wait(&h, id);
            let elapsed = start.elapsed();
            assert_eq!(done.state, State::Completed);
            assert_eq!(done.dispatches, 1);
            let Response::LocalResult(Some(saved)) = h.request(Command::Result(id)).unwrap()
            else { panic!("verified result") };
            let wire: Value = serde_json::from_str(&saved).unwrap();
            assert_eq!(wire["action"]["route"], "mock");
            assert_eq!(wire["action"]["model_calls"], 0);
            assert_eq!(wire["output"]["status"], "Failed");
            assert_eq!(wire["output"]["evidence"], "Expected 12 records, received 9.");
            eprintln!("mock accepted_us={} completed_us={}", accepted.as_micros(), elapsed.as_micros());
        }
        w.shutdown().unwrap();
        assert_eq!(fs::read(sample).unwrap(), bytes);
    }

    #[test]
    fn report_policy_revalidates_identity_arguments_and_limits_before_intent() {
        let f = Fixture::new();
        let scope = f.scope();
        let mut r = f.runtime();
        let read = Request::SampleReport {};
        let goal = "Sample report status";
        let first = r.local_submit("first", goal, &read, &scope, 2).unwrap();
        let other = r.local_submit("other", goal, &read, &scope, 3).unwrap();
        let id = first.id;
        let binding = |id| -> String {
            r.conn
                .query_row(
                    "SELECT binding FROM local_plan WHERE task_id=?1",
                    [id],
                    |row| row.get(0),
                )
                .unwrap()
        };
        let original = binding(id);
        let second = binding(other.id);
        let record: Value = serde_json::from_str(original.strip_prefix("report:").unwrap()).unwrap();
        assert_eq!(record["owner"], "fixture");
        assert!(r.plan(id, &scope).is_ok());
        let update = |wire: &str| {
            r.conn
                .execute(
                    "UPDATE local_plan SET binding=?1 WHERE task_id=?2",
                    params![wire, id],
                )
                .unwrap();
        };
        update(&second);
        assert!(matches!(r.plan(id, &scope), Err(Error::Conflict)));
        for (path, replacement) in [
            ("/owner", json!("other")),
            ("/audit/agent", json!("wrong-agent")),
            ("/audit/policy", json!("sample-read-v0")),
            ("/audit/task_id", json!(other.id)),
            ("/audit/resource", json!("another_report")),
            ("/audit/capability", json!("write")),
            ("/audit/max_dispatches", json!(2)),
            ("/audit/max_model_calls", json!(1)),
            ("/audit/deadline_ms", json!(6000)),
        ] {
            let mut changed = record.clone();
            *changed.pointer_mut(path).unwrap() = replacement;
            update(&format!("report:{changed}"));
            assert!(matches!(r.plan(id, &scope), Err(Error::Conflict)), "{path}");
        }
        update(&original);
        let mut stale = scope.clone();
        stale.config.max_entries += 1;
        let stale = Scope::open(stale.config).unwrap();
        assert!(matches!(r.plan(id, &stale), Err(Error::Conflict)));
        assert_eq!(r.get(id).unwrap().dispatches, 0);
        assert!(r.actions(id, 0, 32).unwrap().is_empty());
    }

    fn schedule_sample(r: &mut Runtime, scope: &Scope) {
        let spec = serde_json::from_value(json!({
            "generation":1,"first_at":2,"interval_seconds":60,"runs":2,
            "procedure":ReportProcedure::reviewed()
        })).unwrap();
        let saved = schedule::command(r, scope, 2, ScheduleCommand::Set(spec)).unwrap();
        assert_eq!(saved["accepted"], 0);
        assert_eq!(schedule::poll(r, scope, 1999, false).unwrap(), 2000);
        assert_eq!(r.next_queued().unwrap(), None);
    }

    #[test]
    fn schedule_exceptions_persist_without_catchup() {
        for reason in ["missed", "overlap", "pressure", "authority_changed"] {
            let f = Fixture::new();
            let mut scope = f.scope();
            let mut r = f.runtime();
            schedule_sample(&mut r, &scope);
            match reason {
                "pressure" => {
                    r.conn.execute("UPDATE configuration SET page_cap=16", []).unwrap();
                }
                "authority_changed" => {
                    scope.config.max_entries += 1;
                    scope = Scope::open(scope.config).unwrap();
                }
                _ => {}
            }
            let now = if reason=="missed" { 32000 } else { 2000 };
            assert_eq!(schedule::poll(&mut r, &scope, now, reason=="overlap").unwrap(), i64::MAX);
            drop(r);
            let mut r = Runtime::open(&f.store, "fixture", POLICY).unwrap();
            r.recover(90000).unwrap();
            assert_eq!(schedule::poll(&mut r, &scope, 90001, false).unwrap(), i64::MAX);
            let saved = schedule::command(&mut r, &scope, 90002, ScheduleCommand::Status(None)).unwrap();
            assert_eq!(saved["reason"], reason);
            assert_eq!(saved["accepted"], 0);
            assert_eq!(r.next_queued().unwrap(), None);
        }
    }

    #[test]
    fn queued_occurrence_cannot_launch_after_an_admission_crash() {
        let f = Fixture::new();
        let scope = f.scope();
        let mut r = f.runtime();
        schedule_sample(&mut r, &scope);
        // A cursor conflict rolls the new task and plan back with it.
        let attempt = r.submit_plan(&occurrence_key(1, 2), SAMPLE_GOAL, &Request::SampleReport {},
                                    Route::Scheduled(1, 2), &scope, 2000);
        assert!(matches!(attempt, Err(Error::Conflict)));
        assert_eq!(r.next_queued().unwrap(), None);
        schedule::poll(&mut r, &scope, 2000, false).unwrap();
        let id = r.next_queued().unwrap().unwrap();
        drop(r);
        let w = f.worker();
        let h = w.handle();
        let t = wait(&h, id);
        assert_eq!(t.state, State::Cancelled);
        assert_eq!(t.dispatches, 0);
        let Response::Schedule(saved) =
            h.request(Command::Schedule(ScheduleCommand::Status(None))).unwrap()
        else { panic!("missing schedule") };
        assert_eq!(saved["reason"], "interrupted");
        assert_eq!(saved["accepted"], 1);
        w.shutdown().unwrap();
    }

    #[test]
    fn scheduled_intent_survives_restart_without_replay() {
        for cancel in [false, true] {
            let f = Fixture::new();
            let scope = f.scope();
            let mut r = f.runtime();
            schedule_sample(&mut r, &scope);
            schedule::poll(&mut r, &scope, 2000, false).unwrap();
            schedule::poll(&mut r, &scope, 2000, false).unwrap();
            let id = r.next_queued().unwrap().unwrap();
            assert_eq!(r.get(id).unwrap().submission_key, occurrence_key(1,1));
            if cancel {
                r.cancel(id, 2001).unwrap();
            } else {
                r.start(id, 2001).unwrap();
                r.local_prepare(id, 2002).unwrap();
            }
            drop(r);
            let mut r = Runtime::open(&f.store, "fixture", POLICY).unwrap();
            r.recover(3000).unwrap();
            schedule::poll(&mut r, &scope, 3001, false).unwrap();
            schedule::poll(&mut r, &scope, 62000, false).unwrap();
            let saved = schedule::command(&mut r, &scope, 62001, ScheduleCommand::Status(None)).unwrap();
            assert_eq!(saved["state"], "needs_review");
            assert_eq!(saved["accepted"], 1);
            assert_eq!(saved["reason"], if cancel {"occurrence_cancelled"} else {"interrupted"});
            assert_eq!(r.get(id).unwrap().dispatches, if cancel {0} else {1});
            assert_eq!(r.next_queued().unwrap(), None);
            assert!(r.get(id+1).is_err());
        }
    }

    #[test]
    fn stale_procedures_fail_before_intent_and_leave_the_queue_runnable() {
        let f = Fixture::new();
        let scope = f.scope();
        let mut r = f.runtime();
        let mut ids = Vec::new();
        for (path, value) in [
            ("/audit/procedure/name", json!("other")),
            ("/audit/procedure/version", json!(2)),
            ("/audit/procedure/report", json!("other")),
            ("/audit/procedure", Value::Null),
            ("/owner", json!("someone_else")),
            ("/scope", json!("other")),
            ("/audit/policy", json!("other")),
            ("/audit/max_dispatches", json!(2)),
            ("/audit/max_model_calls", json!(1)),
            ("/audit/deadline_ms", json!(5001)),
        ] {
            let key = format!("procedure-{}", ids.len());
            let submit = |r: &mut Runtime| {
                r.submit_plan(&key, SAMPLE_GOAL, &Request::SampleReport {},
                              Route::Procedure, &scope, 2)
            };
            let id = submit(&mut r).unwrap().id;
            let wire: String = r.conn.query_row(
                "SELECT binding FROM local_plan WHERE task_id=?1", [id], |row| row.get(0),
            ).unwrap();
            let mut record: Value =
                serde_json::from_str(wire.strip_prefix("report:").unwrap()).unwrap();
            *record.pointer_mut(path).unwrap() = value;
            r.conn.execute("UPDATE local_plan SET binding=?1 WHERE task_id=?2",
                params![format!("report:{record}"), id]).unwrap();
            assert!(matches!(submit(&mut r), Err(Error::Conflict)), "{path}");
            ids.push(id);
        }
        drop(r);
        let w = f.worker();
        let h = w.handle();
        for id in ids {
            let t = wait(&h, id);
            assert_eq!(t.state, State::Failed);
            assert_eq!(t.dispatches, 0);
            assert!(matches!(h.request(Command::Actions(id)).unwrap(),
                Response::Actions(actions) if actions.is_empty()));
        }
        let next = submit(&h, "next", Request::List { path: ".".into() });
        assert_eq!(wait(&h, next.id).state, State::Completed);
        w.shutdown().unwrap();
    }

    #[test]
    fn stale_and_substituted_reports_never_launch_or_stall_the_queue() {
        let f = Fixture::new();
        let scope = f.scope();
        let mut r = f.runtime();
        let mut ids = vec![];
        for key in ["old", "substitute", "legacy"] {
            let t = r
                .local_submit(
                    key,
                    "Sample report status",
                    &Request::SampleReport {},
                    &scope,
                    2,
                )
                .unwrap();
            ids.push(t.id);
        }
        r.conn.execute(
                "UPDATE local_plan SET binding=replace(binding,'sample-read-v1','sample-read-v0') WHERE task_id=?1",
                [ids[0]],
            ).unwrap();
        let write = Request::Create {
            path: "other".into(),
            text: "unexpected".into(),
        };
        r.conn
            .execute(
                "UPDATE local_plan SET request=?1 WHERE task_id=?2",
                params![request(&write).unwrap(), ids[1]],
            )
            .unwrap();
        r.conn
            .execute(
                "UPDATE local_plan SET binding=?1 WHERE task_id=?2",
                params![scope.binding, ids[2]],
            )
            .unwrap();
        drop(r);

        let w = f.worker();
        let h = w.handle();
        for id in ids {
            let t = wait(&h, id);
            assert_eq!(t.state, State::Failed);
            assert_eq!(t.dispatches, 0);
            assert!(
                matches!(h.request(Command::Actions(id)).unwrap(), Response::Actions(a) if a.is_empty())
            );
        }
        assert!(!f.config.workspace.join("other").exists());
        let next = submit(&h, "next", Request::List { path: ".".into() });
        assert_eq!(wait(&h, next.id).state, State::Completed);
        w.shutdown().unwrap();
    }

    #[test]
    fn key_conflict_binds_request_goal_and_scope() {
        let f = Fixture::new();
        let scope = f.scope();
        let mut r = f.runtime();
        let a = r
            .local_submit(
                "same",
                "label",
                &Request::Read { path: "x".into() },
                &scope,
                2,
            )
            .unwrap();
        assert_eq!(
            r.local_submit(
                "same",
                "label",
                &Request::Read { path: "x".into() },
                &scope,
                3
            )
            .unwrap()
            .id,
            a.id
        );
        assert_eq!(
            r.local_submit(
                "same",
                "label",
                &Request::Read { path: "y".into() },
                &scope,
                4
            )
            .unwrap_err(),
            Error::Conflict
        );
        assert_eq!(
            r.local_submit(
                "same",
                "changed",
                &Request::Read { path: "x".into() },
                &scope,
                4
            )
            .unwrap_err(),
            Error::Conflict
        );
        let mut changed = scope.clone();
        changed.binding.push('x');
        assert_eq!(
            r.local_submit(
                "same",
                "label",
                &Request::Read { path: "x".into() },
                &changed,
                4
            )
            .unwrap_err(),
            Error::Conflict
        );
    }
    #[test]
    fn ordinary_fixture_apis_cannot_apply_or_verify_local_intent() {
        let f = Fixture::new();
        let mut r = f.runtime();
        let scope = f.scope();
        let t = r
            .local_submit(
                "key",
                "label",
                &Request::Create {
                    path: "x".into(),
                    text: "y".into(),
                },
                &scope,
                2,
            )
            .unwrap();
        r.start(t.id, 3).unwrap();
        assert_eq!(
            r.prepare(
                t.id,
                crate::Synthetic::Add {
                    item: "x",
                    delta: 1
                },
                4
            )
            .unwrap_err(),
            Error::State
        );
        let a = r.local_prepare(t.id, 4).unwrap();
        assert_eq!(r.apply(t.id, a, 5).unwrap_err(), Error::State);
        assert_eq!(r.verify(t.id, a, 5).unwrap_err(), Error::State);
        assert_eq!(r.complete(t.id, 5).unwrap_err(), Error::State);
        assert!(!f.config.workspace.join("x").exists());
    }
    #[test]
    fn unsupported_authority_and_unsafe_paths_reject_before_acceptance() {
        let f = Fixture::new();
        let w = f.worker();
        let h = w.handle();
        for req in [
            Request::Initialize {},
            Request::Read {
                path: "../outside".into(),
            },
            Request::Trash {
                path: "x".into(),
                expected_sha256: "invalid".into(),
            },
            Request::Create {
                path: "x".into(),
                text: "z".repeat(8193),
            },
        ] {
            assert!(h
                .request(Command::LocalSubmit {
                    key: "bad".into(),
                    goal: "label".into(),
                    request: req
                })
                .is_err());
        }
        assert!(matches!(
            h.request(Command::Submit {
                key: "bad".into(),
                goal: "label".into()
            }),
            Err(_)
        ));
        assert!(
            matches!(h.request(Command::Events{after:0,limit:64}).unwrap(),Response::Events(v) if v.is_empty())
        );
        w.shutdown().unwrap();
    }
    #[test]
    fn forged_success_and_changed_file_never_verify() {
        let f = Fixture::new();
        let s = f.scope();
        let req = Request::Create {
            path: "x".into(),
            text: "expected".into(),
        };
        let forged=json!({"ok":true,"policy":atomos_tools::POLICY,"output":{"result":"changed","sha256":digest(b"expected"),"recovery":null}}).to_string();
        assert!(s.verify(&req, &forged).is_err());
        fs::write(f.config.workspace.join("x"), "different").unwrap();
        fs::set_permissions(
            f.config.workspace.join("x"),
            fs::Permissions::from_mode(0o600),
        )
        .unwrap();
        assert!(s.verify(&req, &forged).is_err());
        assert!(s
            .verify(
                &Request::Inspect {},
                r#"{"ok":true,"policy":"local-workspace-v1","output":{"result":"inspection"}}"#
            )
            .is_err());
    }
    #[test]
    fn workspace_replacement_and_configuration_changes_fail_closed() {
        let f = Fixture::new();
        let s = f.scope();
        let mut c = f.config.clone();
        c.max_entries += 1;
        assert_ne!(Scope::open(c).unwrap().binding, s.binding);
        fs::rename(&f.config.workspace, f.base.join("retained")).unwrap();
        fs::create_dir(&f.config.workspace).unwrap();
        fs::set_permissions(&f.config.workspace, fs::Permissions::from_mode(0o700)).unwrap();
        assert!(s.check().is_err());
    }
    #[test]
    fn cancellation_is_terminal_and_never_replays_a_write() {
        let f = Fixture::new();
        let w = f.worker();
        let h = w.handle();
        for n in 0..30 {
            let t = submit(
                &h,
                &format!("cancel{n}"),
                Request::Create {
                    path: format!("f{n}"),
                    text: "once".into(),
                },
            );
            let begin = Instant::now();
            let state = match h.request(Command::Cancel(t.id)).unwrap() {
                Response::Task(t) => t.state,
                _ => panic!(),
            };
            assert!(begin.elapsed() < Duration::from_secs(1));
            assert!(matches!(state, State::Cancelled | State::Completed));
            assert!(h.request(Command::Resume(t.id)).is_err());
            if let Ok(bytes) = fs::read(f.config.workspace.join(format!("f{n}"))) {
                assert_eq!(bytes, b"once")
            }
        }
        w.shutdown().unwrap();
    }
    #[test]
    fn capacity_and_storage_failure_do_not_dispatch() {
        let f = Fixture::new();
        let mut r = f.runtime();
        let scope = f.scope();
        for i in 0..16 {
            r.local_submit(&format!("q{i}"), "label", &Request::Inspect {}, &scope, 2)
                .unwrap();
        }
        assert_eq!(
            r.local_submit("overflow", "label", &Request::Inspect {}, &scope, 3)
                .unwrap_err(),
            Error::Capacity
        );
        assert!(r.next_queued().unwrap().is_some());
        r.conn.execute_batch("PRAGMA query_only=ON").unwrap();
        assert_eq!(r.local_prepare(1, 4).unwrap_err(), Error::Storage);
        assert!(!r.healthy);
        assert_eq!(fs::read_dir(&f.config.workspace).unwrap().count(), 1);
    }
    #[test]
    fn legacy_store_extension_is_optional_and_existing_data_is_preserved() {
        let f = Fixture::new();
        let r = f.runtime();
        r.conn
            .execute_batch("DROP TABLE local_receipt;DROP TABLE local_plan")
            .unwrap();
        drop(r);
        let mut old = Runtime::open(&f.store, "fixture", POLICY).unwrap();
        old.recover(2).unwrap();
        assert!(!old.local_schema);
        let t = old.submit("legacy", "label", 3).unwrap();
        old.start(t.id, 4).unwrap();
        let a = old
            .prepare(
                t.id,
                crate::Synthetic::Add {
                    item: "counter",
                    delta: 1,
                },
                5,
            )
            .unwrap();
        old.apply(t.id, a, 6).unwrap();
        assert!(old.verify(t.id, a, 7).unwrap());
        old.complete(t.id, 8).unwrap();
        assert_eq!(old.counter("counter").unwrap(), 1);
        drop(old);
        assert!(Worker::start_local(&f.store, "fixture", f.config.clone()).is_err());
        let partial = Fixture::new();
        let state = partial.runtime();
        state
            .conn
            .execute_batch("DROP TABLE local_receipt")
            .unwrap();
        drop(state);
        assert!(matches!(
            Runtime::open(&partial.store, "fixture", POLICY),
            Err(Error::Invalid)
        ));
        let old_store = f.base.join("old-synthetic");
        fs::create_dir(&old_store).unwrap();
        fs::set_permissions(&old_store, fs::Permissions::from_mode(0o700)).unwrap();
        for file in ["lease.db", "tasks.db"] {
            let path = old_store.join(file);
            fs::write(&path, b"").unwrap();
            fs::set_permissions(path, fs::Permissions::from_mode(0o600)).unwrap();
        }
        // Freeze the actual merged pre-extension schema, not a mirror of the
        // new schema with selected tables removed.
        let frozen = std::process::Command::new("git")
            .args([
                "show",
                "36a863a2e3dbd621ee0d6791fd6b230c1934f37f:crates/atomos-tasks/src/schema.sql",
            ])
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .output()
            .unwrap();
        assert!(frozen.status.success());
        let old = crate::connect(&old_store.join("tasks.db")).unwrap();
        crate::configure(&old, 256).unwrap();
        old.execute_batch(std::str::from_utf8(&frozen.stdout).unwrap())
            .unwrap();
        old.execute(
            "INSERT INTO configuration VALUES(1,'fixture',?1,256,0)",
            [crate::worker::POLICY],
        )
        .unwrap();
        old.pragma_update(None, "application_id", crate::APP_ID)
            .unwrap();
        old.pragma_update(None, "user_version", 1).unwrap();
        fs::File::open(&old_store).unwrap().sync_all().unwrap();
        drop(old);
        let worker = Worker::start(&old_store, "fixture", Duration::ZERO).unwrap();
        let h = worker.handle();
        let id = match h
            .request(Command::Submit {
                key: "old-worker".into(),
                goal: "label".into(),
            })
            .unwrap()
        {
            Response::Task(t) => t.id,
            _ => panic!(),
        };
        assert_eq!(wait(&h, id).state, State::Completed);
        assert!(
            matches!(h.request(Command::Submit{key:"old-worker".into(),goal:"label".into()}).unwrap(),Response::Task(t) if t.id==id && t.dispatches==1)
        );
        worker.shutdown().unwrap();
        let mut old = Runtime::open(&old_store, "fixture", crate::worker::POLICY).unwrap();
        old.recover(Clock::new().unwrap().now().unwrap()).unwrap();
        assert_eq!(old.counter("worker-fixture").unwrap(), 1);
        assert!(!old.local_schema);
    }
    #[test]
    fn crash_boundaries_retain_intent_receipt_and_never_repeat_effect() {
        for stage in [
            "before_intent",
            "after_intent",
            "after_effect",
            "after_receipt",
            "after_verify",
        ] {
            let f = Fixture::new();
            let config = serde_json::to_string(&f.config).unwrap();
            let mut child = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "local::tests::crash_child",
                    "--ignored",
                    "--nocapture",
                ])
                .env("ATOMOS_LOCAL_CRASH_STORE", &f.store)
                .env("ATOMOS_LOCAL_CRASH_CONFIG", config)
                .env("ATOMOS_LOCAL_CRASH_STAGE", stage)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap();
            let mut reader = std::io::BufReader::new(child.stdout.take().unwrap());
            let mut line = String::new();
            loop {
                line.clear();
                assert!(reader.read_line(&mut line).unwrap() > 0);
                if line.trim() == "READY" {
                    break;
                }
            }
            child.kill().unwrap();
            child.wait().unwrap();
            let w = f.worker();
            let h = w.handle();
            let t = match h.request(Command::Status(1)).unwrap() {
                Response::Task(t) => t,
                _ => panic!(),
            };
            assert_eq!(t.state, State::Interrupted);
            let before = fs::read(f.config.workspace.join("x")).ok();
            let resume = h.request(Command::Resume(1));
            if matches!(stage, "after_receipt" | "after_verify") {
                resume.unwrap();
                assert_eq!(wait(&h, 1).state, State::Completed);
            } else {
                assert!(resume.is_err());
                assert_eq!(fs::read(f.config.workspace.join("x")).ok(), before);
            }
            w.shutdown().unwrap();
            if matches!(stage, "after_effect" | "after_receipt" | "after_verify") {
                assert_eq!(before.unwrap(), b"only once")
            } else {
                assert!(before.is_none())
            }
        }
    }

    #[test]
    fn malformed_oversized_and_lying_processes_never_complete() {
        for mode in ["malformed", "oversized", "lie"] {
            let f = Fixture::new();
            let source = PathBuf::from(std::env::var_os("ATOMOS_TRANSPORT_TEST_BINARY").unwrap());
            fs::copy(source, &f.config.binary).unwrap();
            fs::set_permissions(&f.config.binary, fs::Permissions::from_mode(0o700)).unwrap();
            let path = f.config.workspace.join("fixture-mode");
            fs::write(&path, mode).unwrap();
            fs::set_permissions(path, fs::Permissions::from_mode(0o600)).unwrap();
            let w = f.worker();
            let h = w.handle();
            let t = submit(
                &h,
                "bad",
                Request::Create {
                    path: "x".into(),
                    text: "expected".into(),
                },
            );
            assert_eq!(wait(&h, t.id).state, State::Interrupted);
            assert!(h.request(Command::Resume(t.id)).is_err());
            assert!(!f.config.workspace.join("x").exists());
            assert!(matches!(
                h.request(Command::Result(t.id)).unwrap(),
                Response::LocalResult(None)
            ));
            w.shutdown().unwrap();
        }
    }
    #[test]
    fn cancel_and_stop_kill_and_reap_a_running_child_before_ack() {
        for cancel in [true, false] {
            let f = Fixture::new();
            fs::copy(
                std::env::var_os("ATOMOS_TRANSPORT_TEST_BINARY").unwrap(),
                &f.config.binary,
            )
            .unwrap();
            fs::set_permissions(&f.config.binary, fs::Permissions::from_mode(0o700)).unwrap();
            let path = f.config.workspace.join("fixture-mode");
            fs::write(&path, "hang").unwrap();
            fs::set_permissions(path, fs::Permissions::from_mode(0o600)).unwrap();
            let w = f.worker();
            let h = w.handle();
            let t = submit(
                &h,
                "hang",
                Request::Create {
                    path: "x".into(),
                    text: "expected".into(),
                },
            );
            let due = Instant::now() + Duration::from_secs(4);
            let started = f.config.workspace.join("started");
            while !started.exists() {
                assert!(Instant::now() < due);
                thread::sleep(Duration::from_millis(5))
            }
            let pid = fs::read_to_string(started).unwrap();
            if cancel {
                h.request(Command::Cancel(t.id)).unwrap();
                assert_eq!(wait(&h, t.id).state, State::Cancelled);
                w.shutdown().unwrap();
            } else {
                w.shutdown().unwrap();
            }
            assert!(
                !Path::new(&format!("/proc/{pid}")).exists(),
                "child must be reaped before acknowledgement"
            );
            assert!(!f.config.workspace.join("x").exists());
        }
    }

    #[test]
    fn full_file_catalog_verifies_replacement_backup_move_trash_restore_and_search() {
        let f = Fixture::new();
        let w = f.worker();
        let h = w.handle();
        fn done(h: &Handle, key: &str, req: Request) -> Value {
            let t = submit(h, key, req);
            assert_eq!(wait(h, t.id).state, State::Completed);
            match h.request(Command::Result(t.id)).unwrap() {
                Response::LocalResult(Some(out)) => serde_json::from_str(&out).unwrap(),
                _ => panic!("verified result"),
            }
        }
        done(
            &h,
            "create",
            Request::Create {
                path: "a".into(),
                text: "old".into(),
            },
        );
        let replace = done(
            &h,
            "replace",
            Request::Replace {
                path: "a".into(),
                text: "new".into(),
                expected_sha256: digest(b"old"),
            },
        );
        let backup = replace["output"]["recovery"].as_str().unwrap();
        assert_eq!(
            fs::read(f.config.workspace.join(".atomos").join(backup)).unwrap(),
            b"old"
        );
        done(
            &h,
            "move",
            Request::Move {
                path: "a".into(),
                destination: "b".into(),
                expected_sha256: digest(b"new"),
            },
        );
        assert!(!f.config.workspace.join("a").exists());
        let trash = done(
            &h,
            "trash",
            Request::Trash {
                path: "b".into(),
                expected_sha256: digest(b"new"),
            },
        );
        assert!(!f.config.workspace.join("b").exists());
        let recovery = trash["output"]["recovery"].as_str().unwrap();
        done(
            &h,
            "restore",
            Request::Restore {
                recovery: recovery.into(),
                destination: "restored".into(),
                expected_sha256: digest(b"new"),
            },
        );
        done(
            &h,
            "old",
            Request::Restore {
                recovery: backup.into(),
                destination: "original".into(),
                expected_sha256: digest(b"old"),
            },
        );
        let found = done(
            &h,
            "search",
            Request::Find {
                name_contains: "restore".into(),
            },
        );
        assert_eq!(found["output"]["entries"][0]["path"], "restored");
        assert_eq!(
            fs::read(f.config.workspace.join("restored")).unwrap(),
            b"new"
        );
        assert_eq!(
            fs::read(f.config.workspace.join("original")).unwrap(),
            b"old"
        );
        let bad = submit(
            &h,
            "stale",
            Request::Replace {
                path: "restored".into(),
                text: "wrong".into(),
                expected_sha256: digest(b"old"),
            },
        );
        let state = wait(&h, bad.id);
        assert_eq!(state.state, State::Interrupted);
        assert_eq!(state.dispatches, 0);
        assert_eq!(
            fs::read(f.config.workspace.join("restored")).unwrap(),
            b"new"
        );
        w.shutdown().unwrap();
    }
    #[test]
    fn expired_intent_cannot_launch_record_a_receipt_or_complete() {
        let f = Fixture::new();
        let scope = f.scope();
        let mut r = f.runtime();
        let req = Request::Create {
            path: "late".into(),
            text: "no".into(),
        };
        let t = r.local_submit("late", "label", &req, &scope, 2).unwrap();
        r.start(t.id, 3).unwrap();
        let a = r.local_prepare(t.id, 4).unwrap();
        assert_eq!(
            r.local_dispatch_allowed(t.id, a, 5004).unwrap_err(),
            Error::Budget
        );
        assert_eq!(
            r.save_receipt(t.id, a, "{}", 5004).unwrap_err(),
            Error::Budget
        );
        assert_eq!(r.local_verified(t.id, a, 5004).unwrap_err(), Error::Budget);
        assert_eq!(r.complete(t.id, 5004).unwrap_err(), Error::State);
        assert!(!f.config.workspace.join("late").exists());
    }
    #[test]
    fn coordinator_and_executor_paths_cannot_overlap_the_workspace() {
        for path in [
            "/fixture",
            "/fixture/account",
            "/fixture/account/.ssh",
            "/fixture/account/.ssh/nested",
        ] {
            assert!(workspace_role(Path::new(path), Path::new("/fixture/account")).is_err());
        }
        assert!(workspace_role(
            Path::new("/fixture/account/workspace"),
            Path::new("/fixture/account")
        )
        .is_ok());
        let f = Fixture::new();
        let inside = f.config.workspace.join("coordinator");
        drop(Runtime::initialize(&inside, "fixture", POLICY, 1048576).unwrap());
        assert!(Worker::start_local(&inside, "fixture", f.config.clone()).is_err());
        let mut config = f.config.clone();
        config.binary = config.workspace.join("executor");
        fs::copy(&f.config.binary, &config.binary).unwrap();
        fs::set_permissions(&config.binary, fs::Permissions::from_mode(0o700)).unwrap();
        assert!(Worker::start_local(&f.store, "fixture", config).is_err());
        // A workspace nested in the coordinator store is rejected as well.
        let mut config = f.config.clone();
        config.workspace = f.store.join("work");
        fs::create_dir(&config.workspace).unwrap();
        fs::set_permissions(&config.workspace, fs::Permissions::from_mode(0o700)).unwrap();
        Workspace::open(
            &config.workspace,
            Limits {
                bytes: 1048576,
                entries: 256,
                reserve_bytes: 65536,
            },
        )
        .unwrap()
        .execute(Request::Initialize {}, &budget().unwrap())
        .unwrap();
        assert!(Worker::start_local(&f.store, "fixture", config).is_err());
    }
    #[test]
    #[ignore = "subprocess-only fixture"]
    fn crash_child() {
        let store = PathBuf::from(std::env::var_os("ATOMOS_LOCAL_CRASH_STORE").unwrap());
        let config: Config =
            serde_json::from_str(&std::env::var("ATOMOS_LOCAL_CRASH_CONFIG").unwrap()).unwrap();
        let scope = Scope::open(config).unwrap();
        let mut r = Runtime::open(&store, "fixture", POLICY).unwrap();
        let clock = Clock::new().unwrap();
        r.recover(clock.now().unwrap()).unwrap();
        let req = Request::Create {
            path: "x".into(),
            text: "only once".into(),
        };
        let t = r
            .local_submit("key", "label", &req, &scope, clock.now().unwrap())
            .unwrap();
        r.start(t.id, clock.now().unwrap()).unwrap();
        let stage = std::env::var("ATOMOS_LOCAL_CRASH_STAGE").unwrap();
        if stage != "before_intent" {
            let a = r.local_prepare(t.id, clock.now().unwrap()).unwrap();
            if stage != "after_intent" {
                let mut child = Running::start(&scope, &req).unwrap();
                let out = loop {
                    if let Some(out) = child.poll().unwrap() {
                        break out;
                    }
                    thread::sleep(Duration::from_millis(5))
                };
                if stage != "after_effect" {
                    r.save_receipt(t.id, a, &out, clock.now().unwrap()).unwrap();
                }
                if stage == "after_verify" {
                    scope.verify(&req, &out).unwrap();
                    r.local_verified(t.id, a, clock.now().unwrap()).unwrap();
                }
            }
        }
        println!("READY");
        std::io::stdout().flush().unwrap();
        loop {
            thread::sleep(Duration::from_secs(1))
        }
    }
}
