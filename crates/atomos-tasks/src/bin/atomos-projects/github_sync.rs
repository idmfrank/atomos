//! Continue only from an enrolled, verified delivery. Physical HEAD is
//! independently pinned. A database rollback can leave a harmless immutable
//! Git ref, but no ref by itself is ever a grant.
use super::{check, git, github_merge, log, repository, workspace, Result};
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use std::path::Path;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS github_sync(
 project TEXT PRIMARY KEY REFERENCES github_binding(project),
 task TEXT NOT NULL REFERENCES github_merge(task), head TEXT NOT NULL) STRICT;
CREATE TABLE IF NOT EXISTS github_parent(
 task TEXT PRIMARY KEY REFERENCES commit_job(task), tip TEXT NOT NULL, head TEXT NOT NULL) STRICT;";

pub(super) fn clear(db: &Connection, id: &str) -> Result<()> {
    if workspace::exists(db, "github_sync")? {
        db.execute("DELETE FROM github_sync WHERE project=?", [id])?;
    }
    Ok(())
}

pub(super) fn status(db: &Connection, id: &str) -> Result<Option<String>> {
    if !workspace::exists(db, "github_sync")? {
        return Ok(None);
    }
    Ok(db
        .query_row(
            "SELECT m.tip FROM github_sync s JOIN github_merge m USING(task)
      JOIN github_delivery d USING(project,task) JOIN github_auto a USING(project,branch,policy)
      JOIN github_binding b USING(project,policy,revision)
      WHERE s.project=? AND a.revision=? AND d.state='merged'",
            params![id, workspace::trash_revision(db, id)?],
            |r| r.get(0),
        )
        .optional()?)
}

fn pin(path: &Path, tip: &str, head: &str) -> Result<(String, String)> {
    check(tip.len() == 40 && tip.bytes().all(|c| c.is_ascii_hexdigit()))?;
    check(serde_json::to_string(&repository::base(path)?)? == head)?;
    let reference = format!("refs/atomos/bases/{tip}");
    check(
        repository::output(
            path,
            &[
                "--no-replace-objects",
                "for-each-ref",
                "--format=%(refname) %(objectname)%(symref)",
                &reference,
            ],
            Some(160),
        )? == format!("{reference} {tip}\n"),
    )?;
    Ok((reference, tip.to_owned()))
}

pub(in crate::work) fn current(
    db: &Connection,
    id: &str,
    path: &Path,
) -> Result<Option<(String, String)>> {
    let Some(tip) = status(db, id)? else {
        return Ok(None);
    };
    let head: String = db.query_row("SELECT head FROM github_sync WHERE project=?", [id], |r| {
        r.get(0)
    })?;
    Ok(Some(pin(path, &tip, &head)?))
}

// Completed jobs always reconstruct their original approval, even after
// later deliveries. An in-flight task cannot silently change its parent.
pub(super) fn source(
    db: &Connection,
    id: &str,
    path: &Path,
    change: &str,
) -> Result<Option<(String, String)>> {
    let old:Option<(String,String)>=db.query_row(
        "SELECT task,state FROM commit_job WHERE project=? AND change_key=? AND state!='superseded'",
        params![id,change],|r|Ok((r.get(0)?,r.get(1)?))).optional()?;
    let Some((task, state)) = old else {
        return current(db, id, path);
    };
    let saved = if workspace::exists(db, "github_parent")? {
        db.query_row(
            "SELECT tip,head FROM github_parent WHERE task=?",
            [task],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
        )
        .optional()?
    } else {
        None
    };
    let parent = saved
        .map(|(tip, head)| pin(path, &tip, &head))
        .transpose()?;
    if matches!(
        state.as_str(),
        "queued" | "candidate" | "publishing" | "waiting"
    ) {
        check(parent == current(db, id, path)?)?;
    }
    Ok(parent)
}

pub(super) fn remember(tx: &Transaction, id: &str, task: &str) -> Result<()> {
    if let Some(tip) = status(tx, id)? {
        check(
            tx.execute(
                "INSERT INTO github_parent SELECT ?,?,head FROM github_sync WHERE project=?",
                params![task, tip, id],
            )? == 1,
        )?;
    }
    Ok(())
}

pub(super) fn record(
    tx: &Transaction,
    root: &Path,
    id: &str,
    task: &str,
    raw: Option<&str>,
) -> Result<()> {
    let Some(name) = github_merge::branch(tx, id)? else {
        return Ok(());
    };
    let (branch,oid,tip):(String,String,String)=tx.query_row(
      "SELECT m.branch,m.oid,m.tip FROM github_merge m JOIN github_delivery d USING(task)
       JOIN github_binding b USING(project,policy) WHERE d.project=? AND d.task=? AND d.state='merged'",
       params![id,task],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?;
    check(branch == name)?;
    let path = root.join(id).join("checkout");
    let bound: String = tx.query_row("SELECT checkout FROM project WHERE id=?", [id], |r| {
        r.get(0)
    })?;
    check(path == Path::new(&bound))?;
    git::inspect(&path)?;
    let head = repository::base(&path)?;
    let previous = current(tx, id, &path)?;
    git::retain(
        &path,
        &oid,
        &tip,
        raw,
        previous.as_ref().map(|v| v.1.as_str()),
        &head.1,
    )?;

    tx.execute_batch(SCHEMA)?;
    tx.execute(
        "INSERT INTO github_sync VALUES(?,?,?) ON CONFLICT(project)
      DO UPDATE SET task=excluded.task,head=excluded.head",
        params![id, task, serde_json::to_string(&head)?],
    )?;
    check(current(tx, id, &path)?.ok_or("base")?.1 == tip)?;
    log(tx,id,task,"instance",&format!("Synchronized the verified default branch at {tip}. New assignments can build on it. Your checkout is unchanged."))
}
