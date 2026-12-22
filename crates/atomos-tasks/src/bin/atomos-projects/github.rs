//! Owner-only publication channel. No transport or credentials in the catalog.
use super::{
    check, history, log, open, preflight, proposal, repository, resolve, space, workspace, Result,
};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::Path;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS github_binding(
 project TEXT PRIMARY KEY REFERENCES project(id),repository TEXT UNIQUE COLLATE NOCASE NOT NULL,
 policy TEXT NOT NULL,revision INTEGER NOT NULL) STRICT;
CREATE TABLE IF NOT EXISTS github_delivery(
 task TEXT PRIMARY KEY REFERENCES commit_job(task),project TEXT NOT NULL REFERENCES project(id),
 policy TEXT NOT NULL,state TEXT NOT NULL) STRICT;";

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Action {
    Link {
        repository: String,
    },
    Revoke,
    Next,
    Claim {
        task: String,
        oid: String,
    },
    Finish {
        task: String,
        oid: String,
        outcome: String,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    project: String,
    policy: String,
    action: Action,
}

fn valid_repository(name: &str) -> bool {
    let Some((owner, repo)) = name.split_once('/') else {
        return false;
    };
    (1..=39).contains(&owner.len())
        && (1..=100).contains(&repo.len())
        && !owner.starts_with('-')
        && !owner.ends_with('-')
        && owner
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        && !repo.starts_with(['.', '-'])
        && !repo.ends_with('.')
        && !repo.to_ascii_lowercase().ends_with(".git")
        && repo
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

pub(super) fn destination(db: &Connection, id: &str) -> Result<Option<(String, String)>> {
    if !workspace::exists(db, "github_binding")? {
        return Ok(None);
    }
    Ok(db
        .query_row(
            "SELECT repository,policy FROM github_binding WHERE project=? AND revision=?",
            params![id, workspace::trash_revision(db, id)?],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?)
}

pub(super) fn enqueue(db: &Connection, project: &str, task: &str) -> Result<bool> {
    if !workspace::exists(db, "github_delivery")? {
        return Ok(false);
    }
    Ok(db.execute("UPDATE github_delivery SET state='queued'
       WHERE task=?1 AND project=?2 AND state='assigned'
       AND policy=(SELECT policy FROM github_binding WHERE project=?2 AND revision=?3)
       AND NOT EXISTS(SELECT 1 FROM commit_event WHERE task=?1 AND actor='codex')
       AND EXISTS(SELECT 1 FROM commit_job WHERE task=?1 AND state='committed' AND oid IS NOT NULL
         AND (answer IS NULL OR EXISTS(SELECT 1 FROM commit_event WHERE task=?1 AND actor='codex_live')))",
       params![task,project,workspace::trash_revision(db,project)?])?==1)
}

// Rebuild the approved payload rather than reading arbitrary files from the checkout.
fn package(
    db: &Connection,
    root: &Path,
    anchor: &str,
    id: &str,
    task: &str,
    oid: &str,
) -> Result<Value> {
    let (change,created,answer):(String,i64,Option<String>)=db.query_row(
        "SELECT change_key,created,answer FROM commit_job WHERE project=? AND task=? AND state='committed' AND oid=?",
        params![id,task,oid],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?;
    let mut job = resolve(db, root, anchor, id, &change)?;
    check(job.task == task)?;
    preflight(&job)?;
    let branch = format!("refs/heads/atomos-{task}");
    let head = repository::output(
        &job.path,
        &[
            "--no-replace-objects",
            "for-each-ref",
            "--format=%(objectname)%(symref)",
            &branch,
        ],
        Some(128),
    )?;
    check(head.trim_end() == oid && job.plan.base.0 != format!("ref: {branch}"))?;
    if let Some(raw) = answer {
        check(!job.local)?;
        proposal::apply_answer(&mut job.plan, &raw, job.numeric)?;
    } else {
        check(job.local)?;
    }
    let mut files = std::collections::BTreeMap::new();
    for (name, bytes) in job.bundle.files {
        files.insert(format!("{}/{name}", job.bundle.path), bytes);
    }
    for (name, bytes) in job.plan.code.files {
        files.insert(format!("{}/{name}", job.plan.package), bytes);
    }
    Ok(json!({"files":files,"base":job.plan.base.1,"created":created}))
}

pub(crate) fn control(anchor: &str, assigned: Option<&String>) -> Result<Value> {
    use super::super::super::super::{acquire, input};
    let Request {
        project: id,
        policy,
        action,
    } = serde_json::from_slice(&input::read_frame(2048)?)?;
    match assigned {
        Some(only) => {
            check(*only == id && !matches!(action, Action::Link { .. } | Action::Revoke))?
        }
        None => check(matches!(action, Action::Link { .. } | Action::Revoke))?,
    }
    check(policy.len() == 64 && policy.bytes().all(|b| b.is_ascii_hexdigit()))?;
    let (_lock, root, mut db, enabled) = acquire(false, false, true)?;
    check(
        enabled
            && super::super::super::enabled(&db, anchor)?
            && workspace::exists(&db, "commit_job")?,
    )?;
    open(&db, anchor)?;
    open(&db, &id)?;
    workspace::member(&db, anchor, &id)?;
    space(&root)?;
    let revision = workspace::trash_revision(&db, &id)?;
    if let Action::Link { repository } = action {
        check(valid_repository(&repository))?;
        let tx = db.transaction()?;
        tx.execute_batch(SCHEMA)?;
        tx.execute(
            "INSERT INTO github_binding VALUES(?,?,?,?)",
            params![id, repository, policy, revision],
        )?;
        history::commit(tx)?;
        return Ok(json!({"state":"linked"}));
    }
    let (repo, rev): (String, i64) = db.query_row(
        "SELECT repository,revision FROM github_binding WHERE project=? AND policy=?",
        params![id, policy],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    if let Action::Revoke = action {
        let tx = db.transaction()?;
        check(!tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM github_delivery WHERE project=? AND state='sending')",
            [&id],
            |r| r.get(0),
        )?)?;
        tx.execute(
            "UPDATE github_delivery SET state='cancelled' WHERE project=? AND state IN ('queued','assigned')",
            [&id],
        )?;
        tx.execute("DELETE FROM github_binding WHERE project=?", [&id])?;
        history::commit(tx)?;
        return Ok(json!({"state":"revoked"}));
    }
    check(revision == rev && valid_repository(&repo))?;
    let row = db
        .query_row(
            "SELECT d.task,d.state,j.oid FROM github_delivery d JOIN commit_job j ON d.task=j.task
        WHERE d.project=? AND j.project=d.project AND d.policy=? AND j.state='committed'
        AND d.state IN ('queued','sending') ORDER BY d.state='sending' DESC,d.rowid LIMIT 1",
            params![id, policy],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            },
        )
        .optional()?;
    let Some((task, state, oid)) = row else {
        check(matches!(action, Action::Next))?;
        return Ok(json!({"state":"idle"}));
    };
    let mut result = json!({"state":state,"task":task,"oid":oid,"repository":repo});
    let (next, message) = match action {
        Action::Next if state == "sending" => return Ok(result),
        Action::Next => match package(&db, &root, anchor, &id, &task, &oid) {
            Ok(payload) => {
                result["payload"] = payload;
                return Ok(result);
            }
            Err(_) => (
                "held",
                "Publication held. Recheck the approved revision, checkout and local branch."
                    .to_owned(),
            ),
        },
        Action::Claim { task: t, oid: o } => {
            check(state == "queued" && task == t && o == oid)?;
            package(&db, &root, anchor, &id, &task, &oid)?;
            (
                "sending",
                format!("Publishing tested commit {oid} to {repo} on atomos-{task}."),
            )
        }
        Action::Finish {
            task: t,
            oid: o,
            outcome,
        } => {
            check(task == t && o == oid)?;
            match (state.as_str(),outcome.as_str()){
                ("sending","published")=>("published",format!("Verified GitHub branch atomos-{task}. https://github.com/{repo}/commit/{oid}")),
                ("sending","unknown")=>("unknown","GitHub delivery uncertain. Inspect the remote branch. No automatic retry.".to_owned()),
                ("queued","held")=>("held","GitHub preflight failed. Local commit preserved. No push.".to_owned()),
                ("sending"|"queued","conflict")=>("conflict","GitHub branch conflict. No replacement attempted.".to_owned()),
                _=>return Err("publication state".into())
            }
        }
        _ => return Err("publication control".into()),
    };
    let tx = db.transaction()?;
    check(
        tx.execute(
            "UPDATE github_delivery SET state=? WHERE task=? AND state=?",
            params![next, task, state],
        )? == 1,
    )?;
    log(&tx, &id, &task, "instance", &message)?;
    history::commit(tx)?;
    Ok(json!({"state":next}))
}
