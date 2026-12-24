//! A review is evidence, not permission. Bind a separate assignment to a
//! specific rejected build and the current conversation. Only compiled,
//! locally tested replacements can reach the project's private task branch.
use super::*;
use records::preview;
use std::collections::BTreeMap;

type JobState = (String, String, Option<String>);
pub(super) fn job(db: &Connection, id: &str, original: &str) -> Result<Option<JobState>> {
    Ok(db
        .query_row(
            "SELECT task,state,oid FROM commit_job WHERE project=? AND change_key=?",
            params![id, format!("revision:{original}")],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?)
}

// Symptom matching only selects a diagnostic. Never interpret the report as
// code, a file list, publication authority or an instruction to contact AI.
fn storage_loss(note: &str) -> bool {
    let lower = note.to_ascii_lowercase();
    let words = lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .collect::<Vec<_>>();
    let has = |options: &[&str]| words.iter().any(|s| options.contains(s));
    let reopen = has(&[
        "reopen",
        "reopening",
        "reopened",
        "reload",
        "reloaded",
        "refresh",
        "refreshed",
        "restart",
        "restarting",
        "restarted",
        "persistence",
        "persist",
        "saved",
    ]);
    let loss = has(&[
        "empty",
        "blank",
        "missing",
        "vanished",
        "lost",
        "disappeared",
        "gone",
        "forgotten",
        "disappear",
        "loses",
        "lose",
        "resets",
        "wiped",
        "disappears",
        "disappearing",
        "nothing",
    ]) || words.windows(2).any(|w| {
        matches!(w[0], "no" | "zero" | "0")
            && matches!(
                w[1],
                "entries" | "records" | "cards" | "items" | "rows" | "results" | "data"
            )
    }) || lower.contains("not saved")
        || lower.contains("doesn't persist");
    reopen
        && loss
        && !has(&[
            "sync", "cloud", "upload", "share", "publish", "deploy", "network", "account",
            "server", "export", "import", "password",
        ])
}

fn head(db: &Connection, id: &str) -> Result<i64> {
    Ok(db.query_row(
        "SELECT max(position) FROM history WHERE project=?",
        [id],
        |r| r.get(0),
    )?)
}

fn binding(
    db: &Connection,
    id: &str,
    oid: &str,
    task: &str,
    note: &str,
    position: i64,
) -> Result<String> {
    Ok(digest(&serde_json::to_vec(&(
        "application-revision-v1",
        id,
        oid,
        task,
        note,
        position,
        workspace::trash_revision(db, id)?,
        collection::version(),
    ))?))
}

pub(crate) fn status(db: &Connection, id: &str) -> Result<Option<Value>> {
    let Some((oid, task, _)) = collection::original(db, id)? else {
        return Ok(None);
    };
    let Some((decision, note)) = preview::verdict(db, id, &oid)? else {
        return Ok(None);
    };
    if decision != "changes" {
        return Ok(None);
    }
    if let Some((_, state, commit)) = job(db, id, &task)? {
        let stage = match state.as_str() {
            "revision_pending" => "queued",
            "committed" => match preview::verdict(db, id, &commit.ok_or("revision")?)?
                .map(|v| v.0)
                .as_deref()
            {
                Some("accepted") => "accepted",
                Some("changes") => "needs_planner",
                _ => "retest",
            },
            _ => "blocked",
        };
        return Ok(Some(json!({"state":stage,"parent":oid,"task":4})));
    }
    if !storage_loss(&note) || github::status(db, id)?["linked"] != false {
        return Ok(Some(json!({"state":"needs_planner","parent":oid})));
    }
    let target = binding(db, id, &oid, &task, &note, head(db, id)?)?;
    Ok(Some(
        json!({"state":"available","parent":oid,"task":4,"target":target}),
    ))
}

struct Candidate {
    parent: String,
    original: String,
    path: PathBuf,
    width: usize,
    files: BTreeMap<String, String>,
}
fn candidate(
    db: &Connection,
    root: &Path,
    anchor: &str,
    id: &str,
    target: &str,
    position: i64,
) -> Result<Candidate> {
    open(db, id)?;
    space(root)?;
    let (parent, original, source) = collection::original(db, id)?.ok_or("build")?;
    let (decision, note) = preview::verdict(db, id, &parent)?.ok_or("feedback")?;
    check(
        decision == "changes"
            && storage_loss(&note)
            && target == binding(db, id, &parent, &original, &note, position)?,
    )?;
    check(
        github::status(db, id)?["linked"] == false
            && crate::dialog::describe(db, id)?["phase"] == "closed",
    )?;
    check(!db.query_row("SELECT EXISTS(SELECT 1 FROM assignment WHERE project=? AND state IN ('queued','running','awaiting_proposal'))",[id],|r|r.get::<_,bool>(0))?)?;
    let bundle = collection::checked(db, root, anchor, id, &parent)?;
    check(bundle.task == original)?;
    let (text, _, checkout) = collection::source(db, id, source)?;
    let width = collection::fields(&text).ok_or("fields")?.len();
    let path = PathBuf::from(checkout);
    check(repository::base(&path)?.1 == "unborn")?;
    let files = collection::replacement(&bundle.files, width)?;
    Ok(Candidate {
        parent,
        original,
        path,
        width,
        files,
    })
}

pub(crate) fn assign(
    db: &mut Connection,
    root: &Path,
    anchor: &str,
    id: &str,
    target: &str,
) -> Result<Value> {
    let pos = head(db, id)?;
    let c = candidate(db, root, anchor, id, target, pos)?;
    check(job(db, id, &c.original)?.is_none())?;
    let tx = db.transaction()?;
    tx.execute("INSERT INTO commit_job(task,project,change_key,state,created) VALUES(?,?,?,'revision_pending',?)",params![target,id,format!("revision:{}",c.original),now()?])?;
    log(&tx,id,target,"instance",&format!("Queued a local revision of {} using the saved feedback. Rechecking task 4 and the original requirements. No external request.",&c.parent[..12]))?;
    history::commit(tx)?;
    Ok(json!({"state":"queued","task":target}))
}

pub(crate) fn step(db: &mut Connection, root: &Path, anchor: &str) -> Result<bool> {
    if !workspace::exists(db, "commit_job")? {
        return Ok(false);
    }
    let Some((id,task,created))=db.query_row("SELECT project,task,created FROM commit_job WHERE state='revision_pending' ORDER BY rowid LIMIT 1",[],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,i64>(2)?))).optional()? else{return Ok(false)};
    let run = || -> Result<String> {
        let pos = head(db, &id)?;
        check(db.query_row(
            "SELECT EXISTS(SELECT 1 FROM commit_event WHERE project=? AND position=? AND task=?)",
            params![id, pos, task],
            |r| r.get::<_, bool>(0),
        )?)?;
        let c = candidate(db, root, anchor, &id, &task, pos - 1)?;
        check(job(db, &id, &c.original)?.ok_or("job")?.0 == task)?;
        collection::reproduce(c.width)?;
        collection::test(&c.files["app/tests.js"])?;
        git::revise(&c.path, &task, created, c.files, &c.original, &c.parent)
    };
    let Ok(oid) = run() else {
        record(db,&id,&task,"blocked","Revision stopped. I could not confirm the original build, assignment or checks. The previous version remains available. Inspect before retrying.")?;
        return Ok(true);
    };
    let tx = db.transaction()?;
    check(tx.execute("UPDATE commit_job SET state='committed',oid=? WHERE task=? AND state='revision_pending'",params![oid,task])?==1)?;
    log(&tx,&id,&task,"instance","I reproduced the empty collection when the original browser entry was missing. The test cannot tell why the browser lost access to it. The revision checks an IndexedDB transaction before showing a save and reads valid older data when available.")?;
    log(&tx,&id,&task,"instance",&format!("Local tests passed for fields, editing, search, reopening after simulated loss, failed writes and simultaneous edits. Saved private revision {oid}. The original branch is unchanged. Test the downloaded file in your browser before accepting. No model call or push."))?;
    history::commit(tx)?;
    Ok(true)
}
