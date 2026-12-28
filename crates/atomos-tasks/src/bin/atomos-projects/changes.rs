//! Owner-only local review and add-only publication. No commit or task runner.
use super::{
    artifacts::Bundle,
    check, digest,
    history::{commit, cursor, position},
    key, open, repository, space, Result,
};
use atomos_spec::Draft;
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const SCHEMA: &str = "
CREATE TABLE change_record(
 project TEXT NOT NULL, token TEXT NOT NULL, revision INTEGER NOT NULL,
 source INTEGER NOT NULL, source_revision INTEGER NOT NULL,
 draft BLOB, phase TEXT NOT NULL, decision TEXT, base_commit TEXT, pin TEXT,
 PRIMARY KEY(project,token),
 FOREIGN KEY(project,source,source_revision) REFERENCES message_event(project,target,revision)
) STRICT;
CREATE TABLE change_link(
 project TEXT NOT NULL,position INTEGER NOT NULL,token TEXT NOT NULL,revision INTEGER NOT NULL,
 source INTEGER NOT NULL,source_revision INTEGER NOT NULL,
 PRIMARY KEY(project,position),
 FOREIGN KEY(project,position) REFERENCES history(project,position),
 FOREIGN KEY(project,token) REFERENCES change_record(project,token)
) STRICT;
CREATE TRIGGER redact_changes AFTER UPDATE OF body ON message_event
WHEN old.body IS NOT NULL AND new.body IS NULL
BEGIN
 UPDATE change_record SET draft=NULL,decision=NULL,phase='withdrawn'
 WHERE project=old.project AND source=old.target AND source_revision=old.revision;
END;";

fn version(db: &Connection) -> Result<i64> {
    Ok(db.query_row("PRAGMA main.user_version", [], |r| r.get(0))?)
}

pub(super) fn enable(db: &mut Connection, root: &Path) -> Result<Value> {
    let v = version(db)?;
    if matches!(v, 1 | 2) {
        space(root)?;
        let tx = db.transaction()?;
        tx.execute_batch(SCHEMA)?;
        tx.pragma_update(None, "user_version", v + 2)?;
        commit(tx)?;
    }
    check(matches!(version(db)?, 3..=8))?;
    Ok(json!({"state":"changes_enabled"}))
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Action {
    Save {
        expected: i64,
        source: String,
        source_revision: i64,
        draft: Draft,
    },
    Get,
    Review,
    Decide {
        target: String,
        approve: bool,
    },
    Publish {
        publication: String,
    },
    Verify,
}

struct Record {
    revision: i64,
    source: i64,
    source_revision: i64,
    draft: Option<Draft>,
    phase: String,
    decision: Option<String>,
    base_commit: Option<String>,
    pin: Option<String>,
}

fn load(db: &Connection, id: &str, k: &str) -> Result<Option<Record>> {
    let row = db
        .query_row(
            "SELECT revision,source,source_revision,draft,phase,decision,base_commit,pin
        FROM change_record WHERE project=? AND token=?",
            params![id, k],
            |r| {
                let body: Option<Vec<u8>> = r.get(3)?;
                Ok(Record {
                    revision: r.get(0)?,
                    source: r.get(1)?,
                    source_revision: r.get(2)?,
                    draft: body
                        .map(|b| Draft::parse(&b).map_err(|_| rusqlite::Error::InvalidQuery))
                        .transpose()?,
                    phase: r.get(4)?,
                    decision: r.get(5)?,
                    base_commit: r.get(6)?,
                    pin: r.get(7)?,
                })
            },
        )
        .optional()?;
    Ok(row)
}

fn event(tx: &Transaction, id: &str, k: &str, kind: &str) -> Result<()> {
    tx.execute("INSERT INTO history(project,position,kind,recorded_s)
        SELECT ?,max(position)+1,?,CAST(strftime('%s','now') AS INTEGER) FROM history WHERE project=?",
        params![id,kind,id])?;
    check(
        tx.execute(
            "INSERT INTO change_link SELECT project,
        (SELECT max(position) FROM history WHERE project=?1),token,revision,source,source_revision
        FROM change_record WHERE project=?1 AND token=?2",
            params![id, k],
        )? == 1,
    )
}

pub(super) fn annotate(db: &Connection, id: &str, n: i64, e: &mut Value) -> Result<()> {
    let (token,revision,source,rev):(String,i64,i64,i64)=db.query_row(
        "SELECT token,revision,source,source_revision FROM change_link WHERE project=? AND position=?",
        params![id,n],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?)))?;
    e["actor"] = json!(if matches!(
        e["kind"].as_str(),
        Some("change_pending" | "change_published")
    ) {
        "instance"
    } else {
        "owner"
    });
    e["change"] = json!(token);
    e["revision"] = json!(revision);
    e["source"] = json!(cursor(id, source));
    e["source_revision"] = json!(rev);
    Ok(())
}

