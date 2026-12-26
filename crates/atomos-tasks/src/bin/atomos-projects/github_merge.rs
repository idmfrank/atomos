//! The branch publisher never selects its own merge target. Enrollment is
//! per binding and can change only between deliveries.
use super::{check, history, log, workspace, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS github_auto(
 project TEXT PRIMARY KEY REFERENCES github_binding(project),
 branch TEXT NOT NULL,policy TEXT NOT NULL,revision INTEGER NOT NULL) STRICT;
CREATE TABLE IF NOT EXISTS github_merge(
 task TEXT PRIMARY KEY REFERENCES github_delivery(task),
 branch TEXT NOT NULL,oid TEXT NOT NULL,tip TEXT) STRICT;";

fn valid(branch: &str) -> bool {
    (1..=180).contains(&branch.len())
        && !branch.starts_with('-')
        && !branch.contains("..")
        && branch
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._/-".contains(&c))
        && branch.split('/').all(|p| {
            !p.is_empty() && !p.starts_with('.') && !p.ends_with('.') && !p.ends_with(".lock")
        })
}

pub(crate) fn branch(db: &Connection, id: &str) -> Result<Option<String>> {
    if !workspace::exists(db, "github_auto")? {
        return Ok(None);
    }
    let name:Option<String>=db.query_row(
        "SELECT a.branch FROM github_auto a JOIN github_binding b USING(project,policy,revision)
         WHERE a.project=? AND a.revision=?",params![id,workspace::trash_revision(db,id)?],|r|r.get(0)).optional()?;
    check(name.as_deref().map_or(true, valid))?;
    Ok(name)
}

// Preserve branch-only review tickets. Changing merge scope invalidates an open review.
pub(crate) fn bind(db: &Connection, id: &str, key: String) -> Result<String> {
    match branch(db, id)? {
        Some(name) => Ok(super::digest(&serde_json::to_vec(&(
            "auto-merge-v1",
            name,
            key,
        ))?)),
        None => Ok(key),
    }
}

pub(super) fn clear(db: &Connection, id: &str) -> Result<()> {
    super::github_sync::clear(db, id)?;
    if workspace::exists(db, "github_auto")? {
        db.execute("DELETE FROM github_auto WHERE project=?", [id])?;
    }
    Ok(())
}

pub(super) fn configure(
    db: &mut Connection,
    id: &str,
    policy: &str,
    name: Option<String>,
) -> Result<Value> {
    let tx = db.transaction()?;
    // A branch-only assignment must never acquire merge permission retroactively.
    check(!tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM github_delivery WHERE project=? AND
        state IN ('assigned','queued','sending','merge_queued','merging','checking_default'))",
        [id],
        |r| r.get::<_, bool>(0),
    )?)?;
    tx.execute_batch(SCHEMA)?;
    if branch(&tx, id)? == name {
        return Ok(json!({"state":"configured","auto_merge":name}));
    }
    clear(&tx, id)?;
    if let Some(ref n) = name {
        check(valid(n))?;
        tx.execute(
            "INSERT INTO github_auto VALUES(?,?,?,?)",
            params![id, n, policy, workspace::trash_revision(&tx, id)?],
        )?;
    }
    history::commit(tx)?;
    Ok(json!({"state":"configured","auto_merge":name}))
}

pub(super) fn queue(db: &Connection, task: &str, oid: &str, name: &str) -> Result<()> {
    check(valid(name) && name != format!("atomos-{task}"))?;
    db.execute_batch(SCHEMA)?;
    db.execute(
        "INSERT INTO github_merge(task,branch,oid) VALUES(?,?,?)",
        params![task, name, oid],
    )?;
    Ok(())
}

// Historical work is eligible only for an explicit, read-only comparison.
// There is no claim transition from checking_default.
pub(super) fn inspect(
    db: &mut Connection,
    id: &str,
    policy: &str,
    task: &str,
    oid: &str,
    name: &str,
) -> Result<Value> {
    check(task.len() == 64 && task.bytes().all(|c| c.is_ascii_hexdigit()))?;
    check(oid.len() == 40 && oid.bytes().all(|c| c.is_ascii_hexdigit()))?;
    let tx = db.transaction()?;
    let (state,change,local):(String,String,Option<String>)=tx.query_row(
        "SELECT j.state,j.change_key,j.oid FROM github_delivery d JOIN commit_job j USING(project,task)
        WHERE d.project=? AND d.policy=? AND d.task=? AND d.state='published'",
        params![id,policy,task],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?;
    let expected = if state == "verified" {
        super::guide_delivery::oid(&tx, task)?
    } else if change.starts_with("records:") {
        super::records::preview::release_oid(&tx, id, task)?
    } else {
        local.ok_or("missing commit")?
    };
    check(oid == expected)?;
    queue(&tx, task, oid, name)?;
    tx.execute(
        "UPDATE github_delivery SET state='checking_default' WHERE task=?",
        [task],
    )?;
    log(
        &tx,
        id,
        task,
        "owner",
        &format!("Check {oid} on the default branch {name}. Read only."),
    )?;
    history::commit(tx)?;
    Ok(json!({"state":"checking_default"}))
}

pub(super) fn pending(db: &Connection, task: &str, oid: &str) -> Result<String> {
    let name: String = db.query_row(
        "SELECT branch FROM github_merge WHERE task=? AND oid=? AND tip IS NULL",
        params![task, oid],
        |r| r.get(0),
    )?;
    check(valid(&name) && name != format!("atomos-{task}"))?;
    Ok(name)
}

pub(crate) fn tip(db: &Connection, task: &str) -> Result<Option<String>> {
    if !workspace::exists(db, "github_merge")? {
        return Ok(None);
    }
    Ok(db
        .query_row(
            "SELECT tip FROM github_merge WHERE task=? AND tip IS NOT NULL",
            [task],
            |r| r.get(0),
        )
        .optional()?)
}
