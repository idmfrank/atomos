//! Fixed local capabilities for assigned plans. Never execute project input.
use super::{
    check, digest, git, history, log, now, open, records, repository, space, workspace, Result,
};
use crate::work::assisted::clarification::{assignment, Assignment};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

#[path = "task_tools.rs"]
mod tools;
#[path = "task_verification.rs"]
pub(crate) mod verification;

// The request can suggest a route. Only review of the exact operation set
// and source authorizes the worker. Neither the model nor an issue can opt in.
pub(super) fn relevant(a: &Assignment) -> bool {
    let request = a.sources.join(" ").to_ascii_lowercase();
    (!tools::filenames(&request).is_empty()
        && ["exist", "present", "tracked"]
            .iter()
            .any(|v| request.contains(v)))
        || request.contains("readme")
        || (["repository", "codebase", "source files", "openspec"]
            .iter()
            .any(|s| request.contains(s))
            && ["inspect", "audit", "review", "inventory", "compare"]
                .iter()
                .any(|s| request.contains(s)))
}

struct Selection {
    path: PathBuf,
    oid: String,
    task: String,
    ops: Vec<tools::Op>,
}

fn select(
    db: &Connection,
    root: &Path,
    anchor: &str,
    id: &str,
    source: i64,
    a: &Assignment,
) -> Result<Selection> {
    workspace::member(db, anchor, id)?;
    open(db, id)?;
    check(relevant(a))?;
    check(!db.query_row(
        "SELECT EXISTS(SELECT 1 FROM message_event m
     WHERE m.project=?1 AND m.revision>1 AND (m.target=?2 OR m.target IN
      (SELECT position FROM plan_reply WHERE project=?1 AND source=?2)))",
        params![id, source],
        |r| r.get::<_, bool>(0),
    )?)?;
    let path = root.join(id).join("checkout");
    let bound: String = db.query_row("SELECT checkout FROM project WHERE id=?", [id], |r| {
        r.get(0)
    })?;
    check(path == Path::new(&bound))?;
    git::inspect(&path)?;
    let base = repository::base(&path)?;
    let preview = records::preview::source_for_tasks(db, root, anchor, id)?;
    let oid = if let Some((_, tip)) =
        super::github_sync::source(db, id, &path, &format!("records:{source}"))?
    {
        if let Some(accepted) = preview {
            repository::output(
                &path,
                &[
                    "--no-replace-objects",
                    "merge-base",
                    "--is-ancestor",
                    &accepted,
                    &tip,
                ],
                Some(32),
            )?;
        }
        tip
    } else {
        preview.unwrap_or_else(|| base.1.clone())
    };
    check(oid != "unborn")?;
    let ops = tools::compile(a);
    let task = digest(&serde_json::to_vec(&(
        "local-plan-v1",
        anchor,
        id,
        source,
        &a.fingerprint,
        &base,
        &oid,
        workspace::trash_revision(db, id)?,
        &ops,
    ))?);
    Ok(Selection {
        path,
        oid,
        task,
        ops,
    })
}

