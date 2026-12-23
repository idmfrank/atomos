//! Owner-assigned local operations. The only outside effect is a simulation
//! committed in SQLite. No transport, shell, browser or model entry point.
use super::{changes, check, digest, history::commit, key, open, space, Result};
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

const SCHEMA: &str = "
CREATE TABLE assignment(
 token TEXT PRIMARY KEY,project TEXT NOT NULL REFERENCES project(id),job TEXT NOT NULL,
 authority TEXT NOT NULL,publication TEXT UNIQUE,state TEXT NOT NULL,
 evidence TEXT,expires INTEGER,request TEXT,consumed INTEGER NOT NULL DEFAULT 0,
 UNIQUE(project,token)
) STRICT;
CREATE TABLE assignment_event(
 project TEXT NOT NULL,position INTEGER NOT NULL,token TEXT NOT NULL,state TEXT NOT NULL,
 PRIMARY KEY(project,position),
 FOREIGN KEY(project,position) REFERENCES history(project,position),
 FOREIGN KEY(project,token) REFERENCES assignment(project,token)
) STRICT;
CREATE TABLE simulated_notice(
 token TEXT PRIMARY KEY REFERENCES assignment(token),request TEXT UNIQUE NOT NULL
) STRICT;";

fn version(db: &Connection) -> Result<i64> {
    Ok(db.query_row("PRAGMA main.user_version", [], |r| r.get(0))?)
}

pub(super) fn enable(db: &mut Connection, root: &Path) -> Result<Value> {
    let v = version(db)?;
    if matches!(v, 3 | 4) {
        space(root)?;
        let tx = db.transaction()?;
        tx.execute_batch(SCHEMA)?;
        tx.pragma_update(None, "user_version", v + 2)?;
        commit(tx)?;
    }
    check(matches!(version(db)?, 5..=8))?;
    Ok(json!({"state":"execution_enabled","network":false}))
}

#[derive(Deserialize, Serialize, PartialEq)]
#[serde(tag = "operation", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Job {
    CheckCatalog {},
    #[cfg(feature = "workspace-work")]
    Edit {
        change: String,
        previous: String,
        target: String,
        epoch: i64,
        ai: bool,
    },
    #[cfg(feature = "workspace-work")]
    Proposal {
        change: String,
        target: String,
        epoch: i64,
    },
    #[cfg(feature = "workspace-work")]
    Implement {
        change: String,
        target: String,
        epoch: i64,
    },
    #[cfg(feature = "workspace-work")]
    AuditSpecs {
        commit: String,
    },
    PublishChange {
        change: String,
        publication: String,
        simulate_notice: bool,
    },
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Action {
    Submit { job: Job },
    Status {},
    Cancel {},
    Revoke {},
    Decide { request: String, allow: bool },
}

struct Task {
    job: Job,
    authority: String,
    state: String,
    evidence: Option<String>,
    expires: Option<i64>,
    request: Option<String>,
    consumed: bool,
}

pub(super) fn now() -> Result<i64> {
    Ok(SystemTime::now()
        .duration_since(UNIX_EPOCH)?
        .as_secs()
        .try_into()?)
}

fn load(db: &Connection, id: &str, k: &str) -> Result<Option<Task>> {
    Ok(db
        .query_row(
            "SELECT job,authority,state,evidence,expires,request,consumed
        FROM assignment WHERE project=? AND token=?",
            params![id, k],
            |r| {
                let raw: String = r.get(0)?;
                Ok(Task {
                    job: serde_json::from_str(&raw).map_err(|_| rusqlite::Error::InvalidQuery)?,
                    authority: r.get(1)?,
                    state: r.get(2)?,
                    evidence: r.get(3)?,
                    expires: r.get(4)?,
                    request: r.get(5)?,
                    consumed: r.get(6)?,
                })
            },
        )
        .optional()?)
}

// Include the current local policy, owner, root and verified repository pin.
// The digest detects drift. Only the trusted OS owner submits assignments.
pub(super) fn authority(db: &Connection, id: &str, k: &str, job: &Job) -> Result<String> {
    let scope: (String, i64, i64, String) = db.query_row(
        "SELECT root,owner,policy,binding FROM catalog,project WHERE project.id=?",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    )?;
    Ok(digest(&serde_json::to_vec(&(
        "local-execution-v1",
        scope,
        id,
        k,
        job,
    ))?))
}

