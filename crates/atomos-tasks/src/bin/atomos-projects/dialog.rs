//! Project-local handoff only. No vault, network or provider input on the web path.
use super::{browser, check, history, space, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

pub(super) const SCHEMA:&str="
CREATE TABLE chat_grant(
 project TEXT PRIMARY KEY REFERENCES project(id), grant_id TEXT NOT NULL UNIQUE,
 expires INTEGER NOT NULL, remaining INTEGER NOT NULL, phase TEXT NOT NULL,
 source INTEGER, serial INTEGER NOT NULL, stopped INTEGER NOT NULL DEFAULT 0,
 FOREIGN KEY(project,source) REFERENCES message_event(project,position)
) STRICT;
CREATE TABLE chat_exchange(
 project TEXT NOT NULL, grant_id TEXT NOT NULL, source INTEGER NOT NULL, reply INTEGER,
 PRIMARY KEY(project,source),
 FOREIGN KEY(project,source) REFERENCES message_event(project,position),
 FOREIGN KEY(project,reply) REFERENCES message_event(project,position)
) STRICT;
CREATE TRIGGER revoke_chat_context AFTER UPDATE OF body ON message_event
WHEN old.body IS NOT NULL AND new.body IS NULL
BEGIN
 UPDATE chat_grant SET stopped=1,phase=CASE WHEN phase='sending' THEN 'sending' ELSE 'closed' END
 WHERE project=old.project AND grant_id IN
 (SELECT grant_id FROM chat_exchange WHERE project=old.project AND (source=old.position OR reply=old.position));
 UPDATE message_event SET body=NULL,content_digest=NULL WHERE project=old.project AND position IN
 (SELECT later.reply FROM chat_exchange first JOIN chat_exchange later USING(project,grant_id)
 WHERE first.project=old.project AND (first.source=old.position OR first.reply=old.position)
 AND later.source>=first.source);
END;";

fn now() -> Result<i64> {
    Ok(SystemTime::now()
        .duration_since(UNIX_EPOCH)?
        .as_secs()
        .try_into()?)
}

fn installed(db: &Connection) -> Result<bool> {
    Ok(db.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='chat_grant')",
        [],
        |r| r.get(0),
    )?)
}

pub(super) fn describe(db: &Connection, id: &str) -> Result<Value> {
    if !installed(db)? {
        return Ok(json!({"phase":"closed","serial":0}));
    }
    let mut v=db.query_row("SELECT grant_id,expires,remaining,phase,serial,stopped FROM chat_grant WHERE project=?",[id],|r|Ok(json!({
  "grant":r.get::<_,String>(0)?,"expires":r.get::<_,i64>(1)?,"remaining":r.get::<_,i64>(2)?,
  "phase":r.get::<_,String>(3)?,"serial":r.get::<_,i64>(4)?,"stopped":r.get::<_,bool>(5)?
 }))).optional()?.unwrap_or_else(||json!({"phase":"closed","serial":0}));
    if v["phase"] == "closed" {
        return Ok(v);
    }
    if v["expires"].as_i64().ok_or("expiry")? <= now()?
        && matches!(v["phase"].as_str(), Some("ready" | "queued"))
    {
        v["phase"] = json!("expired");
    }
    Ok(v)
}

// The first durable post and the selected turn are inseparable. A redelivery
// can only return a receipt for the same key, grant and unchanged content.
pub(super) fn enqueue(
    db: &mut Connection,
    root: &Path,
    id: &str,
    grant: String,
    key: String,
    text: String,
) -> Result<Value> {
    enqueue_bound(db, root, id, grant, key, text, |_| Ok(()))
}

