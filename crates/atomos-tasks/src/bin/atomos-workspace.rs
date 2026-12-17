#![forbid(unsafe_code)]
//! Single-owner sample workspace. SSH carries a bounded request, never a worker lifetime.
#[path = "shared/input.rs"]
mod input;

use atomos_tasks::{
    local::{
        occurrence_key, Config, ReportProcedure, ScheduleCommand, ScheduleSpec, POLICY,
        SAMPLE_GOAL as GOAL,
    },
    worker::{Command, Handle, Response, ServiceError, Worker},
    Error, Runtime, State, Task,
};
use atomos_tools::{digest, Budget, Limits, Request, Workspace};
use rustix::event::{poll, PollFd, PollFlags, Timespec};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    env, fs,
    io::{self, Read, Write},
    net::Shutdown,
    os::unix::{
        fs::{DirBuilderExt, FileTypeExt, MetadataExt, PermissionsExt},
        net::{UnixListener, UnixStream},
    },
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};

#[path = "atomos-workspace/learning.rs"]
mod learning;
#[path = "atomos-workspace/preview.rs"]
mod preview;
#[path = "atomos-workspace/project.rs"]
mod project;

const SOCKET: &str = "worker.sock";
const LIMIT: usize = 1024;
const SAMPLE: &[u8] = include_bytes!("../../../atomos-tools/fixtures/sample-report.txt");
const RESERVE: u64 = 1 << 20;
const QUOTA: u64 = 1 << 20;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn check(ok: bool) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err("invalid workspace".into())
    }
}

fn uid() -> u32 {
    rustix::process::geteuid().as_raw()
}

fn identity() -> Result<String> {
    let m = fs::metadata(".")?;
    check(
        uid() != 0
            && uid() == rustix::process::getuid().as_raw()
            && m.uid() == uid()
            && m.mode() & 0o777 == 0o700,
    )?;
    Ok(format!("u{}-{}-{}", uid(), m.dev(), m.ino()))
}

