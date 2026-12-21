//! One prepared browser message. The HTTPS child cannot claim or finish it.
//! The trusted local owner process handles approval, network and accounting.
use super::{check, digest, history, space, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::Path;

const TABLE: &str = "
CREATE TABLE browser_turn(
 slot INTEGER PRIMARY KEY CHECK(slot=1), project TEXT NOT NULL,
 source INTEGER NOT NULL, phase TEXT NOT NULL, approval TEXT, reply INTEGER,
 FOREIGN KEY(project,source) REFERENCES message_event(project,position),
 FOREIGN KEY(project,reply) REFERENCES message_event(project,position)
) STRICT;
CREATE TRIGGER redact_browser AFTER UPDATE OF body ON message_event
WHEN old.body IS NOT NULL AND new.body IS NULL
BEGIN
 UPDATE message_event SET body=NULL,content_digest=NULL WHERE project=old.project AND
 position=(SELECT reply FROM browser_turn WHERE project=old.project AND source=old.position);
 UPDATE browser_turn SET phase='interrupted' WHERE project=old.project AND source=old.position
 AND phase IN ('prepared','claimed');
END;";

pub(super) fn state(db: &Connection, id: &str) -> Result<String> {
    if !db.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='browser_turn')",
        [],
        |r| r.get::<_, bool>(0),
    )? {
        return Ok("empty".into());
    }
    Ok(db
        .query_row(
            "SELECT phase FROM browser_turn WHERE project=?",
            [id],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or_else(|| "unavailable".into()))
}

fn head(db: &Connection, id: &str) -> Result<i64> {
    Ok(db.query_row(
        "SELECT max(position) FROM history WHERE project=?",
        [id],
        |r| r.get(0),
    )?)
}

fn valid(text: &str) -> Result<()> {
    check(
        (1..=512).contains(&text.len())
            && text.trim() == text
            && text.bytes().all(|b| (32..=126).contains(&b)),
    )
}

pub(super) fn prepare(
    db: &mut Connection,
    root: &Path,
    id: &str,
    key: String,
    text: String,
) -> Result<Value> {
    valid(&text)?;
    let token = key.clone();
    let result = history::write(
        db,
        root,
        id,
        head(db, id)?,
        history::Action::Post { key, text },
        |tx, pos| {
            // Creation and the first saved message share one commit. A second
            // submission must never leave an orphan post behind.
            tx.execute_batch(TABLE)?;
            tx.execute(
                "INSERT INTO browser_turn VALUES(1,?,?,'prepared',NULL,NULL)",
                params![id, pos],
            )?;
            Ok(())
        },
    )?;
    check(
        result["state"] != "capacity"
            && db.query_row(
                "SELECT EXISTS(SELECT 1 FROM browser_turn b JOIN message_event m ON
         m.project=b.project AND m.position=b.source WHERE b.project=? AND m.token=?)",
                params![id, token],
                |r| r.get(0),
            )?,
    )?;
    Ok(json!({"live":false,"state":state(db,id)?}))
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Owner {
    Inspect,
    Claim {
        binding: String,
        approval: String,
    },
    Finish {
        binding: String,
        approval: String,
        answer: Value,
    },
}

pub(super) fn owner(db: &mut Connection, root: &Path, id: &str, action: Owner) -> Result<Value> {
    check(db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))? == 2)?;
    let phase = state(db, id)?;
    if !matches!(phase.as_str(), "prepared" | "claimed") {
        check(matches!(action, Owner::Inspect))?;
        return Ok(json!({"state":phase}));
    }
    let (pos, token, text): (i64, String, String) = db.query_row(
        "SELECT m.position,m.token,m.body FROM browser_turn b JOIN message_event m
         ON m.project=b.project AND m.position=b.source WHERE b.project=? AND m.revision=1",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    valid(&text)?;
    let expected = digest(&serde_json::to_vec(&(id, pos, token, &text))?);
    match action {
        Owner::Inspect => {
            if phase == "prepared" {
                Ok(json!({"state":phase,"binding":expected,"text":text}))
            } else {
                Ok(json!({"state":phase}))
            }
        }
        Owner::Claim { binding, approval } => {
            check(
                binding == expected
                    && approval.len() == 64
                    && approval.bytes().all(|b| b.is_ascii_hexdigit()),
            )?;
            space(root)?;
            let tx = db.transaction()?;
            check(tx.execute("UPDATE browser_turn SET phase='claimed',approval=? WHERE project=? AND phase='prepared'",params![approval,id])?==1)?;
            history::commit(tx)?;
            Ok(json!({"state":"claimed"}))
        }
        Owner::Finish {
            binding,
            approval,
            answer,
        } => {
            check(binding == expected)?;
            space(root)?;
            let tx = db.transaction()?;
            check(tx.execute("UPDATE browser_turn SET phase='interrupted' WHERE project=? AND phase='claimed' AND approval=?",params![id,approval])?==1)?;
            if !answer.is_null() {
                let next = append_answer(&tx, id, &approval, &answer)?;
                tx.execute(
                    "UPDATE browser_turn SET phase='answered',reply=? WHERE project=?",
                    params![next, id],
                )?;
            }
            history::commit(tx)?;
            Ok(json!({"state":state(db,id)?}))
        }
    }
}

pub(super) fn append_answer(
    tx: &rusqlite::Transaction<'_>,
    id: &str,
    approval: &str,
    answer: &Value,
) -> Result<i64> {
    let (_, usage, _, _) = atomos_core::responses::answer::verify(&serde_json::to_vec(answer)?)
        .map_err(|_| "invalid answer")?;
    check(usage.input <= 922000 && usage.output <= 128000)?;
    let body = answer["text"].as_str().ok_or("text")?;
    check(body.len()<=8192 && tx.query_row(
                    "SELECT count(*)<2048 AND coalesce(sum(length(CAST(body AS BLOB))),0)+?<=2097152 FROM message_event",
                    [body.len() as i64],|r|r.get(0))?)?;
    let next = head(tx, id)?.checked_add(1).ok_or("limit")?;
    tx.execute(
        "INSERT INTO history VALUES(?,?,'browser_answer',CAST(strftime('%s','now') AS INTEGER))",
        params![id, next],
    )?;
    tx.execute(
        "INSERT INTO message_event VALUES(?,?,?, ?,1,?,?)",
        params![
            id,
            next,
            format!("answer/{approval}"),
            next,
            body,
            digest(body.as_bytes())
        ],
    )?;

    Ok(next)
}