fn preview(expires: i64) -> Value {
    let payload = json!({"files_match":true,"file_count":4});
    json!({"simulated":true,"destination":"https://review.invalid/checks","method":"POST",
        "reason":"Report the local file check outside the assigned repository",
        "payload_sha256":digest(payload.to_string().as_bytes()),"payload":payload,
        "policy":"local-execution-v1","uses":1,"retries":0,"cost":0,"expires_s":expires})
}

fn request(t: &Task, expires: i64) -> Result<String> {
    Ok(digest(&serde_json::to_vec(&(
        "notify-v1",
        &t.authority,
        preview(expires),
    ))?))
}

fn status(db: &Connection, id: &str, k: &str) -> Result<Value> {
    let Some(t) = load(db, id, k)? else {
        return Ok(json!({"state":"missing"}));
    };
    let mut result = json!({"project":id,"task":k,"state":t.state,"local_evidence":t.evidence,
        "simulated_notice_consumed":t.consumed,"network_calls":0});
    #[cfg(feature = "workspace-work")]
    let proposal = matches!(t.job, Job::Proposal { .. } | Job::Edit { ai: true, .. });
    #[cfg(feature = "workspace-work")]
    let edit = matches!(t.job, Job::Edit { .. });
    match t.job {
        #[cfg(feature = "workspace-work")]
        Job::Implement { change, .. } | Job::Proposal { change, .. } | Job::Edit { change, .. } => {
            if proposal {
                result.as_object_mut().unwrap().remove("network_calls");
            }
            result["operation"] = json!(if edit {
                "edit"
            } else if proposal {
                "proposal"
            } else {
                "implement"
            });
            result["change"] = json!(change);
            result["local_evidence"] = Value::Null;
            if matches!(t.state.as_str(), "completed" | "failed") {
                result["report"] = serde_json::from_str(t.evidence.as_deref().ok_or("report")?)?;
                if edit {
                    result["report"]
                        .as_object_mut()
                        .ok_or("report")?
                        .remove("installed");
                }
            }
        }
        #[cfg(feature = "workspace-work")]
        Job::AuditSpecs { commit } => {
            result["operation"] = json!("audit_specs");
            result["commit"] = json!(commit);
            if t.state == "completed" {
                result["audit"] = serde_json::from_str(t.evidence.as_deref().ok_or("report")?)?;
                result["local_evidence"] = json!("layout_checked");
            }
        }
        Job::CheckCatalog {} => result["operation"] = json!("check_catalog"),
        Job::PublishChange { change, .. } => {
            result["operation"] = json!("publish_change");
            result["change"] = json!(change);
        }
    }
    if t.state == "waiting_approval" {
        let expires = t.expires.ok_or("expiry")?;
        result["outside"] = preview(expires);
        if now()? < expires {
            result["request"] = json!(t.request);
        } else {
            result["expired"] = json!(true);
        }
    }
    Ok(result)
}

pub(super) fn record(tx: Transaction, id: &str, k: &str, state: &str) -> Result<()> {
    record_in(&tx, id, k, state)?;
    commit(tx)
}

pub(super) fn record_in(tx: &Transaction<'_>, id: &str, k: &str, state: &str) -> Result<()> {
    check(
        tx.execute(
            "UPDATE assignment SET state=? WHERE project=? AND token=?",
            params![state, id, k],
        )? == 1,
    )?;
    tx.execute(
        "INSERT INTO history(project,position,kind,recorded_s)
        SELECT ?,max(position)+1,'assignment',? FROM history WHERE project=?",
        params![id, now()?, id],
    )?;
    tx.execute(
        "INSERT INTO assignment_event SELECT ?,max(position),?,? FROM history WHERE project=?",
        params![id, k, state, id],
    )?;
    if k.starts_with("schedule-") {
        super::schedule::transition(tx, id, k, state)?;
    }
    Ok(())
}