fn initialize(owner: &str) -> Result<()> {
    check(fs::read_dir(".")?.next().is_none())?;
    let root = env::current_dir()?;
    atomos_tools::check_local_filesystem(&root).map_err(|_| "filesystem")?;
    let dir = root.join("files");
    fs::DirBuilder::new().mode(0o700).create(&dir)?;
    let limits = Limits {
        bytes: QUOTA,
        entries: 16,
        reserve_bytes: RESERVE,
    };
    let budget = Budget::new(Arc::new(AtomicBool::new(false)), Duration::from_secs(4))
        .map_err(|_| "budget")?;
    Workspace::open(&dir, limits)
        .map_err(|_| "workspace")?
        .execute(Request::Initialize {}, &budget)
        .map_err(|_| "initialize")?;
    let mut sample = fs::File::create_new(dir.join("sample-report.txt"))?;
    sample.set_permissions(fs::Permissions::from_mode(0o600))?;
    sample.write_all(SAMPLE)?;
    sample.sync_all()?;
    fs::File::open(&dir)?.sync_all()?;
    drop(Runtime::initialize(
        &root.join("tasks"),
        owner,
        POLICY,
        4 << 20,
    )?);
    project::initialize(owner)?;
    fs::File::open(root)?.sync_all()?;
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Query {
    op: Operation,
    scope: String,
    key: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Operation {
    Submit,
    #[serde(skip)]
    Run,
    Status,
    ReportProof,
    Result,
    Cancel,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RunQuery {
    op: String,
    scope: String,
    key: String,
    procedure: ReportProcedure,
}

fn task(h: &Handle, c: Command) -> Result<Task> {
    match h.request(c) {
        Ok(Response::Task(t)) => Ok(t),
        Err(ServiceError::Unconfirmed | ServiceError::Stopped) => {
            Err(io::Error::from(io::ErrorKind::TimedOut).into())
        }
        _ => Err("refused".into()),
    }
}

fn sample_key(key: &str) -> Result<String> {
    check(
        key.len() == 32
            && key
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()),
    )?;
    Ok(format!("sample:{key}"))
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum ScheduleQuery {
    Schedule {
        scope: String,
        schedule: ScheduleSpec,
    },
    ScheduleStatus {
        scope: String,
        generation: Option<u32>,
    },
    CancelSchedule {
        scope: String,
        generation: u32,
    },
    ScheduledResult {
        scope: String,
        generation: u32,
        occurrence: u8,
    },
    CancelOccurrence {
        scope: String,
        generation: u32,
        occurrence: u8,
    },
}

fn schedule_query(h: &Handle, project: &str, data: &[u8], q: ScheduleQuery) -> Result<Value> {
    use ScheduleQuery::*;
    let (scope, cmd) = match q {
        Schedule { scope, schedule } => {
            let wire: Value = serde_json::from_slice(data)?;
            check(wire["schedule"]["procedure"].is_object())?;
            (scope, ScheduleCommand::Set(schedule))
        }
        ScheduleStatus { scope, generation } => (scope, ScheduleCommand::Status(generation)),
        CancelSchedule { scope, generation } => (scope, ScheduleCommand::Cancel(generation)),
        ScheduledResult {
            scope,
            generation,
            occurrence,
        } => {
            check(scope == project && generation > 0 && (1..=24).contains(&occurrence))?;
            return report_query(h, Operation::Result, occurrence_key(generation, occurrence));
        }
        CancelOccurrence {
            scope,
            generation,
            occurrence,
        } => {
            check(scope == project && generation > 0 && (1..=24).contains(&occurrence))?;
            return report_query(h, Operation::Cancel, occurrence_key(generation, occurrence));
        }
    };
    check(scope == project)?;
    match h.request(Command::Schedule(cmd)) {
        Ok(Response::Schedule(value)) => Ok(value),
        Err(ServiceError::Unconfirmed | ServiceError::Stopped) => {
            Err(io::Error::from(io::ErrorKind::TimedOut).into())
        }
        _ => Err("refused".into()),
    }
}

fn query(h: &Handle, scope: &str, data: &[u8]) -> Result<Value> {
    let q = if let Ok(q) = serde_json::from_slice::<Query>(data) {
        q
    } else if let Ok(run) = serde_json::from_slice::<RunQuery>(data) {
        // Serde structs also accept positional arrays. Require a named object
        // while retaining duplicate-field checks on the original bytes.
        check(
            run.op == "run"
                && run.procedure == ReportProcedure::reviewed()
                && serde_json::from_slice::<Value>(data)?["procedure"].is_object(),
        )?;
        Query {
            op: Operation::Run,
            scope: run.scope,
            key: run.key,
        }
    } else if let Ok(request) = serde_json::from_slice::<learning::Query>(data) {
        check(data.iter().find(|b| !b.is_ascii_whitespace()) == Some(&b'{'))?;
        return learning::query(h, scope, request);
    } else if let Ok(selection) = serde_json::from_slice::<preview::Selection>(data) {
        check(data.iter().find(|b| !b.is_ascii_whitespace()) == Some(&b'{'))?;
        return preview::query(h, scope, selection);
    } else if let Ok(request) = serde_json::from_slice::<ScheduleQuery>(data) {
        return schedule_query(h, scope, data, request);
    } else {
        return project::query(h, scope, data);
    };
    check(q.scope == scope)?;
    let key = sample_key(&q.key)?;
    if matches!(q.op, Operation::ReportProof) {
        check(data.iter().find(|b| !b.is_ascii_whitespace()) == Some(&b'{'))?;
        let t = task(h, Command::ReportByKey { key })?;
        check(t.goal == GOAL && t.state == State::Completed)?;
        // The worker independently checks the admitted action and exact saved
        // receipt. No assessment, summary or client-supplied outcome is evidence.
        let Ok(Response::ReportProof {
            binding,
            completed_ms,
            checked_ms,
        }) = h.request(Command::ReportProof(t.id))
        else {
            return Err("unverified".into());
        };
        return Ok(json!({"verifier":"sample-report-v1","task":t.id,
            "completed_ms":completed_ms,"checked_ms":checked_ms,"binding":binding,
            "source":digest(format!("sample-v1:{scope}:{}", q.key).as_bytes()),
            "expected":12,"received":9,"failed":true}));
    }
    report_query(h, q.op, key)
}

fn report_query(h: &Handle, op: Operation, key: String) -> Result<Value> {
    let mut t = if matches!(op, Operation::Run) {
        task(h, Command::RunSampleCheck { key })?
    } else if matches!(op, Operation::Submit) {
        task(
            h,
            Command::LocalSubmit {
                key,
                goal: GOAL.into(),
                request: Request::SampleReport {},
            },
        )?
    } else {
        match h.request(Command::ReportByKey { key }) {
            Ok(Response::Task(t)) => t,
            Err(ServiceError::Runtime(Error::Missing)) => return Ok(json!({"state":"missing"})),
            _ => return Err("refused".into()),
        }
    };
    check(
        t.goal == GOAL
            && t.report
                .as_ref()
                .is_some_and(|a| a.mock.is_none() && a.decision == "allow"),
    )?;
    if matches!(op, Operation::Cancel) {
        t = task(h, Command::Cancel(t.id))?;
    }
    let mut summary = json!({"id":t.id,"state":match t.state {
            State::Queued=>"queued", State::Running=>"running", State::WaitingApproval=>"waiting_approval",
            State::Cancelling=>"cancelling", State::Interrupted=>"interrupted", State::Completed=>"completed",
            State::Failed=>"failed", State::Cancelled=>"cancelled",
        },
        "dispatches":t.dispatches,"model_calls":0,"route":"local"});
    if let Some(spec) = t.report.as_ref().and_then(|a| a.procedure.as_ref()) {
        summary["procedure"] = json!(spec);
    }
    if matches!(op, Operation::Result) && t.state == State::Completed {
        summary["report"] = saved_report(h, &t)?;
    }
    Ok(summary)
}

// Preserve the original projection for ordinary result requests.
fn saved_report(h: &Handle, t: &Task) -> Result<Value> {
    let Ok(Response::LocalResult(Some(saved))) = h.request(Command::Result(t.id)) else {
        return Err("missing receipt".into());
    };
    let wire: Value = serde_json::from_str(&saved)?;
    let out = &wire["output"];
    check(
        t.dispatches == 1
            && wire["action"]["route"] == "local"
            && wire["action"]["model_calls"] == 0
            && out["result"] == "sample_report"
            && out["status"] == "Failed"
            && out["evidence"] == "Expected 12 records, received 9.",
    )?;
    Ok(learning::report(
        out["status"].as_str().ok_or("status")?,
        out["evidence"].as_str().ok_or("evidence")?,
        false,
    ))
}

fn same_owner(owner: u32, other: u32) -> bool {
    owner != 0 && owner == other
}

fn peer(s: &UnixStream) -> Result<()> {
    check(same_owner(
        uid(),
        rustix::net::sockopt::socket_peercred(s)?.uid.as_raw(),
    ))
}

// EOF frames one message. A trickle of bytes cannot renew the overall deadline.
fn receive(s: &mut UnixStream, timeout: Duration) -> Result<Vec<u8>> {
    let end = Instant::now() + timeout;
    let mut buf = [0; LIMIT + 1];
    let mut used = 0;
    loop {
        s.set_read_timeout(Some(end.saturating_duration_since(Instant::now())))?;
        let n = s.read(&mut buf[used..])?;
        if n == 0 {
            return Ok(buf[..used].to_vec());
        }
        used += n;
        check(used <= LIMIT)?;
    }
}

fn respond(mut s: UnixStream, h: &Handle, scope: &str) -> Result<()> {
    peer(&s)?;
    s.set_write_timeout(Some(Duration::from_secs(1)))?;
    let data = receive(&mut s, Duration::from_secs(1))?;
    let answer = if data == b"scope" {
        json!({"scope":scope})
    } else {
        match query(h, scope, &data) {
            Ok(value) => value,
            Err(e)
                if e.downcast_ref::<io::Error>()
                    .is_some_and(|e| e.kind() == io::ErrorKind::TimedOut) =>
            {
                json!({"error":"unconfirmed"})
            }
            Err(_) => json!({"error":"refused"}),
        }
    };
    let bytes = serde_json::to_vec(&answer)?;
    check(bytes.len() <= LIMIT)?;
    s.write_all(&bytes)?;
    Ok(())
}

fn serve(owner: &str) -> Result<()> {
    let root = env::current_dir()?;
    let config = Config {
        workspace: root.join("files"),
        binary: env::current_exe()?.with_file_name("atomos-tools"),
        max_bytes: QUOTA,
        max_entries: 16,
        reserve_bytes: RESERVE,
    };
    let worker = Worker::start_local(&root.join("tasks"), owner, config).map_err(|_| "startup")?;
    let handle = worker.handle();
    check(handle.matches_local_owner(owner))?;
    let scope =
        digest(format!("sample-v1:{owner}:{}", handle.local_scope().ok_or("scope")?).as_bytes());
    let stop = handle.stop_flag();
    for sig in [signal_hook::consts::SIGTERM, signal_hook::consts::SIGINT] {
        signal_hook::flag::register(sig, stop.clone())?;
    }
    // The exclusive worker lease must precede cleanup of a stale socket.
    match fs::symlink_metadata(SOCKET) {
        Ok(m) => {
            check(m.file_type().is_socket() && m.uid() == uid())?;
            fs::remove_file(SOCKET)?;
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    let listener = UnixListener::bind(SOCKET)?;
    fs::set_permissions(SOCKET, fs::Permissions::from_mode(0o600))?;
    listener.set_nonblocking(true)?;
    let interval = Timespec {
        tv_sec: 0,
        tv_nsec: 100_000_000,
    };
    while !stop.load(Ordering::SeqCst) {
        match poll(
            &mut [PollFd::new(&listener, PollFlags::IN)],
            Some(&interval),
        ) {
            Ok(0) | Err(rustix::io::Errno::INTR) => continue,
            Ok(_) => {}
            Err(e) => return Err(e.into()),
        }
        match listener.accept() {
            Ok((s, _)) => {
                let _ = respond(s, &handle, &scope);
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => continue,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e.into()),
        }
    }
    worker.shutdown()?;
    Ok(())
}

fn request(scope_only: bool) -> Result<()> {
    let input = if scope_only {
        b"scope".to_vec()
    } else {
        let data = input::read_frame(LIMIT)?;
        check(data != b"scope")?;
        data
    };
    let mut socket = UnixStream::connect(SOCKET)?;
    peer(&socket)?;
    socket.set_write_timeout(Some(Duration::from_secs(1)))?;
    socket.write_all(&input)?;
    socket.shutdown(Shutdown::Write)?;
    let data = receive(&mut socket, Duration::from_secs(12))?;
    let reply: Value = serde_json::from_slice(&data)?;
    println!("{}", reply);
    if reply.get("error").is_some() {
        std::process::exit(2)
    }
    Ok(())
}

fn run() -> Result<()> {
    let owner = identity()?;
    match env::args_os().skip(1).collect::<Vec<_>>().as_slice() {
        [mode] if mode == "--init-sample" => initialize(&owner),
        [mode] if mode == "--serve" => serve(&owner),
        [mode] if mode == "--request" => request(false),
        [mode] if mode == "--scope" => request(true),
        _ => Err("mode".into()),
    }
}
fn main() {
    if run().is_err() {
        eprintln!("Workspace unavailable or outcome unconfirmed. Query the original key.");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn owner_must_match_the_kernel_identity() {
        assert!(super::same_owner(1001, 1001));
        assert!(!super::same_owner(1001, 1002));
        assert!(!super::same_owner(0, 0));
        assert!(!super::same_owner(1001, 0));
    }
}
