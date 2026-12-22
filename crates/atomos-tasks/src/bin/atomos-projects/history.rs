//! Local owner messages. No external dispatch, transcript import or graph writes.
use super::{check, key, space, Result};
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    fs::{self, File},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::Path,
};

pub(super) const FRAME: usize = 64 * 1024;
pub(super) const PAGE_BYTES: usize = 64 * 1024;
const GUARD: &str = "history.guard";
const SCHEMA:&str="
ALTER TABLE history ADD COLUMN recorded_s INTEGER;
CREATE TABLE history_state(id INTEGER PRIMARY KEY CHECK(id=1),stamp TEXT NOT NULL) STRICT;
CREATE TABLE guard.witness(id INTEGER PRIMARY KEY CHECK(id=1),stamp TEXT NOT NULL) STRICT;
INSERT INTO history_state VALUES(1,lower(hex(randomblob(32))));
INSERT INTO guard.witness SELECT * FROM history_state;
CREATE TABLE message_event(
 project TEXT NOT NULL, position INTEGER NOT NULL, token TEXT NOT NULL UNIQUE,
 target INTEGER NOT NULL, revision INTEGER NOT NULL CHECK(revision>0), body TEXT, content_digest TEXT,
 CHECK((body IS NULL)=(content_digest IS NULL)),
 PRIMARY KEY(project,position), UNIQUE(project,target,revision),
 FOREIGN KEY(project,position) REFERENCES history(project,position),
 FOREIGN KEY(project,target) REFERENCES history(project,position),
 CHECK(body IS NULL OR length(CAST(body AS BLOB)) BETWEEN 1 AND 8192)
) STRICT;
CREATE TABLE read_position(
 project TEXT NOT NULL, reader TEXT NOT NULL, position INTEGER NOT NULL,
 PRIMARY KEY(project,reader),
 FOREIGN KEY(project,position) REFERENCES history(project,position)
) STRICT;
PRAGMA main.user_version=1;";

// A separate witness catches a stale catalog restored alone. A full rollback of
// both files still requires an independently retained current backup manifest.
pub(super) fn attach(db: &mut Connection, root: &Path, enable: bool) -> Result<bool> {
    let version: i64 = db.query_row("PRAGMA main.user_version", [], |r| r.get(0))?;
    // Schema 3 adds change review to history, 4 includes replay too.
    check((0..=8).contains(&version))?;
    if version >= 5 {
        check(cfg!(feature = "project-execution"))?;
    }
    if matches!(version, 2 | 4 | 6 | 8) {
        check(cfg!(feature = "provider-replay"))?;
    }
    if version >= 3 {
        check(cfg!(feature = "project-changes"))?;
    }
    if version == 0 {
        check(
            matches!(fs::symlink_metadata(GUARD),Err(e) if e.kind()==std::io::ErrorKind::NotFound),
        )?;
        if !enable {
            return Ok(false);
        }
        space(root)?;
        check(
            db.query_row(
                "SELECT count(*) FROM history WHERE position!=1 OR kind!='project_created'",
                [],
                |r| r.get::<_, i64>(0),
            )? == 0,
        )?;
        File::options()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(GUARD)?;
        File::open(root)?.sync_all()?;
    }
    let m = fs::symlink_metadata(GUARD)?;
    check(
        m.is_file()
            && m.nlink() == 1
            && m.mode() & 0o777 == 0o600
            && m.uid() == rustix::process::geteuid().as_raw()
            && m.len() <= 64 * 1024,
    )?;
    db.execute("ATTACH DATABASE ? AS guard", [GUARD])?;
    db.execute_batch(
        "PRAGMA guard.journal_mode=DELETE; PRAGMA guard.synchronous=FULL;
        PRAGMA guard.max_page_count=16; PRAGMA main.secure_delete=ON;",
    )?;
    if version == 0 {
        let tx = db.transaction()?;
        tx.execute_batch(SCHEMA)?;
        tx.commit()?;
    }
    check(db.query_row(
        "SELECT EXISTS(SELECT 1 FROM main.history_state h
        JOIN guard.witness w ON h.id=w.id AND h.stamp=w.stamp WHERE h.id=1)",
        [],
        |r| r.get(0),
    )?)?;
    Ok(true)
}