fn source_active(db: &Connection, id: &str, n: i64, revision: i64) -> Result<()> {
    check(db.query_row(
        "SELECT EXISTS(SELECT 1 FROM message_event m JOIN history h
        ON m.project=h.project AND m.target=h.position WHERE m.project=? AND m.target=?
        AND m.revision=? AND m.body IS NOT NULL AND h.kind='message')",
        params![id, n, revision],
        |r| r.get(0),
    )?)
}

fn save(
    db: &mut Connection,
    id: &str,
    k: &str,
    expected: i64,
    source: &str,
    rev: i64,
    draft: Draft,
) -> Result<()> {
    let n = position(id, source, i64::MAX)?;
    #[cfg(feature = "chat-session")]
    if super::workspace::exists(db, "mcp_cancellation")? {
        check(!db.query_row(
            "SELECT EXISTS(SELECT 1 FROM mcp_cancellation WHERE project=? AND source=?)",
            params![id, n],
            |r| r.get::<_, bool>(0),
        )?)?;
    }
    source_active(db, id, n, rev)?;
    let tx = db.transaction()?;
    if let Some(prior) = load(&tx, id, k)? {
        check(
            expected == prior.revision
                && !matches!(prior.phase.as_str(), "pending" | "published" | "withdrawn"),
        )?;
    } else {
        check(expected == 0)?;
    }
    check(tx.query_row(
        "SELECT count(*)<128 FROM change_link WHERE project=?",
        [id],
        |r| r.get(0),
    )?)?;
    tx.execute(
        "INSERT INTO change_record VALUES(?,?,?,?,?,?,'draft',NULL,NULL,NULL)
        ON CONFLICT(project,token) DO UPDATE SET revision=excluded.revision,source=excluded.source,
        source_revision=excluded.source_revision,draft=excluded.draft,phase='draft',
        decision=NULL,base_commit=NULL,pin=NULL",
        params![id, k, expected + 1, n, rev, draft.canonical()],
    )?;
    event(&tx, id, k, "change_saved")?;
    commit(tx)
}

fn document(id: &str, k: &str, r: &Record) -> Value {
    json!({"project":id,"change":k,"revision":r.revision,"source":cursor(id,r.source),
        "source_revision":r.source_revision,"draft":r.draft,"state":r.phase,"base_commit":r.base_commit})
}

fn target(id: &str, k: &str, r: &Record, b: &Bundle, base: &(String, String)) -> Result<String> {
    Ok(digest(&serde_json::to_vec(&(
        "openspec-2.4.1-add-v1",
        id,
        k,
        r.revision,
        r.source,
        r.source_revision,
        &r.draft,
        base,
        &b.path,
        &b.files,
    ))?))
}

fn publication(target: &str) -> String {
    digest(format!("create-local-change-v1/{target}").as_bytes())
}

fn verify(id: &str, k: &str, checkout: &Path, b: &Bundle, r: &Record) -> Result<Value> {
    b.verify(checkout, r.pin.as_deref().ok_or("pin")?)?;
    Ok(
        json!({"state":"files_match","project":id,"change":k,"revision":r.revision,"path":b.path,"base_commit":r.base_commit,
        "current_commit":repository::base(checkout)?.1,"task_file":format!("{}/tasks.md",b.path),
        "tasks_verified":false}),
    )
}

#[cfg(feature = "workspace-work")]
pub(super) fn verified_files(db: &Connection, id: &str, k: &str, checkout: &Path) -> Result<Value> {
    key(k)?;
    let r = load(db, id, k)?.ok_or("missing")?;
    check(r.phase == "published")?;
    source_active(db, id, r.source, r.source_revision)?;
    let b = Bundle::new(r.draft.as_ref().ok_or("withdrawn")?);
    let mut result = verify(id, k, checkout, &b, &r)?;
    result["files"] = json!(b.files);
    Ok(result)
}