pub(super) fn annotate(db: &Connection, id: &str, n: i64, e: &mut Value) -> Result<()> {
    let (task, state): (String, String) = db.query_row(
        "SELECT token,state FROM assignment_event
        WHERE project=? AND position=?",
        params![id, n],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    e["task"] = json!(task);
    e["actor"] = json!(if matches!(
        state.as_str(),
        "awaiting_proposal" | "queued" | "approved" | "denied" | "cancelled" | "revoked"
    ) {
        "owner"
    } else {
        "instance"
    });
    if let Some(token) = task.strip_prefix("schedule-") {
        key(token)?;
        if state == "queued" {
            e["actor"] = json!("instance");
        }
        let (generation, position): (i64, i64) = db.query_row(
            "SELECT generation,position FROM occurrence WHERE project=? AND task=?",
            params![id, task],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        e["generation"] = json!(generation);
        e["occurrence"] = json!(position);
    }
    #[cfg(feature = "workspace-work")]
    if let Some(t) = load(db, id, &task)? {
        match &t.job {
            Job::CheckCatalog {} => e["operation"] = json!("check_catalog"),
            Job::AuditSpecs { .. } => e["operation"] = json!("audit_specs"),
            Job::PublishChange { .. } => e["operation"] = json!("publish_change"),
            _ => {}
        }
        if matches!(
            t.job,
            Job::Implement { .. } | Job::Proposal { .. } | Job::Edit { .. }
        ) {
            if let Job::Edit { ai, .. } = t.job {
                e["operation"] = json!("edit");
                if ai && state == "queued" {
                    e["actor"] = json!("instance");
                }
            } else if matches!(t.job, Job::Proposal { .. }) {
                e["operation"] = json!("proposal");
                if state == "queued" {
                    e["actor"] = json!("instance");
                }
            } else {
                e["operation"] = json!("implement");
            }
            if matches!(state.as_str(), "completed" | "failed") {
                let report: Value = serde_json::from_str(t.evidence.as_deref().ok_or("report")?)?;
                if state == "completed" {
                    e["tests_passed"] = report["passed"].clone();
                } else {
                    e["failed_case"] = report["failed_case"].clone();
                }
            }
        }
    }
    e["state"] = json!(state);
    Ok(())
}

pub(super) fn room(db: &Connection) -> Result<bool> {
    let (total, active): (i64, i64) = db.query_row(
        "SELECT count(*),count(*) FILTER
        (WHERE state IN ('awaiting_proposal','queued','running','waiting_approval','approved')) FROM assignment",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    Ok(total < 128 && active < 16)
}

pub(super) fn submit(
    db: &mut Connection,
    root: &Path,
    id: &str,
    k: &str,
    job: Job,
    workspace: bool,
) -> Result<Value> {
    if let Some(t) = load(db, id, k)? {
        check(t.job == job)?;
        if workspace {
            check(db.query_row(
                "SELECT EXISTS(SELECT 1 FROM workspace_job WHERE token=? AND project=?)",
                params![k, id],
                |r| r.get(0),
            )?)?;
        }
        return status(db, id, k);
    }
    if !room(db)? {
        return Ok(json!({"state":"capacity"}));
    }
    let proof = match &job {
        Job::PublishChange {
            change,
            publication,
            ..
        } => {
            key(change)?;
            let review = changes::apply(db, root, id, change, changes::Action::Review)?;
            check(
                review["record"]["state"] == "approved"
                    && review["publication"] == publication.as_str(),
            )?;
            Some(publication)
        }
        #[cfg(feature = "workspace-work")]
        Job::Proposal { .. } | Job::Edit { ai: true, .. } => {
            return Err("use proposal review".into())
        }
        #[cfg(feature = "workspace-work")]
        Job::AuditSpecs { .. } | Job::Implement { .. } | Job::Edit { ai: false, .. } => {
            check(workspace)?;
            None
        }
        Job::CheckCatalog {} => None,
    };
    let grant = authority(db, id, k, &job)?;
    let tx = db.transaction()?;
    tx.execute(
        "INSERT INTO assignment(token,project,job,authority,publication,state)
        VALUES(?,?,?,?,?,'queued')",
        params![k, id, serde_json::to_string(&job)?, grant, proof],
    )?;
    if workspace {
        tx.execute(
            "INSERT INTO workspace_job(project,token) VALUES(?,?)",
            params![id, k],
        )?;
    }
    record(tx, id, k, "queued")?;
    status(db, id, k)
}

fn covered(db: &Connection, id: &str, k: &str, t: &Task) -> Result<()> {
    open(db, id)?;
    check(authority(db, id, k, &t.job)? == t.authority)
}

fn eligible(db: &Connection, id: &str, k: &str, t: &Task) -> Result<()> {
    covered(db, id, k, t)?;
    let Job::PublishChange {
        change,
        publication,
        simulate_notice: true,
    } = &t.job
    else {
        return Err("job".into());
    };
    changes::confirm_files(db, id, change, publication)?;
    let expires = t.expires.ok_or("expiry")?;
    check(!t.consumed && t.request.as_ref() == Some(&request(t, expires)?) && now()? < expires)
}

pub(super) fn apply(
    db: &mut Connection,
    root: &Path,
    id: &str,
    k: &str,
    action: Action,
) -> Result<Value> {
    check(matches!(version(db)?, 5..=8))?;
    if let Some(token) = k.strip_prefix("schedule-") {
        check(!matches!(action, Action::Submit { .. }))?;
        key(token)?;
    } else {
        key(k)?;
    }
    key(id)?;
    // The same owner can stop queued work even if a checkout goes missing.
    if !matches!(action, Action::Cancel {} | Action::Revoke {}) {
        open(db, id)?;
    }
    match action {
        Action::Status {} => return status(db, id, k),
        Action::Submit { job } => {
            space(root)?;
            return submit(db, root, id, k, job, false);
        }
        _ => {}
    }
    let t = load(db, id, k)?.ok_or("task")?;
    let next = match action {
        Action::Cancel {} | Action::Revoke {} => {
            check(matches!(
                t.state.as_str(),
                "queued" | "running" | "waiting_approval" | "approved"
            ))?;
            #[cfg(feature = "workspace-work")]
            if matches!(
                &t.job,
                Job::Implement { .. } | Job::Proposal { .. } | Job::Edit { .. }
            ) {
                check(t.state == "queued")?;
            }
            if matches!(action, Action::Cancel {}) {
                "cancelled"
            } else {
                "revoked"
            }
        }
        Action::Decide { request, allow } => {
            check(t.state == "waiting_approval" && t.request.as_ref() == Some(&request))?;
            if now()? >= t.expires.ok_or("expiry")? {
                "expired"
            } else if !allow {
                "denied"
            } else {
                eligible(db, id, k, &t)?;
                "approved"
            }
        }
        _ => unreachable!(),
    };
    record(db.transaction()?, id, k, next)?;
    Ok(json!({"task":k,"state":next,"local_evidence":t.evidence}))
}

fn check_catalog(db: &Connection, root: &Path) -> Result<()> {
    space(root)?;
    check(db.query_row("PRAGMA main.quick_check(1)", [], |r| r.get::<_, String>(0))? == "ok")?;
    check(db.query_row("PRAGMA guard.quick_check(1)", [], |r| r.get::<_, String>(0))? == "ok")?;
    check(db.query_row(
        "SELECT NOT EXISTS(SELECT 1 FROM pragma_foreign_key_check)",
        [],
        |r| r.get(0),
    )?)
}

// The directory lease serializes the immutable intent, change publication
// and its read-back. A restarted worker uses the same publication identity.
fn local(db: &mut Connection, root: &Path, id: &str, _k: &str, t: &Task) -> Result<(String, bool)> {
    match &t.job {
        #[cfg(feature = "workspace-work")]
        Job::Implement { .. } | Job::Proposal { .. } | Job::Edit { .. } => Ok((
            super::work::implementation::run(db, root, id, _k, &t.job, t.evidence.as_deref())?,
            false,
        )),
        #[cfg(feature = "workspace-work")]
        Job::AuditSpecs { commit } => Ok((super::work::audit(db, root, id, commit)?, false)),
        Job::CheckCatalog {} => {
            check_catalog(db, root)?;
            Ok(("catalog_checked".into(), false))
        }
        Job::PublishChange {
            change,
            publication,
            simulate_notice,
        } => {
            let result = changes::apply(
                db,
                root,
                id,
                change,
                changes::Action::Publish {
                    publication: publication.clone(),
                },
            )?;
            check(result["state"] == "files_match")?;
            open(db, id)?;
            changes::confirm_files(db, id, change, publication)?;
            Ok(("files_match".into(), *simulate_notice))
        }
    }
}

pub(super) fn step(db: &mut Connection, root: &Path) -> Result<bool> {
    check(matches!(version(db)?, 5..=8))?;
    let scheduling = super::schedule::enabled(db)?;
    if scheduling && super::schedule::tick(db, root)? {
        return Ok(true);
    }
    let ready = db
        .query_row(
            "SELECT project,token FROM assignment
        WHERE state IN ('queued','running','approved') OR (state='waiting_approval' AND expires<=?)
        ORDER BY rowid LIMIT 1",
            [now()?],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
        )
        .optional()?;
    let Some((id, k)) = ready else {
        return Ok(false);
    };
    dispatch(db, root, id, k, scheduling)
}

pub(super) fn dispatch(
    db: &mut Connection,
    root: &Path,
    id: String,
    k: String,
    scheduling: bool,
) -> Result<bool> {
    let t = load(db, &id, &k)?.ok_or("missing")?;
    if matches!(t.state.as_str(), "approved" | "waiting_approval") {
        if now()? >= t.expires.ok_or("expiry")? {
            record(db.transaction()?, &id, &k, "expired")?;
        } else if eligible(db, &id, &k, &t).is_err() {
            record(db.transaction()?, &id, &k, "invalidated")?;
        } else {
            // This insert is the entire simulated effect. It commits with
            // consumption and completion. Never substitute network I/O here.
            let tx = db.transaction()?;
            check(t.state == "approved" && now()? < t.expires.ok_or("expiry")?)?;
            check(
                tx.execute(
                    "UPDATE assignment SET consumed=1 WHERE token=? AND consumed=0
                AND state='approved'",
                    [&k],
                )? == 1,
            )?;
            tx.execute(
                "INSERT INTO simulated_notice VALUES(?,?)",
                params![k, t.request],
            )?;
            record(tx, &id, &k, "completed")?;
        }
        return Ok(true);
    }
    if k.starts_with("schedule-")
        && (!scheduling
            || t.job != (Job::CheckCatalog {})
            || !super::schedule::dispatchable(db, &id, &k, &t.state)?)
    {
        record(db.transaction()?, &id, &k, "interrupted")?;
        return Ok(true);
    }
    if covered(db, &id, &k, &t).is_err() {
        let state = if t.state == "running" {
            "interrupted"
        } else {
            "invalidated"
        };
        record(db.transaction()?, &id, &k, state)?;
        return Ok(true);
    }
    space(root)?;
    if t.state == "queued" {
        let tx = db.transaction()?;
        tx.execute(
            "UPDATE assignment SET evidence='unconfirmed' WHERE token=?",
            [&k],
        )?;
        record(tx, &id, &k, "running")?;
    }
    let (evidence, notify) = match local(db, root, &id, &k, &t) {
        Ok(v) => v,
        Err(e) => {
            // A failed SQL boundary is uncertain. Reopen and reconcile on
            // the next invocation rather than writing through a failed store.
            if e.is::<rusqlite::Error>() {
                return Err(e);
            }
            record(db.transaction()?, &id, &k, "interrupted")?;
            return Ok(true);
        }
    };
    let tx = db.transaction()?;
    tx.execute(
        "UPDATE assignment SET evidence=? WHERE token=?",
        params![evidence, k],
    )?;
    #[cfg(feature = "workspace-work")]
    if matches!(&t.job, Job::Proposal { .. } | Job::Edit { ai: true, .. }) && evidence == "rejected"
    {
        record(tx, &id, &k, "rejected")?;
        return Ok(true);
    }
    #[cfg(feature = "workspace-work")]
    if matches!(
        &t.job,
        Job::Implement { .. } | Job::Proposal { .. } | Job::Edit { .. }
    ) && serde_json::from_str::<Value>(&evidence)?["failed_case"].is_number()
    {
        record(tx, &id, &k, "failed")?;
        return Ok(true);
    }
    if notify {
        let expires = now()? + 900;
        tx.execute(
            "UPDATE assignment SET expires=?,request=? WHERE token=?",
            params![expires, request(&t, expires)?, k],
        )?;
        record(tx, &id, &k, "waiting_approval")?;
    } else {
        record(tx, &id, &k, "completed")?;
    }
    Ok(true)
}