pub(super) fn assign(
    db: &mut Connection,
    root: &Path,
    anchor: &str,
    id: &str,
    source: i64,
    a: &Assignment,
    target: Option<String>,
) -> Result<Value> {
    let key = format!("records:{source}");
    let old = db
        .query_row(
            "SELECT task,state FROM commit_job WHERE project=? AND change_key=?",
            params![id, key],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
        )
        .optional()?;
    if let Some((task, state)) = &old {
        if state != "waiting" {
            return Ok(json!({"task":task,"state":state}));
        }
        records::untouched(db, root, anchor, id, source, a, task)?;
    }
    check(!db.query_row("SELECT EXISTS(SELECT 1 FROM commit_job WHERE project=?1 AND change_key IN ('program:'||?2,'utility:'||?2,'application:'||?2))",params![id,source],|r|r.get::<_,bool>(0))?)?;
    let Ok(b) = select(db, root, anchor, id, source, a) else {
        return Ok(json!({"state":"needs_source","authorized_requests":0}));
    };
    let review = digest(&serde_json::to_vec(&(&b.task, &a.review, &old))?);
    let binding = if b.ops.contains(&tools::Op::Guide) {
        super::github::destination(db, id)?
    } else {
        None
    };
    let publish = binding
        .as_ref()
        .map(|binding| {
            serde_json::to_vec(&("assign-guide-v1", &review, binding)).map(|bytes| digest(&bytes))
        })
        .transpose()?
        .map(|key| super::github_merge::bind(db, id, key))
        .transpose()?;
    let Some(target) = target else {
        return Ok(
            json!({"state":"preview","local_tasks":true,"target":review,"publish_target":publish,"auto_merge":super::github_merge::branch(db,id)?,"github":binding.map(|v|v.0),"base":b.oid,
        "replace":old.is_some(),"steps":b.ops.iter().map(|op|op.label()).collect::<Vec<_>>(),"authorized_requests":0}),
        );
    };
    let deliver = publish.as_ref() == Some(&target);
    check(deliver || target == review)?;
    space(root)?;
    let tx = db.transaction()?;
    if let Some((task, _)) = old {
        check(
            tx.execute(
                "UPDATE commit_job SET state='superseded',change_key='replaced:'||?1
        WHERE project=?2 AND task=?3 AND state='waiting' AND answer IS NULL AND oid IS NULL",
                params![source, id, task],
            )? == 1,
        )?;
    }
    check(
        tx.execute(
            "INSERT INTO commit_job(task,project,change_key,state,created)
        SELECT ?1,?2,?3,'queued',?4 WHERE (SELECT count(*) FROM commit_job WHERE project=?2)<128",
            params![b.task, id, key, now()?],
        )? == 1,
    )?;
    super::github_sync::remember(&tx, id, &b.task)?;
    if deliver {
        log(
            &tx,
            id,
            &b.task,
            "owner",
            &format!(
                "Assign local checks for plan {source} against {}. No provider request.",
                b.oid
            ),
        )?;
        super::guide_delivery::authorize(&tx, id, &b.task, &b.oid, &binding.ok_or("unlinked")?)?;
    } else {
        log(&tx,id,&b.task,"owner",&format!("Assign local checks for plan {source} against {}. Private results only. No provider, commit or push.",b.oid))?;
    }
    history::commit(tx)?;
    Ok(json!({"task":b.task,"state":"queued"}))
}

const SCHEMA:&str="
CREATE TABLE IF NOT EXISTS local_result(
 task TEXT PRIMARY KEY REFERENCES commit_job(task),project TEXT NOT NULL,source INTEGER NOT NULL,
 base TEXT NOT NULL,tree TEXT,guide TEXT,UNIQUE(project,source)) STRICT;
CREATE TABLE IF NOT EXISTS local_step(
 project TEXT NOT NULL,source INTEGER NOT NULL,ordinal INTEGER NOT NULL,state TEXT NOT NULL,evidence TEXT NOT NULL,
 PRIMARY KEY(project,source,ordinal),FOREIGN KEY(project,source) REFERENCES local_result(project,source),
 FOREIGN KEY(project,source,ordinal) REFERENCES planned_task(project,source,ordinal)) STRICT;";

pub(super) fn run(
    db: &mut Connection,
    root: &Path,
    anchor: &str,
    id: &str,
    source: i64,
    task: &str,
) -> Result<()> {
    let a = assignment(db, id, source)?;
    let b = select(db, root, anchor, id, source, &a)?;
    check(task == b.task)?;
    space(root)?;
    check(db.query_row(
        "SELECT EXISTS(SELECT 1 FROM commit_job j WHERE task=?1 AND project=?2 AND state='queued'
      AND prompt IS NULL AND oid IS NULL AND answer IS NULL AND EXISTS(SELECT 1 FROM commit_event e
      WHERE e.task=j.task AND e.project=j.project AND e.actor='owner'))",
        params![task, id],
        |r| r.get::<_, bool>(0),
    )?)?;
    let facts = tools::inspect(&b.path, &b.oid)?;
    let mut steps = vec![];
    let mut guide = None;
    let mut tree = None;
    let request = a.sources.join(" ");
    for (op, (action, _, after)) in b.ops.iter().zip(&a.actions) {
        let ready = after.iter().all(|n| match steps.get(n - 1) {
            Some(("checked" | "review_needed", _)) => true,
            Some(("unsupported" | "blocked", _)) if b.ops[n - 1] == tools::Op::Persistence => {
                matches!(op, tools::Op::Report | tools::Op::CheckReport)
            }
            _ => false,
        });
        let result = if ready {
            tools::execute(
                *op,
                &request,
                action,
                &facts,
                &mut guide,
                &mut tree,
                |doc| git::guide_tree(&b.path, &b.oid, task, doc),
            )
            .unwrap_or((
                "blocked",
                "The required evidence or file check failed.".into(),
            ))
        } else {
            (
                "held",
                "A prerequisite needs a supported operation or additional evidence.".into(),
            )
        };
        steps.push(result);
    }
    // Re-read scope and repository after all tools, before the single durable receipt.
    check(select(db, root, anchor, id, source, &assignment(db, id, source)?)?.task == task)?;
    let blocked = steps.iter().any(|(s, _)| matches!(*s, "blocked" | "held"));
    let state = if blocked { "blocked" } else { "review_needed" };
    let tx = db.transaction()?;
    tx.execute_batch(SCHEMA)?;
    check(tx.execute("UPDATE commit_job SET state=? WHERE task=? AND project=? AND state='queued' AND prompt IS NULL AND answer IS NULL AND oid IS NULL",params![state,task,id])?==1)?;
    if tree.is_none() {
        guide = None;
    }
    tx.execute(
        "INSERT INTO local_result VALUES(?,?,?,?,?,?)",
        params![task, id, source, b.oid, tree, guide],
    )?;
    let mut report = format!(
        "Plan {source} · Local results for {}. No model call, commit or push.",
        &b.oid[..12]
    );
    for (i, (status, note)) in steps.iter().enumerate() {
        tx.execute(
            "INSERT INTO local_step VALUES(?,?,?,?,?)",
            params![id, source, i + 1, status, note],
        )?;
        report.push_str(&format!("\n{}. {}", i + 1, note));
    }
    if guide.is_some() {
        report.push_str("\nA private README.md is ready for review.");
    }
    log(&tx, id, task, "instance", &report)?;
    history::commit(tx)
}

