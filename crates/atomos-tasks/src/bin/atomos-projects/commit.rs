//! One approved package per assignment. Only the trusted worker may supply a
//! simulated Codex reply. A published specification never starts a job by itself.
use super::{
    artifacts, available, changes, check, digest, history, mkdir, open, proposal, repository,
    rules, space, workspace, Plan, Result,
};
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

#[path = "application.rs"]
pub(crate) mod application;
#[path = "collection.rs"]
pub(crate) mod collection;
#[cfg(feature = "offline-program")]
#[path = "program.rs"]
pub(crate) mod program;
#[path = "records.rs"]
pub(crate) mod records;
#[path = "revision.rs"]
pub(crate) mod revision;
#[path = "task_execution.rs"]
pub(crate) mod task_execution;

#[path = "commit_git.rs"]
mod git;
#[path = "readme.rs"]
mod readme;

#[path = "github.rs"]
pub(crate) mod github;
#[path = "github_merge.rs"]
pub(crate) mod github_merge;
#[path = "github_sync.rs"]
pub(in crate::work) mod github_sync;
#[path = "guide_delivery.rs"]
pub(crate) mod guide_delivery;

const SCHEMA:&str="
CREATE TABLE IF NOT EXISTS commit_job(
 task TEXT PRIMARY KEY,project TEXT NOT NULL REFERENCES project(id),change_key TEXT NOT NULL,
 state TEXT NOT NULL,created INTEGER NOT NULL,prompt TEXT,answer TEXT,oid TEXT) STRICT;
CREATE TABLE IF NOT EXISTS commit_event(
 project TEXT NOT NULL,position INTEGER NOT NULL,task TEXT NOT NULL REFERENCES commit_job(task),
 actor TEXT NOT NULL,body TEXT NOT NULL,
 PRIMARY KEY(project,position),FOREIGN KEY(project,position) REFERENCES history(project,position)) STRICT;";

fn now() -> Result<i64> {
    Ok(SystemTime::now()
        .duration_since(UNIX_EPOCH)?
        .as_secs()
        .try_into()?)
}

fn log(tx: &Transaction, id: &str, task: &str, actor: &str, text: &str) -> Result<()> {
    check(!text.is_empty() && text.len() <= 4608)?;
    tx.execute(
        "INSERT INTO history(project,position,kind,recorded_s)
        SELECT ?,max(position)+1,'commit_activity',? FROM history WHERE project=?",
        params![id, now()?, id],
    )?;
    tx.execute(
        "INSERT INTO commit_event SELECT ?,max(position),?,?,? FROM history WHERE project=?",
        params![id, task, actor, text, id],
    )?;
    Ok(())
}

