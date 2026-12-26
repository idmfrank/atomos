//! A delivery grant is separate from the original local job. Linking a
//! repository or upgrading never changes the scope of an old assignment.
use super::{
    check, digest, git, github, history, log, space, task_execution::verification, workspace,
    Result,
};
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde_json::{json, Value};
use std::path::Path;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS guide_delivery(
 task TEXT PRIMARY KEY REFERENCES github_delivery(task), repository TEXT NOT NULL,
 base TEXT NOT NULL, oid TEXT, sha TEXT, received TEXT,
 CHECK((oid IS NULL)=(sha IS NULL)), CHECK(received IS NULL OR received=sha)) STRICT;";

pub(super) fn authorize(
    tx: &Transaction,
    id: &str,
    task: &str,
    base: &str,
    binding: &(String, String),
) -> Result<()> {
    let (repo, policy) = binding;
    tx.execute_batch(SCHEMA)?;
    tx.execute(
        "INSERT INTO github_delivery VALUES(?,?,?,'assigned')",
        params![task, id, policy],
    )?;
    tx.execute(
        "INSERT INTO guide_delivery(task,repository,base) VALUES(?,?,?)",
        params![task, repo, base],
    )?;
    crate::work::queue::stamp(tx, id, "delivery", task)?;
    log(tx,id,task,"owner",&format!("Deliver only the verified README.md based on {base} to {repo} on a new GitHub branch. Verify the remote file before issue completion."))
}

pub(super) fn status(db: &Connection, id: &str, task: &str) -> Result<Option<Value>> {
    if !workspace::exists(db, "guide_delivery")? {
        return Ok(None);
    }
    Ok(db.query_row("SELECT state,repository,oid FROM github_delivery JOIN guide_delivery USING(task) WHERE project=? AND task=?",
        params![id,task],|r|Ok(json!({"state":r.get::<_,String>(0)?,"repository":r.get::<_,String>(1)?,"oid":r.get::<_,Option<String>>(2)?}))).optional()?)
}

// A previous local-only job requires an explicit, content-bound release.
// The caller supplies neither credentials nor a path, URL, ref or file.
pub(crate) fn review(
    db: &mut Connection,
    root: &Path,
    anchor: &str,
    id: &str,
    task: &str,
    target: Option<String>,
) -> Result<Value> {
    check(task.len() == 64 && task.bytes().all(|b| b.is_ascii_hexdigit()))?;
    if let Some(saved) = status(db, id, task)? {
        return Ok(saved);
    }
    let binding = github::destination(db, id)?.ok_or("unlinked")?;
    let (source, base, tree, doc): (i64, String, String, String) = db.query_row(
        "SELECT source,base,tree,guide FROM local_result WHERE project=? AND task=?",
        params![id, task],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    )?;
    check(verification::current(db, root, anchor, id, source)?)?;
    let ticket = digest(&serde_json::to_vec(&(
        "release-guide-v1",
        anchor,
        id,
        task,
        &base,
        &tree,
        digest(doc.as_bytes()),
        &binding,
    ))?);
    let ticket = super::github_merge::bind(db, id, ticket)?;
    let Some(key) = target else {
        return Ok(
            json!({"state":"preview","auto_merge":super::github_merge::branch(db,id)?,"target":ticket,"repository":binding.0,"base":base,"tree":tree,"text":doc}),
        );
    };
    check(key == ticket)?;
    space(root)?;
    let tx = db.transaction()?;
    authorize(&tx, id, task, &base, &binding)?;
    history::commit(tx)?;
    Ok(json!({"state":"assigned"}))
}

struct Guide {
    base: String,
    tree: String,
    text: String,
    created: i64,
    oid: Option<String>,
    sha: Option<String>,
    received: Option<String>,
    state: String,
    released_base: bool,
}

fn guide(db: &Connection, root: &Path, anchor: &str, id: &str, task: &str) -> Result<Guide> {
    let (repo, policy) = github::destination(db, id)?.ok_or("unlinked")?;
    let (source,mut g)=db.query_row(
        "SELECT r.source,r.base,r.tree,r.guide,j.created,g.oid,g.sha,g.received,d.state
        FROM guide_delivery g JOIN github_delivery d USING(task) JOIN local_result r USING(task,project)
        JOIN commit_job j USING(task,project)
        WHERE d.project=? AND d.task=? AND g.repository=? AND d.policy=? AND g.base=r.base AND j.state='verified'",
        params![id,task,repo,policy],|r|Ok((r.get::<_,i64>(0)?,Guide{base:r.get(1)?,tree:r.get(2)?,text:r.get(3)?,created:r.get(4)?,
           oid:r.get(5)?,sha:r.get(6)?,received:r.get(7)?,state:r.get(8)?,released_base:false})))?;
    check(verification::current(db, root, anchor, id, source)?)?;
    g.released_base=workspace::exists(db,"preview_release")? && db.query_row(
        "SELECT EXISTS(SELECT 1 FROM preview_release r JOIN github_delivery d USING(project,task)
          WHERE r.project=? AND r.oid=? AND r.repository=? AND d.policy=? AND d.state IN ('published','merged'))",
          params![id,g.base,repo,policy],|r|r.get(0))?;
    Ok(g)
}