pub(crate) fn guide(db: &Connection, id: &str, task: &str) -> Result<Value> {
    let (text, tree): (String, String) = db.query_row(
        "SELECT guide,tree FROM local_result WHERE project=? AND task=?",
        params![id, task],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    check(text.len() <= 12288)?;
    Ok(json!({"text":text,"tree":tree}))
}

pub(crate) fn progress(db: &Connection, id: &str, progress: &mut Value) -> Result<()> {
    if workspace::exists(db, "local_result")? {
        let count: i64 = db.query_row(
            "SELECT count(*) FROM local_step WHERE project=? AND state='checked'",
            [id],
            |r| r.get(0),
        )?;
        let reviewed = workspace::exists(db, "local_verification")?;
        let (resolved, reported): (i64, i64) = if reviewed {
            db.query_row(
            "SELECT count(*) FILTER(WHERE s.state='review_needed'), count(*) FILTER(WHERE s.state='unsupported')
             FROM local_step s JOIN local_result r USING(project,source) JOIN commit_job j USING(task,project)
             JOIN local_verification v USING(task)
             WHERE s.project=? AND j.state='verified' AND v.proof IS NOT NULL",[id],|r|Ok((r.get(0)?,r.get(1)?)))?
        } else {
            (0, 0)
        };
        if reported > 0 {
            progress["reported_tasks"] = json!(reported);
        }
        let count = count + resolved;
        if count > 0 {
            progress["checked_tasks"] =
                json!(progress["checked_tasks"].as_i64().unwrap_or(0) + count);
        }
        if let Some((source,base,tree,task,state))=db.query_row("SELECT source,base,tree,task,state FROM local_result JOIN commit_job USING(task,project) WHERE project=? ORDER BY commit_job.rowid DESC LIMIT 1",
            [id],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,String>(1)?,r.get::<_,Option<String>>(2)?,r.get::<_,String>(3)?,r.get::<_,String>(4)?))).optional()?{
            progress["local_result"]=json!({"source":source,"base":base,"tree":tree,"task":task,"state":state});
            if let Some(mut delivery)=super::guide_delivery::status(db,id,&task)? {
                if let Some(tip)=super::github_merge::tip(db,&task)? {delivery["default_tip"]=json!(tip);}
                progress["local_result"]["delivery"]=delivery;
            }
            if reviewed{
                if let Some(finding)=db.query_row("SELECT finding FROM local_verification WHERE task=? AND proof IS NOT NULL",
                    [&task],|r|r.get::<_,bool>(0)).optional()?{
                    progress["local_result"]["reported"]=json!(finding);
                }
            }
        }
    }
    if progress["waiting_builds"] == 1 && workspace::exists(db, "project_plan")? {
        let pending=db.query_row("SELECT source FROM project_plan JOIN commit_job USING(project)
        WHERE project=? AND state='waiting' AND change_key='records:'||source AND saved IS NOT NULL AND answer IS NULL AND oid IS NULL",
        [id],|r|r.get::<_,i64>(0)).optional()?;
        if let Some(source) = pending {
            if let Ok(a) = assignment(db, id, source) {
                if relevant(&a) {
                    progress["local_offer"] = json!({"source":source,"saved":a.saved});
                }
            }
        }
    }
    Ok(())
}