pub(crate) fn annotate(db: &Connection, id: &str, n: i64, event: &mut Value) -> Result<()> {
    let (task, actor, body): (String, String, String) = db.query_row(
        "SELECT task,actor,body FROM commit_event WHERE project=? AND position=?",
        params![id, n],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    event["task"] = json!(task);
    event["actor"] = json!(actor);
    event["text"] = json!(body);
    Ok(())
}

struct Job {
    plan: Plan,
    task: String,
    reuse: bool,
    local: bool,
    numeric: bool,
    prompt: String,
    path: PathBuf,
    bundle: artifacts::Bundle,
}

fn resolve(db: &Connection, root: &Path, anchor: &str, id: &str, change: &str) -> Result<Job> {
    workspace::member(db, anchor, id)?;
    open(db, id)?;
    let path = root.join(id).join("checkout");
    let bound: String = db.query_row("SELECT checkout FROM project WHERE id=?", [id], |r| {
        r.get(0)
    })?;
    check(path == Path::new(&bound))?;
    let (draft, _, _) = changes::published(db, id, change, &path)?;
    let (mut plan, prompt, numeric) = proposal::request(db, id, change, &path)?;
    if let Some(parent) = github_sync::source(db, id, &path, change)? {
        plan.base = parent;
        plan.target = digest(&serde_json::to_vec(&(
            "continued-rule-v1",
            &plan.target,
            &plan.base,
        ))?);
    }
    let mut local = if let Ok(code) = rules::compile(&draft) {
        plan.code = code;
        true
    } else {
        false
    };
    // Reuse only previously installed, reverified work for this exact change.
    // Never import arbitrary checkout code to determine whether it passes.
    let reuse = !artifacts::missing(&path.join(&plan.package))?;
    if reuse {
        let ai = super::verify(db, id, change, &path, false).is_err();
        super::verify(db, id, change, &path, ai)?;
        plan.code = super::resolve(db, id, change, &path, ai)?.code;
        local = true;
    }
    let bundle = artifacts::Bundle::new(&draft);
    let task = digest(&serde_json::to_vec(&(
        "local-commit-v1",
        anchor,
        id,
        change,
        &plan.target,
        reuse,
        &plan.code.files,
        &bundle.files,
        workspace::trash_revision(db, id)?,
    ))?);
    Ok(Job {
        plan,
        task,
        reuse,
        local,
        numeric,
        prompt,
        path,
        bundle,
    })
}

fn preflight(j: &Job) -> Result<()> {
    git::inspect(&j.path)?;
    repository::untracked(
        &j.path,
        &j.bundle.path,
        &format!(
            "openspec/specs/{}",
            &j.bundle.path["openspec/changes/add-".len()..]
        ),
    )?;
    if j.plan.base.0.starts_with("refs/atomos/bases/") {
        for name in [&j.plan.package, &j.bundle.path] {
            check(!readme::present(&j.path, &j.plan.base.1, name)?)?;
        }
    }
    if j.reuse {
        repository::untracked(&j.path, &j.plan.package, &j.plan.package)
    } else {
        available(&j.plan, &j.path)
    }
}

pub(crate) fn assign(
    db: &mut Connection,
    root: &Path,
    anchor: &str,
    id: &str,
    change: &str,
    target: Option<&str>,
) -> Result<Value> {
    check(workspace::exists(db, "commit_job")?)?;
    let j = resolve(db, root, anchor, id, change)?;
    let destination = github::destination(db, id)?;
    let approval = match &destination {
        Some(binding) => github_merge::bind(
            db,
            id,
            digest(&serde_json::to_vec(&("publish-v1", &j.task, binding))?),
        )?,
        None => j.task.clone(),
    };
    if let Some(t) = target {
        check(t == approval)?;
    }
    if let Some((state, oid)) = db
        .query_row(
            "SELECT state,oid FROM commit_job WHERE task=? AND project=?",
            params![j.task, id],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?)),
        )
        .optional()?
    {
        return Ok(json!({"state":state,"task":j.task,"commit":oid}));
    }
    preflight(&j)?;
    if target.is_none() {
        return Ok(
            json!({"target":approval,"auto_merge":github_merge::branch(db,id)?,"github":destination.map(|d|d.0),"path":j.plan.package,"revision":j.plan.revision,
            "base":j.plan.base.1,"local":j.local,"branch":format!("atomos-{}",j.task)}),
        );
    }
    space(root)?;
    let tx = db.transaction()?;
    check(tx.query_row(
        "SELECT count(*)<128 FROM commit_job WHERE project=?",
        [id],
        |r| r.get(0),
    )?)?;
    tx.execute(
        "INSERT INTO commit_job(task,project,change_key,state,created) VALUES(?,?,?,'queued',?)",
        params![j.task, id, change, now()?],
    )?;
    github_sync::remember(&tx, id, &j.task)?;
    if let Some((repo, policy)) = destination {
        tx.execute(
            "INSERT INTO github_delivery VALUES(?,?,?,'assigned')",
            params![j.task, id, policy],
        )?;
        crate::work::queue::stamp(&tx, id, "delivery", &j.task)?;
        log(
            &tx,
            id,
            &j.task,
            "instance",
            &format!("GitHub destination for verified work: {repo}."),
        )?;
    }
    log(
        &tx,
        id,
        &j.task,
        "owner",
        &format!(
            "Implement, test and commit {} from approved revision {} on a new local branch.",
            j.plan.package, j.plan.revision
        ),
    )?;
    history::commit(tx)?;
    Ok(json!({"state":"queued","task":j.task}))
}

