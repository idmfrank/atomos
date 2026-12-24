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

// A short follow-up can rely on the earlier reproduction steps. Only
// consider it in a rejected repair of a previously identified storage fault.
fn recurrence(note: &str) -> bool {
    let lower = note.to_ascii_lowercase();
    let terms: Vec<_> = lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect();
    let has = |items: &[&str]| terms.iter().any(|s| items.contains(s));
    if has(&[
        "network", "upload", "sync", "share", "publish", "export", "import", "cloud", "server",
        "password", "account", "deploy", "sort", "color", "theme", "instead", "another", "also",
        "layout",
    ]) || [
        "no file",
        "without a file",
        "without files",
        "do not save",
        "don't save",
        "works now",
        "no longer missing",
        "no longer lost",
        "not missing",
        "nothing is missing",
        "not lost",
        "not empty",
        "no data loss",
    ]
    .iter()
    .any(|s| lower.contains(s))
    {
        return false;
    }
    let lost = has(&[
        "lost",
        "disappeared",
        "missing",
        "vanished",
        "absent",
        "empty",
        "blank",
    ]) || [
        "not there",
        "not showing",
        "not present",
        "didn't come back",
        "did not come back",
        "didn't survive",
        "did not survive",
        "not restored",
        "not saved",
        "still gone",
        "is gone",
    ]
    .iter()
    .any(|s| lower.contains(s));
    // Evaluate each symptom independently. A successful removal in a
    // different clause must never supply the loss signal for another card.
    if has(&["deleted", "removed"]) {
        return lower
            .split([',', '.', ';'])
            .flat_map(|s| s.split(" and "))
            .any(|part| {
                !part
                    .split(|c: char| !c.is_ascii_alphanumeric())
                    .any(|s| matches!(s, "deleted" | "removed"))
                    && recurrence(part)
            });
    }
    storage_loss(note)
        || lost
            && has(&[
                "card",
                "cards",
                "record",
                "records",
                "entry",
                "entries",
                "data",
                "changes",
                "edits",
                "items",
                "collection",
            ])
}

struct Evidence {
    parent: String,
    previous: String,
    note: String,
    document: bool,
}

fn evidence(db: &Connection, id: &str) -> Result<Option<Evidence>> {
    let Some((oid, task, _)) = collection::saved(db, id)? else {
        return Ok(None);
    };
    let Some((decision, note)) = preview::verdict(db, id, &oid)? else {
        return Ok(None);
    };
    if decision != "changes" || github::status(db, id)?["linked"] != false {
        return Ok(None);
    }
    let (original, origin, source) = collection::original(db, id)?.ok_or("origin")?;
    if collection::is_document(db, &origin)? {
        return Ok(None);
    }
    let document = task != origin;
    if document {
        let Some((first, state, _)) = job(db, id, &origin)? else {
            return Ok(None);
        };
        if first != task || state != "committed" || !recurrence(&note) {
            return Ok(None);
        }
        let Some((prior, report)) = preview::verdict(db, id, &original)? else {
            return Ok(None);
        };
        if prior != "changes" || !storage_loss(&report) {
            return Ok(None);
        }
        let restrictions: String = db.query_row(
            "SELECT lower(body) FROM message_event WHERE project=? AND position=?",
            params![id, source],
            |r| r.get(0),
        )?;
        if collection::requires_browser(&restrictions)
            || collection::requires_browser(&report)
            || collection::requires_browser(&note)
        {
            return Ok(None);
        }
    } else if !storage_loss(&note) {
        return Ok(None);
    }
    Ok(Some(Evidence {
        parent: oid,
        previous: task,
        note,
        document,
    }))
}

impl Evidence {
    fn target(&self, db: &Connection, id: &str, position: i64) -> Result<String> {
        let key = binding(db, id, &self.parent, &self.previous, &self.note, position)?;
        if !self.document {
            return Ok(key);
        }
        Ok(digest(&serde_json::to_vec(&(
            key,
            collection::documents::version(),
        ))?))
    }
}