pub(super) fn apply(
    db: &mut Connection,
    root: &Path,
    id: &str,
    k: &str,
    action: Action,
) -> Result<Value> {
    key(k)?;
    check(matches!(version(db)?, 3..=8))?;
    if let Action::Save {
        expected,
        source,
        source_revision,
        draft,
    } = action
    {
        space(root)?;
        save(db, id, k, expected, &source, source_revision, draft)?;
        return Ok(document(id, k, &load(db, id, k)?.ok_or("missing")?));
    }
    let Some(r) = load(db, id, k)? else {
        check(matches!(action, Action::Get))?;
        return Ok(json!({"state":"missing"}));
    };
    if matches!(action, Action::Get) {
        return Ok(document(id, k, &r));
    }
    source_active(db, id, r.source, r.source_revision)?;
    let bundle = Bundle::new(r.draft.as_ref().ok_or("withdrawn")?);
    let checkout = PathBuf::from(db.query_row(
        "SELECT checkout FROM project WHERE id=?",
        [id],
        |r| r.get::<_, String>(0),
    )?);
    if matches!(action, Action::Verify) {
        check(r.phase == "published")?;
        return verify(id, k, &checkout, &bundle, &r);
    }
    let base = repository::base(&checkout)?;
    #[cfg(feature = "workspace-work")]
    if base.1 == "unborn" {
        super::work::check_empty_base(db, root, id, &checkout)?;
    }
    let hash = target(id, k, &r, &bundle, &base)?;
    if r.phase != "pending" && r.phase != "published" {
        bundle.available(&checkout)?;
    }
    match action {
        Action::Review => {
            check(r.phase != "published")?;
            let current = matches!(r.phase.as_str(), "approved" | "pending")
                && r.decision.as_ref() == Some(&hash);
            let mut result = json!({"record":document(id,k,&r),"reference":base.0,"commit":base.1,
                "directory":bundle.path,"files":bundle.files,"target":hash,"approval_current":current});
            if current {
                result["publication"] = json!(publication(&hash));
            }
            Ok(result)
        }
        Action::Decide { target, approve } => {
            check(r.phase == "draft" && target == hash)?;
            space(root)?;
            let tx = db.transaction()?;
            let phase = if approve { "approved" } else { "rejected" };
            tx.execute("UPDATE change_record SET phase=?,decision=?,base_commit=? WHERE project=? AND token=?",
                params![phase,hash,base.1,id,k])?;
            event(
                &tx,
                id,
                k,
                if approve {
                    "change_approved"
                } else {
                    "change_rejected"
                },
            )?;
            commit(tx)?;
            Ok(json!({"state":phase,"revision":r.revision}))
        }
        Action::Publish { publication: proof } => {
            check(r.decision.as_ref() == Some(&hash) && proof == publication(&hash))?;
            if r.phase == "published" {
                return verify(id, k, &checkout, &bundle, &r);
            }
            check(matches!(r.phase.as_str(), "approved" | "pending"))?;
            space(root)?;
            let stage = root.join(format!(".change-{id}-{k}"));
            if r.phase == "approved" {
                // Persist explicit publication intent before any filesystem effect.
                let tx = db.transaction()?;
                tx.execute(
                    "UPDATE change_record SET phase='pending' WHERE project=? AND token=?",
                    params![id, k],
                )?;
                event(&tx, id, k, "change_pending")?;
                commit(tx)?;
            }
            let pin = match r.pin {
                Some(pin) => pin,
                None => {
                    let pin = bundle.prepare(&stage)?;
                    let tx = db.transaction()?;
                    tx.execute(
                        "UPDATE change_record SET pin=? WHERE project=? AND token=?",
                        params![pin, id, k],
                    )?;
                    commit(tx)?;
                    pin
                }
            };
            open(db, id)?;
            check(repository::base(&checkout)? == base)?;
            bundle.install(&checkout, &stage, &pin, &base)?;
            let tx = db.transaction()?;
            tx.execute(
                "UPDATE change_record SET phase='published' WHERE project=? AND token=?",
                params![id, k],
            )?;
            event(&tx, id, k, "change_published")?;
            commit(tx)?;
            verify(
                id,
                k,
                &checkout,
                &bundle,
                &load(db, id, k)?.ok_or("missing")?,
            )
        }
        _ => Err("action".into()),
    }
}

#[cfg(feature = "project-execution")]
pub(super) fn confirm_files(db: &Connection, id: &str, k: &str, proof: &str) -> Result<()> {
    let r = load(db, id, k)?.ok_or("missing")?;
    check(r.phase == "published")?;
    source_active(db, id, r.source, r.source_revision)?;
    let bundle = Bundle::new(r.draft.as_ref().ok_or("withdrawn")?);
    let checkout = PathBuf::from(db.query_row(
        "SELECT checkout FROM project WHERE id=?",
        [id],
        |r| r.get::<_, String>(0),
    )?);
    let hash = target(id, k, &r, &bundle, &repository::base(&checkout)?)?;
    check(r.decision.as_ref() == Some(&hash) && proof == publication(&hash))?;
    verify(id, k, &checkout, &bundle, &r)?;
    Ok(())
}

#[cfg(feature = "workspace-work")]
pub(super) fn published(
    db: &Connection,
    id: &str,
    k: &str,
    checkout: &Path,
) -> Result<(Draft, i64, String)> {
    key(k)?;
    let r = load(db, id, k)?.ok_or("change")?;
    check(r.phase == "published")?;
    source_active(db, id, r.source, r.source_revision)?;
    let draft = r.draft.as_ref().ok_or("withdrawn")?;
    verify(id, k, checkout, &Bundle::new(draft), &r)?;
    Ok((
        r.draft.ok_or("withdrawn")?,
        r.revision,
        r.decision.ok_or("approval")?,
    ))
}