fn record(db: &mut Connection, id: &str, task: &str, state: &str, text: &str) -> Result<()> {
    let tx = db.transaction()?;
    check(
        tx.execute(
            "UPDATE commit_job SET state=? WHERE task=? AND project=?",
            params![state, task, id],
        )? == 1,
    )?;
    log(&tx, id, task, "instance", text)?;
    history::commit(tx)
}

pub(crate) fn step(db: &mut Connection, root: &Path, anchor: &str) -> Result<bool> {
    if !workspace::exists(db, "commit_job")? {
        return Ok(false);
    }
    let next = db
        .query_row(
            "SELECT project,change_key,task,created,state,answer FROM commit_job
        WHERE state IN ('queued','candidate','publishing') ORDER BY rowid LIMIT 1",
            [],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, i64>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, Option<String>>(5)?,
                ))
            },
        )
        .optional()?;
    let Some((id, change, task, created, state, answer)) = next else {
        if task_execution::verification::step(db, root, anchor)? {
            return Ok(true);
        }
        return guide_delivery::step(db, root, anchor);
    };
    let mut published = false;
    let result = (|| -> Result<()> {
        #[cfg(feature = "offline-program")]
        if let Some(source) = change.strip_prefix("program:") {
            return program::run(
                db,
                root,
                anchor,
                &id,
                &task,
                source.parse()?,
                &mut published,
            );
        }
        if let Some(source) = change.strip_prefix("records:") {
            if state == "queued" {
                return task_execution::run(db, root, anchor, &id, source.parse()?, &task);
            }
            return records::run(
                db,
                root,
                anchor,
                &id,
                &task,
                source.parse()?,
                &mut published,
            );
        }
        if let Some(source) = change.strip_prefix("application:") {
            return application::run(
                db,
                root,
                anchor,
                &id,
                &task,
                source.parse()?,
                &mut published,
            );
        }
        let mut j = resolve(db, root, anchor, &id, &change)?;
        check(j.task == task)?;
        preflight(&j)?;
        space(root)?;
        if !j.local && answer.is_none() {
            let tx = db.transaction()?;
            tx.execute(
                "UPDATE commit_job SET state='waiting',prompt=? WHERE task=?",
                params![j.prompt, task],
            )?;
            log(&tx,&id,&task,"instance","Checked the repository and approved files. No local rule matches. Waiting for a Codex adapter. No request sent.")?;
            return history::commit(tx);
        }
        if let Some(raw) = answer {
            check(!j.local)?;
            proposal::apply_answer(&mut j.plan, &raw, j.numeric)?;
        }
        if state != "publishing" {
            let message = if j.reuse {
                "Reverified the existing implementation. No Codex request needed"
            } else if j.local {
                "Generated locally without Codex"
            } else {
                "Validated the Codex expression and generated the function"
            };
            record(db,&id,&task,&state,&format!("{message}. Running the approved tests.\n{}\nCases (input and expected output)\n{}",j.plan.code.files["__init__.py"],serde_json::to_string(&j.plan.code.pairs)?))?;
        }
        if let Some(n) = j.plan.code.test()? {
            return record(
                db,
                &id,
                &task,
                "failed",
                &format!("Test {n} failed. No branch created."),
            );
        }
        let count = j.plan.code.pairs.len();
        if state != "publishing" {
            record(
                db,
                &id,
                &task,
                "publishing",
                &format!("{count} tests passed. Preparing an isolated local commit."),
            )?;
        }
        let fresh = resolve(db, root, anchor, &id, &change)?;
        check(fresh.task == task)?;
        preflight(&fresh)?;
        let mut files = std::collections::BTreeMap::new();
        for (name, data) in j.bundle.files {
            files.insert(format!("{}/{name}", j.bundle.path), data);
        }
        for (name, data) in j.plan.code.files {
            files.insert(format!("{}/{name}", j.plan.package), data);
        }
        let oid = git::publish(&j.path, &j.plan.base, &task, created, files)?;
        published = true;
        let tx = db.transaction()?;
        tx.execute(
            "UPDATE commit_job SET state='committed',oid=? WHERE task=?",
            params![oid, task],
        )?;
        let delivery = if github::enqueue(&tx, &id, &task)? {
            "Queued for GitHub publication."
        } else {
            "No push."
        };
        log(&tx,&id,&task,"instance",&format!("Committed the specification, function and tests on atomos-{task}.\nCommit {oid}\n{count} tests passed. {delivery}"))?;
        history::commit(tx)
    })();
    if published {
        result?;
        return Ok(true);
    }
    if result.is_err() {
        let publishing: bool = db.query_row(
            "SELECT state='publishing' FROM commit_job WHERE task=?",
            [&task],
            |r| r.get(0),
        )?;
        if publishing {
            record(
                db,
                &id,
                &task,
                "inspect",
                &format!(
                    "Commit status uncertain. Inspect atomos-{task} before continuing. No retry."
                ),
            )?;
        } else {
            record(db,&id,&task,"blocked","Stopped before commit. Check the assignment, repository, specification and candidate.")?;
        }
    }
    Ok(true)
}