pub(crate) fn status(db: &Connection, id: &str) -> Result<Option<Value>> {
    let Some((oid, task, _)) = collection::saved(db, id)? else {
        return Ok(None);
    };
    let (base, origin, _) = collection::original(db, id)?.ok_or("origin")?;
    let parent = if task != origin {
        job(db, id, &origin)?
            .and_then(|(first, _, oid)| if first == task { None } else { oid })
            .unwrap_or(base)
    } else {
        base
    };
    let revised = task != origin;
    let document = collection::is_document(db, &origin)?
        || (revised && job(db, id, &origin)?.ok_or("repair")?.0 != task);
    let verdict = preview::verdict(db, id, &oid)?;
    let storage_report = verdict.as_ref().is_some_and(|(_, note)| recurrence(note));
    let decision = verdict.map(|v| v.0);
    if decision.as_deref() != Some("changes") {
        if !revised {
            return Ok(None);
        }
        return Ok(Some(
            json!({"parent":parent,"state":if decision.is_some(){"accepted"}else{"retest"},"task":4,"document":document}),
        ));
    }
    if let Some((_, state, _)) = job(db, id, &task)? {
        return Ok(Some(
            json!({"state":if state=="revision_pending"{"queued"}else{"blocked"},"parent":oid,"task":4}),
        ));
    }
    if let Some(why) = evidence(db, id)? {
        let target = why.target(db, id, head(db, id)?)?;
        return Ok(Some(
            json!({"state":"available","parent":oid,"task":4,"target":target,"document":why.document}),
        ));
    }
    let mut view = json!({"state":"needs_planner","parent":oid,"document":document});
    if revised || (document && storage_report) {
        view["task"] = json!(4);
    }
    Ok(Some(view))
}
struct Candidate {
    parent: String,
    original: String,
    path: PathBuf,
    width: usize,
    document: bool,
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
    let why = evidence(db, id)?.ok_or("no local diagnosis")?;
    check(why.target(db, id, position)? == target)?;
    let (_, origin, source) = collection::original(db, id)?.ok_or("original")?;
    let Evidence {
        parent,
        previous: original,
        document,
        ..
    } = why;
    check(
        github::status(db, id)?["linked"] == false
            && crate::dialog::describe(db, id)?["phase"] == "closed",
    )?;
    check(!db.query_row("SELECT EXISTS(SELECT 1 FROM assignment WHERE project=? AND state IN ('queued','running','awaiting_proposal'))",[id],|r|r.get::<_,bool>(0))?)?;
    let bundle = collection::checked(db, root, anchor, id, &parent)?;
    check(bundle.task == original)?;
    let (text, name, checkout) = collection::source(db, id, source)?;
    let labels = collection::fields(&text).ok_or("fields")?;
    let width = labels.len();
    let path = PathBuf::from(checkout);
    check(repository::base(&path)?.1 == "unborn")?;
    let files = if document {
        collection::file_repair(&path, &name, &labels, &origin)?
    } else {
        collection::replacement(&bundle.files, width)?
    };
    Ok(Candidate {
        parent,
        original,
        path,
        width,
        document,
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
    let message = if c.document {
        "Your retest still reports missing data after the browser storage repair. Both versions depend on the browser profile. I will simulate both stores being empty and test a separate data file. No external request."
    } else {
        "Using the saved feedback to recheck task 4 and the original requirements. No external request."
    };
    log(
        &tx,
        id,
        target,
        "instance",
        &format!("Queued a local revision of {}. {message}", &c.parent[..12]),
    )?;
    history::commit(tx)?;
    Ok(json!({"state":"queued","task":target}))
}

pub(crate) fn step(db: &mut Connection, root: &Path, anchor: &str) -> Result<bool> {
    if !workspace::exists(db, "commit_job")? {
        return Ok(false);
    }
    let Some((id,task,created))=db.query_row("SELECT project,task,created FROM commit_job WHERE state='revision_pending' ORDER BY rowid LIMIT 1",[],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,i64>(2)?))).optional()? else{return Ok(false)};
    let run = || -> Result<(String, bool)> {
        let pos = head(db, &id)?;
        check(db.query_row(
            "SELECT EXISTS(SELECT 1 FROM commit_event WHERE project=? AND position=? AND task=?)",
            params![id, pos, task],
            |r| r.get::<_, bool>(0),
        )?)?;
        let c = candidate(db, root, anchor, &id, &task, pos - 1)?;
        check(job(db, &id, &c.original)?.ok_or("job")?.0 == task)?;
        if c.document {
            collection::documents::diagnose(c.width)?;
        } else {
            collection::reproduce(c.width)?;
        }
        collection::test(&c.files["app/tests.js"])?;
        Ok((
            git::revise(&c.path, &task, created, c.files, &c.original, &c.parent)?,
            c.document,
        ))
    };
    let Ok((oid, document)) = run() else {
        record(db,&id,&task,"blocked","Revision stopped. I could not confirm the original build, assignment or checks. The previous version remains available. Inspect before retrying.")?;
        return Ok(true);
    };
    let tx = db.transaction()?;
    check(tx.execute("UPDATE commit_job SET state='committed',oid=? WHERE task=? AND state='revision_pending'",params![oid,task])?==1)?;
    if document {
        log(&tx,&id,&task,"instance","With both simulated browser stores empty, the previous version could not restore the edited card. The cause on your device is unknown. The new version reads a separate local data file. In tests a fresh instance restored only the edited card and refused incompatible data and stale writes.")?;
        log(&tx,&id,&task,"instance",&format!("Saved private revision {oid}. Download the app, choose Save to new file and try two samples. Reopen the app and select that JSON file with Open data file. Browser retest pending. No model call or push."))?;
    } else {
        log(&tx,&id,&task,"instance","I reproduced the empty collection when the original browser entry was missing. The test cannot tell why the browser lost access to it. The revision checks an IndexedDB transaction before showing a save and reads valid older data when available.")?;
        log(&tx,&id,&task,"instance",&format!("Local tests passed for fields, editing, search, reopening after simulated loss, failed writes and simultaneous edits. Saved private revision {oid}. The original branch is unchanged. Test the downloaded file in your browser before accepting. No model call or push."))?;
    }
    history::commit(tx)?;
    Ok(true)
}