pub(super) fn step(db: &mut Connection, root: &Path, anchor: &str) -> Result<bool> {
    if !workspace::exists(db, "guide_delivery")? {
        return Ok(false);
    }
    let next=db.query_row("SELECT d.project,d.task FROM github_delivery d JOIN guide_delivery g USING(task)
        JOIN commit_job j USING(project,task) WHERE d.state='assigned' AND j.state IN ('verified','blocked','failed','review_needed')
        ORDER BY d.rowid LIMIT 1",[],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?))).optional()?;
    let Some((id, task)) = next else {
        return Ok(false);
    };
    space(root)?;
    let prepare = || -> Result<(String, String)> {
        let g = guide(db, root, anchor, &id, &task)?;
        check(g.oid.is_none())?;
        let path = root.join(&id).join("checkout");
        let oid = git::commit_guide(&path, &task, g.created, &g.base, &g.tree)?;
        Ok((oid, digest(g.text.as_bytes())))
    };
    let result = prepare();
    let tx = db.transaction()?;
    let (state, note) = if let Ok((oid, sha)) = result {
        check(
            tx.execute(
                "UPDATE guide_delivery SET oid=?,sha=? WHERE task=? AND oid IS NULL",
                params![oid, sha, task],
            )? == 1,
        )?;
        (
            "queued",
            format!("Committed README.md locally as {oid}. GitHub delivery queued."),
        )
    } else {
        ("held","README delivery held. Check the assignment, source, branch and repository binding. No push.".to_owned())
    };
    check(
        tx.execute(
            "UPDATE github_delivery SET state=? WHERE task=? AND state='assigned'",
            params![state, task],
        )? == 1,
    )?;
    log(&tx, &id, &task, "instance", &note)?;
    history::commit(tx)?;
    Ok(true)
}

pub(super) fn oid(db: &Connection, task: &str) -> Result<String> {
    Ok(
        db.query_row("SELECT oid FROM guide_delivery WHERE task=?", [task], |r| {
            r.get(0)
        })?,
    )
}

pub(super) fn package(
    db: &Connection,
    root: &Path,
    anchor: &str,
    id: &str,
    task: &str,
    oid: &str,
) -> Result<Value> {
    let g = guide(db, root, anchor, id, task)?;
    check(g.oid.as_deref() == Some(oid) && g.sha == Some(digest(g.text.as_bytes())))?;
    git::check_guide(
        &root.join(id).join("checkout"),
        task,
        g.created,
        &g.base,
        &g.tree,
        oid,
    )?;
    Ok(
        json!({"base":g.base,"created":g.created,"files":{"README.md":g.text},"released_base":g.released_base,"sha256":g.sha}),
    )
}

pub(super) fn record(tx: &Transaction, task: &str, sha: &str) -> Result<()> {
    check(
        tx.execute(
            "UPDATE guide_delivery SET received=? WHERE task=? AND sha=? AND received IS NULL",
            params![sha, task, sha],
        )? == 1,
    )
}

pub(crate) fn complete(
    db: &Connection,
    root: &Path,
    anchor: &str,
    id: &str,
    source: i64,
) -> Result<bool> {
    if !workspace::exists(db, "local_result")? {
        return Ok(false);
    }
    let Some((task, has_file)) = db
        .query_row(
            "SELECT task,tree IS NOT NULL FROM local_result WHERE project=? AND source=?",
            params![id, source],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, bool>(1)?)),
        )
        .optional()?
    else {
        return Ok(false);
    };
    if !has_file {
        return verification::current(db, root, anchor, id, source);
    }
    if !workspace::exists(db, "guide_delivery")? {
        return Ok(false);
    }
    let g = guide(db, root, anchor, id, &task)?;
    let delivered = g.state == "published"
        || (g.state == "merged" && super::github_merge::tip(db, &task)?.is_some());
    if !delivered || g.sha != Some(digest(g.text.as_bytes())) || g.received != g.sha {
        return Ok(false);
    }
    git::check_guide(
        &root.join(id).join("checkout"),
        &task,
        g.created,
        &g.base,
        &g.tree,
        g.oid.as_deref().ok_or("missing branch")?,
    )?;
    Ok(true)
}