// Re-derive every disclosure from immutable approved inputs while holding the catalog lock.
fn disclosure(
    db: &Connection,
    root: &Path,
    anchor: &str,
    id: &str,
    task: &str,
    state: &str,
) -> Result<Value> {
    let (change, prompt): (String, String) = db.query_row(
        "SELECT change_key,prompt FROM commit_job WHERE project=? AND task=? AND state=?",
        params![id, task, state],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    if let Some(source) = change.strip_prefix("records:") {
        check(records::current(db, root, anchor, id, task, source.parse()?)? == prompt)?;
    } else {
        let job = resolve(db, root, anchor, id, &change)?;
        check(!job.local && job.task == task && job.prompt == prompt)?;
        preflight(&job)?;
    }
    check(!db.query_row("SELECT EXISTS(SELECT 1 FROM commit_job WHERE task<>? AND state IN ('sending','rehearsing','interrupted'))",[task],|r|r.get::<_,bool>(0))?)?;
    let serial: i64 = if workspace::exists(db, "chat_grant")? {
        check(!db.query_row("SELECT EXISTS(SELECT 1 FROM chat_grant WHERE phase NOT IN ('closed','expired','paused'))",[],|r|r.get::<_,bool>(0))?)?;
        db.query_row("SELECT coalesce(sum(serial),0) FROM chat_grant", [], |r| {
            r.get(0)
        })?
    } else {
        0
    };
    Ok(json!({"project":id,"task":task,"prompt":prompt,"serial":serial}))
}

// Local operator channel only. The browser cannot manufacture replies.
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Action {
    Enable {},
    Disclosure {
        project: String,
        task: String,
    },
    Authorize {
        project: String,
        task: String,
        serial: i64,
        simulated: bool,
    },
    Recheck {
        project: String,
        task: String,
        serial: i64,
        simulated: bool,
    },
    Settle {
        project: String,
        task: String,
        simulated: bool,
        outcome: String,
        text: Option<String>,
        input: Option<u64>,
        output: Option<u64>,
    },
    Next {},
    NextDesign {
        project: String,
    },
    Tool {
        project: String,
        task: String,
        state: String,
    },
    Claim {
        project: String,
        task: String,
    },
    Answer {
        project: String,
        task: String,
        text: String,
    },
    Stop {
        project: String,
        task: String,
    },
}

pub(crate) fn control(anchor: &str) -> Result<Value> {
    handle(anchor, false)
}

pub(crate) fn writing(anchor: &str) -> Result<Value> {
    handle(anchor, true)
}

fn document_job(db: &Connection, anchor: &str, project: &str, task: &str) -> Result<()> {
    workspace::member(db, anchor, project)?;
    open(db, project)?;
    let prompt: String = db.query_row(
        "SELECT prompt FROM commit_job WHERE project=? AND task=? AND change_key GLOB 'records:*'",
        params![project, task],
        |row| row.get(0),
    )?;
    check(prompt.starts_with(records::documents::HEADER))
}

pub(crate) fn document_preview(
    db: &Connection,
    root: &Path,
    anchor: &str,
    id: &str,
    task: &str,
) -> Result<Value> {
    document_job(db, anchor, id, task)?;
    disclosure(db, root, anchor, id, task, "waiting")
}

// Skip untouched legacy maintenance designs without starving unrelated work.
fn provider_job(db: &Connection, project: Option<&str>) -> Result<Option<(String, String)>> {
    let mut q = db.prepare(
        "SELECT project,task,change_key FROM commit_job
        WHERE (?1 IS NULL AND state IN ('waiting','tool_missing'))
        OR (project=?1 AND state='waiting' AND change_key GLOB 'records:*')
        ORDER BY rowid LIMIT 4096",
    )?;
    let mut rows = q.query([project])?;
    while let Some(row) = rows.next()? {
        let id: String = row.get(0)?;
        let change: String = row.get(2)?;
        if let Some(source) = change.strip_prefix("records:") {
            if crate::work::assisted::clarification::assignment(db, &id, source.parse()?)
                .is_ok_and(|a| task_execution::relevant(&a))
            {
                continue;
            }
        }
        return Ok(Some((id, row.get(1)?)));
    }
    Ok(None)
}

fn handle(anchor: &str, writing_only: bool) -> Result<Value> {
    use super::super::super::{acquire, input};
    let action: Action = serde_json::from_slice(&input::read_frame(8192)?)?;
    let (_lock, root, mut db, enabled) = acquire(false, false, true)?;
    check(enabled && super::super::enabled(&db, anchor)?)?;
    open(&db, anchor)?;
    space(&root)?;
    if writing_only {
        let (id, task) = match &action {
            Action::Disclosure { project, task }
            | Action::Authorize {
                project,
                task,
                simulated: false,
                ..
            }
            | Action::Recheck {
                project,
                task,
                simulated: false,
                ..
            }
            | Action::Settle {
                project,
                task,
                simulated: false,
                ..
            } => (project, task),
            _ => return Err("writing review only".into()),
        };
        document_job(&db, anchor, id, task)?;
    }
    let (id, task, answer) = match action {
        Action::Enable {} => {
            let tx = db.transaction()?;
            tx.execute_batch(SCHEMA)?;
            history::commit(tx)?;
            return Ok(json!({"state":"enabled"}));
        }
        Action::Disclosure { project, task } => {
            return disclosure(&db, &root, anchor, &project, &task, "waiting")
        }
        Action::Authorize {
            ref project,
            ref task,
            serial,
            simulated,
        }
        | Action::Recheck {
            ref project,
            ref task,
            serial,
            simulated,
        } => {
            let claimed = if simulated { "rehearsing" } else { "sending" };
            let claim = matches!(action, Action::Authorize { .. });
            let preview = disclosure(
                &db,
                &root,
                anchor,
                project,
                task,
                if claim { "waiting" } else { claimed },
            )?;
            check(preview["serial"] == serial)?;
            if claim {
                let label = if simulated {
                    "offline simulation"
                } else {
                    "approved personal plan"
                };
                record(
                    &mut db,
                    project,
                    task,
                    claimed,
                    &format!(
                        "Codex request · {label} · turn/start\n{}",
                        preview["prompt"].as_str().ok_or("prompt")?
                    ),
                )?;
            }
            return Ok(preview);
        }
        Action::Settle {
            project,
            task,
            simulated,
            outcome,
            text,
            input,
            output,
        } => {
            let status = if simulated { "rehearsing" } else { "sending" };
            let tx = db.transaction()?;
            let (next,message)=match (outcome.as_str(),text,input,output) {
                ("answered",Some(raw),Some(i),Some(o)) if !raw.trim().is_empty() && raw.len()<=4096 && i<=922000 && (1..=128000).contains(&o) => {
                    log(&tx,&project,&task,if simulated {"codex"} else {"codex_live"},&raw)?;
                    tx.execute("UPDATE commit_job SET answer=? WHERE task=? AND project=?",params![raw,task,project])?;
                    ("candidate",format!("Codex returned an unverified proposal. {i} input and {o} output tokens. Checking the proposal against the assignment."))
                }
                ("paused",None,None,None)=>("paused","Usage limit reached. Task paused. No automatic resend.".into()),
                ("unknown",None,None,None)=>("interrupted","Delivery or settlement uncertain. Check the saved receipt. No automatic resend.".into()),
                _=>return Err("invalid settlement".into())
            };
            check(
                tx.execute(
                    "UPDATE commit_job SET state=? WHERE project=? AND task=? AND state=? AND change_key NOT GLOB 'utility:*' AND change_key NOT GLOB 'update:*'",
                    params![next, project, task, status],
                )? == 1,
            )?;
            log(&tx, &project, &task, "instance", &message)?;
            history::commit(tx)?;
            return Ok(json!({"state":next}));
        }
        Action::NextDesign { project } => {
            workspace::member(&db, anchor, &project)?;
            open(&db, &project)?;
            let task = provider_job(&db, Some(&project))?.map(|(_, task)| task);
            return match task {
                Some(task) => disclosure(&db, &root, anchor, &project, &task, "waiting"),
                None => Ok(Value::Null),
            };
        }
        Action::Next {} => {
            let pending = provider_job(&db, None)?;
            let Some((id, task)) = pending else {
                return Ok(Value::Null);
            };
            let change: String = db.query_row(
                "SELECT change_key FROM commit_job WHERE task=?",
                [&task],
                |r| r.get(0),
            )?;
            let valid = if let Some(source) = change.strip_prefix("records:") {
                records::current(&db, &root, anchor, &id, &task, source.parse()?).is_ok()
            } else {
                resolve(&db, &root, anchor, &id, &change)
                    .is_ok_and(|j| j.task == task && !j.local && preflight(&j).is_ok())
            };
            if !valid {
                record(
                    &mut db,
                    &id,
                    &task,
                    "blocked",
                    "Assignment changed before tool selection. No request sent.",
                )?;
                return Ok(Value::Null);
            }
            return Ok(json!({"project":id,"task":task}));
        }
        Action::Tool {
            project,
            task,
            state,
        } => {
            workspace::member(&db, anchor, &project)?;
            let prior: String = db.query_row(
                "SELECT state FROM commit_job WHERE project=? AND task=?",
                params![project, task],
                |r| r.get(0),
            )?;
            check(matches!(prior.as_str(), "waiting" | "tool_missing"))?;
            let (next,body)=match state.as_str(){
                "installed"=>("waiting","Installed the pinned Codex executable in the private tool cache and verified its checksum."),
                "ready"=>("waiting","Verified the cached Codex executable."),
                "unavailable"=>("tool_missing","Waiting for a verified Codex executable. No model call."),
                _=>return Err("tool".into())
            };
            if next != "tool_missing" || prior != next {
                record(&mut db, &project, &task, next, body)?;
            }
            return Ok(json!({"state":next}));
        }
        Action::Claim { project, task } => (project, task, None),
        Action::Answer {
            project,
            task,
            text,
        } => (project, task, Some(text)),
        Action::Stop { project, task } => {
            workspace::member(&db, anchor, &project)?;
            check(db.query_row("SELECT EXISTS(SELECT 1 FROM commit_job WHERE project=? AND task=? AND state IN ('waiting','tool_missing','claimed'))",params![project,task],|r|r.get(0))?)?;
            record(
                &mut db,
                &project,
                &task,
                "stopped",
                "Codex work stopped. No retry or commit.",
            )?;
            return Ok(json!({"state":"stopped"}));
        }
    };
    workspace::member(&db, anchor, &id)?;
    let (change, state, prompt): (String, String, String) = db.query_row(
        "SELECT change_key,state,prompt FROM commit_job WHERE project=? AND task=?",
        params![id, task],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    if let Some(raw) = answer {
        check(state == "claimed" && !raw.is_empty() && raw.len() <= 4096)?;
        let tx = db.transaction()?;
        tx.execute(
            "UPDATE commit_job SET state='candidate',answer=? WHERE task=?",
            params![raw, task],
        )?;
        log(&tx, &id, &task, "codex", &raw)?;
        log(
            &tx,
            &id,
            &task,
            "instance",
            "Codex turn completed. Checking the response against the allowed expression grammar.",
        )?;
        history::commit(tx)?;
        return Ok(json!({"state":"candidate"}));
    }
    check(state == "waiting")?;
    let j = resolve(&db, &root, anchor, &id, &change)?;
    check(!j.local && j.task == task && j.prompt == prompt)?;
    preflight(&j)?;
    record(
        &mut db,
        &id,
        &task,
        "claimed",
        &format!("Codex request · offline simulation · turn/start\n{prompt}"),
    )?;
    Ok(json!({"prompt":prompt,"task":task}))
}