pub(super) fn enqueue_bound(
    db: &mut Connection,
    root: &Path,
    id: &str,
    grant: String,
    key: String,
    text: String,
    bind: impl FnOnce(&rusqlite::Transaction<'_>) -> Result<()>,
) -> Result<Value> {
    check(text.len() <= 2048 && installed(db)?)?;
    let head = db.query_row(
        "SELECT max(position) FROM history WHERE project=?",
        [id],
        |r| r.get(0),
    )?;
    let token = key.clone();
    let result = history::write(
        db,
        root,
        id,
        head,
        history::Action::Post { key, text },
        |tx, pos| {
            check(
                tx.execute(
                    "UPDATE chat_grant SET phase='queued',source=? WHERE project=? AND grant_id=?
      AND phase='ready' AND stopped=0 AND remaining>0 AND expires>?",
                    params![pos, id, grant, now()?],
                )? == 1,
            )?;
            tx.execute(
                "INSERT INTO chat_exchange VALUES(?,?,?,NULL)",
                params![id, grant, pos],
            )?;
            bind(tx)
        },
    )?;
    check(result["state"]=="committed" && db.query_row(
    "SELECT EXISTS(SELECT 1 FROM chat_exchange e JOIN message_event m ON e.project=m.project AND e.source=m.position
      WHERE e.project=? AND e.grant_id=? AND m.token=?)",params![id,grant,token],|r|r.get(0))?)?;
    Ok(json!({"live":false,"state":"saved"}))
}

pub(super) fn stop(db: &mut Connection, id: &str, grant: &str) -> Result<Value> {
    let tx = db.transaction()?;
    check(tx.execute("UPDATE chat_grant SET stopped=1,phase=CASE WHEN phase='sending' THEN phase ELSE 'closed' END
    WHERE project=? AND grant_id=? AND phase IN ('ready','queued','sending')",params![id,grant])?==1)?;
    history::commit(tx)?;
    Ok(json!({"live":false,"state":"stopped"}))
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Owner {
    Inspect,
    Open {
        grant: String,
        approval: String,
        expires: i64,
        limit: i64,
        #[serde(default)]
        continuous: bool,
        serial: i64,
    },
    Claim {
        #[serde(default)]
        isolated: bool,
        grant: String,
        key: String,
        text: String,
        serial: i64,
    },
    Finish {
        grant: String,
        serial: i64,
        answer: Value,
        paused: bool,
    },
    Stop {
        grant: String,
    },
}

pub(super) fn owner(db: &mut Connection, root: &Path, id: &str, action: Owner) -> Result<Value> {
    check(db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))? == 2)?;
    check(!matches!(
        &action,
        Owner::Open {
            continuous: true,
            ..
        }
    ))?;
    scoped_owner(db, root, id, id, action)
}

pub(super) fn scoped_owner(
    db: &mut Connection,
    root: &Path,
    anchor: &str,
    id: &str,
    action: Owner,
) -> Result<Value> {
    let legacy = db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))? == 2;
    #[cfg(feature = "workspace-work")]
    let legacy = legacy || super::work::enabled(db, anchor)?;
    check(legacy)?;
    let prior: String = db.query_row(
        "SELECT approval FROM browser_turn WHERE project=? AND phase='answered'",
        [anchor],
        |r| r.get(0),
    )?;
    let mut v = describe(db, id)?;
    match action {
        Owner::Inspect => {
            v["approval"] = json!(prior);
            if v["phase"] == "queued" {
                let (key, text): (String, String) = db.query_row(
                    "SELECT token,body FROM message_event m JOIN chat_grant g
       ON g.project=m.project AND g.source=m.position WHERE g.project=? AND revision=1",
                    [id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )?;
                #[cfg(feature = "workspace-work")]
                if super::work::implementation::proposal::pending(db, id)?.is_some() {
                    v["isolated"] = json!(true);
                }
                v["key"] = json!(key);
                v["text"] = json!(text);
            }
            return Ok(v);
        }
        Owner::Open {
            grant,
            approval,
            expires,
            limit,
            continuous,
            serial,
        } => {
            let time = now()?;
            // Workspace sessions are bounded by the remaining encrypted usage records.
            let maximum = if continuous { 256 } else { 32 };
            check(
                approval == prior
                    && grant.len() == 64
                    && grant.bytes().all(|b| b.is_ascii_hexdigit())
                    && matches!(v["phase"].as_str(), Some("closed" | "expired" | "paused"))
                    && v["serial"] == serial
                    && (1..=maximum).contains(&limit)
                    && expires > time
                    && expires <= time + 14400,
            )?;
            space(root)?;
            let tx = db.transaction()?;
            if !installed(&tx)? {
                tx.execute_batch(SCHEMA)?;
            }
            tx.execute(
                "INSERT INTO chat_grant VALUES(?,?,?,?,'ready',NULL,?,0)
       ON CONFLICT(project) DO UPDATE SET grant_id=excluded.grant_id,expires=excluded.expires,
       remaining=excluded.remaining,phase='ready',source=NULL,stopped=0",
                params![id, grant, expires, limit, serial],
            )?;
            history::commit(tx)?;
        }
        Owner::Claim {
            isolated,
            grant,
            key,
            text,
            serial,
        } => {
            space(root)?;
            let tx = db.transaction()?;
            #[cfg(feature = "workspace-work")]
            {
                use super::work::implementation::proposal;
                let assignment = proposal::pending(&tx, id)?;
                check(isolated == assignment.is_some())?;
                if let Some(k) = assignment {
                    check(k == key)?;
                    proposal::confirm(&tx, root, id, &k, &text)?;
                }
            }
            #[cfg(not(feature = "workspace-work"))]
            check(!isolated)?;
            check(tx.execute("UPDATE chat_grant SET phase='sending',remaining=remaining-1,serial=serial+1
      WHERE project=? AND grant_id=? AND phase='queued' AND expires>? AND stopped=0 AND remaining>0
      AND serial=? AND source=(SELECT position FROM message_event WHERE project=? AND token=? AND body=? AND revision=1)",
      params![id,grant,now()?,serial,id,key,text])?==1)?;
            history::commit(tx)?;
        }
        Owner::Finish {
            grant,
            serial,
            answer,
            paused,
        } => {
            let tx = db.transaction()?;
            let (pos,remaining,expires,stopped):(i64,i64,i64,bool)=tx.query_row(
      "SELECT source,remaining,expires,stopped FROM chat_grant WHERE project=? AND grant_id=? AND phase='sending' AND serial=?",
      params![id,grant,serial],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?)))?;
            let phase = if answer.is_null() {
                if paused {
                    "paused"
                } else {
                    "interrupted"
                }
            } else {
                check(
                    !paused
                        && tx.query_row(
                            "SELECT NOT EXISTS(SELECT 1 FROM chat_exchange e JOIN message_event m
        ON e.project=m.project AND (e.source=m.position OR e.reply=m.position)
        WHERE e.grant_id=? AND m.body IS NULL)",
                            [&grant],
                            |r| r.get(0),
                        )?,
                )?;
                let reply = browser::append_answer(&tx, id, &format!("{grant}/{serial}"), &answer)?;
                check(tx.execute("UPDATE chat_exchange SET reply=? WHERE project=? AND source=? AND grant_id=? AND reply IS NULL",
        params![reply,id,pos,grant])?==1)?;
                if stopped || remaining == 0 || expires <= now()? {
                    "closed"
                } else {
                    "ready"
                }
            };
            #[cfg(feature = "workspace-work")]
            if let Some(k) = super::work::implementation::proposal::pending(&tx, id)? {
                let state = if !stopped && expires > now()? && !answer.is_null() {
                    "queued"
                } else {
                    "invalidated"
                };
                super::execution::record_in(&tx, id, &k, state)?;
            }
            tx.execute(
                "UPDATE chat_grant SET phase=?,source=NULL WHERE project=?",
                params![phase, id],
            )?;
            history::commit(tx)?;
        }
        Owner::Stop { grant } => return stop(db, id, &grant),
    }
    describe(db, id)
}