pub(super) fn rotate(tx: &Connection) -> Result<()> {
    check(
        tx.execute(
            "UPDATE main.history_state SET stamp=lower(hex(randomblob(32))) WHERE id=1",
            [],
        )? == 1,
    )?;
    check(tx.execute("UPDATE guard.witness SET stamp=(SELECT stamp FROM main.history_state WHERE id=1) WHERE id=1",[])?==1)?;
    Ok(())
}

pub(super) fn commit(tx: Transaction<'_>) -> Result<()> {
    rotate(&tx)?;
    tx.commit()?;
    Ok(())
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Action {
    Post {
        key: String,
        text: String,
    },
    Correct {
        key: String,
        target: String,
        revision: i64,
        text: String,
    },
    Forget {
        key: String,
        target: String,
        revision: i64,
    },
    Lookup {
        key: String,
    },
    Page {
        after: Option<String>,
        before: Option<String>,
        query: Option<String>,
    },
    Entry {
        cursor: String,
    },
    Read {
        reader: String,
        through: String,
    },
    Resume {
        reader: String,
    },
}

pub(super) fn cursor(id: &str, pos: i64) -> String {
    format!("{id}:{pos}")
}

pub(super) fn position(id: &str, value: &str, head: i64) -> Result<i64> {
    let (_, raw) = value.split_once(':').ok_or("cursor")?;
    let pos: i64 = raw.parse()?;
    check((1..=head).contains(&pos) && value == cursor(id, pos))?;
    Ok(pos)
}

fn valid_text(s: &str, limit: usize) -> Result<()> {
    check(
        !s.trim().is_empty()
            && s.len() <= limit
            && s.chars()
                .all(|c| !c.is_control() || matches!(c, '\n' | '\t' | '\r')),
    )
}

struct Receipt {
    position: i64,
    target: i64,
    revision: i64,
    kind: String,
    body: Option<String>,
    content_digest: Option<String>,
}

impl Receipt {
    fn reply(&self, id: &str) -> Value {
        json!({"state":"committed","project":id,"cursor":cursor(id,self.position),
            "target":cursor(id,self.target),"revision":self.revision,"kind":self.kind})
    }
}

fn lookup(db: &Connection, id: &str, token: &str) -> Result<Option<Receipt>> {
    key(token)?;
    let row = db
        .query_row(
            "SELECT m.position,target,revision,kind,body,content_digest FROM message_event m
        JOIN history h USING(project,position) WHERE project=? AND token=?",
            params![id, token],
            |r| {
                Ok(Receipt {
                    position: r.get(0)?,
                    target: r.get(1)?,
                    revision: r.get(2)?,
                    kind: r.get(3)?,
                    body: r.get(4)?,
                    content_digest: r.get(5)?,
                })
            },
        )
        .optional()?;
    Ok(row)
}

// The caller can persist work for a newly inserted message in this same
// transaction. Duplicate submissions never invoke the callback.
pub(super) fn write(
    db: &mut Connection,
    root: &Path,
    id: &str,
    head: i64,
    action: Action,
    on_insert: impl FnOnce(&Transaction<'_>, i64) -> Result<()>,
) -> Result<Value> {
    let (kind, token, base, body) = match action {
        Action::Post { key, text } => ("message", key, None, Some(text)),
        Action::Correct {
            key,
            target,
            revision,
            text,
        } => ("corrected", key, Some((target, revision)), Some(text)),
        Action::Forget {
            key,
            target,
            revision,
        } => ("forgotten", key, Some((target, revision)), None),
        _ => return Err("action".into()),
    };
    if let Some(s) = &body {
        valid_text(s, 8192)?;
    }
    let edit = base
        .map(|(target, revision)| -> Result<_> {
            check(revision > 0)?;
            Ok((
                position(id, &target, head)?,
                revision.checked_add(1).ok_or("revision")?,
            ))
        })
        .transpose()?;
    let content_digest = body.as_ref().map(|s| super::digest(s.as_bytes()));
    if let Some(saved) = lookup(db, id, &token)? {
        // Once erased, old text cannot be compared. Only a receipt lookup remains.
        check(
            saved.kind == kind
                && saved.content_digest == content_digest
                && saved.body == body
                && edit.unwrap_or((saved.position, 1)) == (saved.target, saved.revision),
        )?;
        return Ok(saved.reply(id));
    }
    space(root)?;
    let next = head.checked_add(1).ok_or("limit")?;
    let (target, revision) = edit.unwrap_or((next, 1));
    let tx = db.transaction()?;
    if edit.is_some() {
        // A provider suggestion may be forgotten, never rewritten as owner text.
        if body.is_some() {
            check(tx.query_row(
                "SELECT kind='message' FROM history WHERE project=? AND position=?",
                params![id, target],
                |r| r.get(0),
            )?)?;
        }
        check(tx.execute("UPDATE message_event SET body=NULL,content_digest=NULL WHERE project=? AND target=?
            AND revision=? AND body IS NOT NULL",params![id,target,revision-1])?==1)?;
    }
    if let Some(s) = &body {
        // Keep room for tombstones and recovery even when new intake stops.
        let (count, used): (i64, i64) = tx.query_row(
            "SELECT count(*),coalesce(sum(length(CAST(body AS BLOB))),0)
            FROM message_event",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        if count >= 2048 || used + s.len() as i64 > 2 * 1024 * 1024 {
            return Ok(json!({"state":"capacity","project":id}));
        }
    }
    tx.execute("INSERT INTO history(project,position,kind,recorded_s) VALUES(?,?,?,CAST(strftime('%s','now') AS INTEGER))",params![id,next,kind])?;
    tx.execute(
        "INSERT INTO message_event(project,position,token,target,revision,body,content_digest)
        VALUES(?,?,?,?,?,?,?)",
        params![id, next, token, target, revision, body, content_digest],
    )?;
    on_insert(&tx, next)?;
    let reply = lookup(&tx, id, &token)?.ok_or("receipt")?.reply(id);
    commit(tx)?;
    Ok(reply)
}

// Render original messages at their stable positions. Later corrections and
// tombstones are navigation events, never a second copy of the text.
pub(super) fn page(
    db: &Connection,
    id: &str,
    head: i64,
    action: Action,
    annotate: impl Fn(i64, &mut Value) -> Result<()>,
) -> Result<Value> {
    let mut lo = 0;
    let mut hi = head;
    let mut forward = false;
    let mut query = None;
    let mut seen = None;
    match action {
        Action::Entry { cursor } => {
            hi = position(id, &cursor, head)?;
            lo = hi - 1;
        }
        Action::Page {
            after,
            before,
            query: q,
        } => {
            check(after.is_none() || before.is_none())?;
            if let Some(v) = after {
                lo = position(id, &v, head)?;
                forward = true;
            }
            if let Some(v) = before {
                hi = position(id, &v, head)? - 1;
            }
            if let Some(term) = &q {
                valid_text(term, 256)?;
            }
            query = q;
        }
        Action::Resume { reader } => {
            let read = marker(db, id, &reader)?;
            seen = Some(read);
            if read < head {
                lo = read;
                forward = true;
            }
        }
        _ => return Err("navigation".into()),
    }
    let order = if forward { "ASC" } else { "DESC" };
    let mut stmt=db.prepare(&format!("SELECT h.position,h.kind,e.target,e.revision,l.revision,l.body,h.recorded_s
        FROM history h
        LEFT JOIN message_event e ON e.project=h.project AND e.position=h.position
        LEFT JOIN message_event l ON l.project=h.project AND l.target=h.position AND
            l.revision=(SELECT max(revision) FROM message_event WHERE project=h.project AND target=h.position)
        WHERE h.project=?1 AND h.position>?2 AND h.position<=?3
            AND (?4 IS NULL OR instr(l.body,?4)>0)
        ORDER BY h.position {order} LIMIT 51"))?;
    let mut rows = stmt.query(params![id, lo, hi, query])?;
    let mut events = Vec::new();
    let mut more = false;
    let mut remaining = PAGE_BYTES - 1024; // includes envelope, cursors and final newline
    while let Some(row) = rows.next()? {
        let pos: i64 = row.get(0)?;
        let kind: String = row.get(1)?;
        let mut event =
            json!({"cursor":cursor(id,pos),"kind":kind,"recorded_s":row.get::<_,Option<i64>>(6)?});
        match kind.as_str() {
            "project_created" if pos == 1 => event["actor"] = json!("instance"),
            "message" => {
                event["actor"] = json!("owner");
                event["revision"] = json!(row.get::<_, i64>(4)?);
                event["text"] = json!(row.get::<_, Option<String>>(5)?);
                event["forgotten"] = json!(event["text"].is_null());
            }
            #[cfg(feature = "browser-plan")]
            "browser_answer" => {
                event["actor"] = json!("provider");
                event["provider"] = json!("openai");
                event["verified"] = json!(false);
                event["revision"] = json!(row.get::<_, i64>(4)?);
                event["text"] = json!(row.get::<_, Option<String>>(5)?);
                event["forgotten"] = json!(event["text"].is_null());
            }
            "corrected" | "forgotten" => {
                event["actor"] = json!("owner");
                event["target"] = json!(cursor(id, row.get(2)?));
                event["revision"] = json!(row.get::<_, i64>(3)?);
            }
            #[cfg(feature = "provider-replay")]
            "replay_queued"
            | "replay_started"
            | "replay_cancelled"
            | "replay_interrupted"
            | "replay_suggestion"
            | "replay_settled"
            | "replay_waiting_usage" => {
                super::replay::annotate(db, id, pos, &mut event)?;
                if kind == "replay_suggestion" {
                    event["revision"] = json!(row.get::<_, i64>(4)?);
                    event["text"] = json!(row.get::<_, Option<String>>(5)?);
                    event["forgotten"] = json!(event["text"].is_null());
                }
            }
            #[cfg(feature = "project-changes")]
            "change_saved" | "change_approved" | "change_rejected" | "change_pending"
            | "change_published" => {
                super::changes::annotate(db, id, pos, &mut event)?;
            }
            #[cfg(feature = "project-execution")]
            "schedule" => super::schedule::annotate(db, id, pos, &mut event)?,
            #[cfg(feature = "project-execution")]
            "assignment" => super::execution::annotate(db, id, pos, &mut event)?,
            #[cfg(feature = "workspace-work")]
            "commit_activity" => {
                super::work::implementation::commit::annotate(db, id, pos, &mut event)?
            }
            _ => return Err("invalid event".into()),
        }
        // Count any workspace presentation data against the same page limit.
        annotate(pos, &mut event)?;
        let bytes = serde_json::to_vec(&event)?.len() + 1;
        if events.len() == 50 || bytes > remaining {
            more = true;
            break;
        }
        remaining -= bytes;
        events.push(event);
    }
    check(!more || !events.is_empty())?;
    if !forward {
        events.reverse();
    }
    Ok(
        json!({"project":id,"head":cursor(id,head),"events":events,"more":more,
        "direction":if forward {"forward"}else{"backward"},"unread":seen.map(|n|head-n)}),
    )
}

fn marker(db: &Connection, id: &str, reader: &str) -> Result<i64> {
    key(reader)?;
    Ok(db
        .query_row(
            "SELECT position FROM read_position WHERE project=? AND reader=?",
            params![id, reader],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or(0))
}

pub(super) fn apply(db: &mut Connection, root: &Path, id: &str, action: Action) -> Result<Value> {
    let head: i64 = db.query_row(
        "SELECT max(position) FROM history WHERE project=?",
        [id],
        |r| r.get(0),
    )?;
    match action {
        Action::Lookup { key } => {
            Ok(lookup(db, id, &key)?.map_or_else(|| json!({"state":"missing"}), |v| v.reply(id)))
        }
        Action::Read { reader, through } => {
            let pos = position(id, &through, head)?;
            let old = marker(db, id, &reader)?;
            if pos > old {
                space(root)?;
                let tx = db.transaction()?;
                if old == 0 {
                    check(
                        tx.query_row(
                            "SELECT count(*) FROM read_position WHERE project=?",
                            [id],
                            |r| r.get::<_, i64>(0),
                        )? < 8,
                    )?;
                }
                tx.execute(
                    "INSERT INTO read_position VALUES(?,?,?)
                    ON CONFLICT(project,reader) DO UPDATE SET position=excluded.position",
                    params![id, reader, pos],
                )?;
                commit(tx)?;
            }
            Ok(json!({"project":id,"through":cursor(id,old.max(pos)),"unread":head-old.max(pos)}))
        }
        Action::Page { .. } | Action::Entry { .. } | Action::Resume { .. } => {
            page(db, id, head, action, |_, _| Ok(()))
        }
        _ => write(db, root, id, head, action, |_, _| Ok(())),
    }
}
