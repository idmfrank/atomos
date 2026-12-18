//! Explicit offline provider simulation. No transport, credentials, external
//! streams, worker handles or dispatch. Each step can run in a fresh process.
use super::{
    check, digest,
    history::{commit, cursor, position},
    key, space, Result,
};
use atomos_core::responses::{stream::Stream, ExtendedTerminal};
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;

const SCHEMA: &str = "
CREATE TABLE replay_gate(id INTEGER PRIMARY KEY CHECK(id=1),pause TEXT) STRICT;
INSERT INTO replay_gate VALUES(1,NULL);
CREATE TABLE replay_turn(
 token TEXT PRIMARY KEY, project TEXT NOT NULL, source INTEGER NOT NULL, revision INTEGER NOT NULL,
 route TEXT NOT NULL CHECK(route IN ('openai','substitute')),
 phase TEXT NOT NULL, held INTEGER NOT NULL CHECK(held IN (0,1)), usage TEXT, revoked INTEGER NOT NULL,
 UNIQUE(project,token),
 FOREIGN KEY(project,source,revision) REFERENCES message_event(project,target,revision)
) STRICT;
CREATE TABLE replay_event(
 project TEXT NOT NULL, position INTEGER NOT NULL, token TEXT NOT NULL,
 PRIMARY KEY(project,position),
 FOREIGN KEY(project,position) REFERENCES history(project,position),
 FOREIGN KEY(project,token) REFERENCES replay_turn(project,token)
) STRICT;
CREATE TRIGGER redact_replies AFTER UPDATE OF body ON message_event
WHEN old.body IS NOT NULL AND new.body IS NULL
BEGIN
 UPDATE message_event SET body=NULL,content_digest=NULL
 WHERE project=old.project AND position IN (
   SELECT e.position FROM replay_event e JOIN replay_turn t USING(project,token)
   WHERE t.project=old.project AND t.source=old.target AND t.revision=old.revision
 );
END;
";

fn version(db: &Connection) -> Result<i64> {
    Ok(db.query_row("PRAGMA main.user_version", [], |r| r.get(0))?)
}

pub(super) fn enable(db: &mut Connection, root: &Path) -> Result<Value> {
    let v = version(db)?;
    if matches!(v, 1 | 3 | 5 | 7) {
        space(root)?;
        let tx = db.transaction()?;
        tx.execute_batch(SCHEMA)?;
        tx.pragma_update(None, "user_version", v + 1)?;
        commit(tx)?;
    }
    check(matches!(version(db)?, 2 | 4 | 6 | 8))?;
    Ok(json!({"state":"simulation_only","live":false}))
}

#[derive(Deserialize, Serialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Route {
    Openai,
    Substitute,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Selection {
    key: String,
    source: String,
    revision: i64,
    route: Route,
}

#[derive(Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub(super) enum Access {
    Eligible,
    ChangedAccount,
    Revoked,
    Unknown,
    Exhausted,
    Unavailable,
}

#[derive(Deserialize, Serialize, PartialEq, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub(super) enum Outcome {
    Complete,
    Truncated,
    Tool,
    Limit,
    ChangedAccount,
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Action {
    Review {
        selection: Selection,
    },
    Begin {
        selection: Selection,
        review: String,
        access: Access,
    },
    Status {
        key: String,
    },
    Recheck {
        access: Access,
    },
    Cancel {
        key: String,
    },
    Finish {
        key: String,
        outcome: Outcome,
    },
    Settle {
        key: String,
    },
}

struct Suggestion {
    text: String,
    usage: Value,
}

// The only adapter inputs are a single bounded owner message and compiled
// fixtures. No session identifier or transport is needed to rebuild a turn.
trait Adapter {
    fn name(&self) -> &'static str;
    fn preview(&self, text: &str) -> Value;
    fn receive(&self, outcome: Outcome) -> Option<Suggestion>;
}

struct Responses;
struct Substitute;
const MODEL: &str = "gpt-6.3-astra";
const SSE: &str = concat!(
    include_str!("../../../../atomos-provider/fixtures/qualification.sse"),
    "\n"
);

impl Adapter for Responses {
    fn name(&self) -> &'static str {
        "openai"
    }
    fn preview(&self, text: &str) -> Value {
        json!({"destination":"https://api.openai.com/v1/responses","account":"fixture-plan",
        "body":{"model":MODEL,"input":[{"role":"user","content":text}],"reasoning":{"effort":"low"},
            "stream":true,"store":false}})
    }
    fn receive(&self, outcome: Outcome) -> Option<Suggestion> {
        let data = match outcome {
            Outcome::Complete => SSE.to_owned(),
            Outcome::Truncated => SSE
                .split("data: {\"type\":\"response.completed\"")
                .next()?
                .to_owned(),
            Outcome::Tool => SSE.replace("\"type\":\"message\"", "\"type\":\"function_call\""),
            _ => return None,
        };
        let mut stream = Stream::new(MODEL);
        for chunk in data.as_bytes().chunks(37) {
            stream.push(chunk).ok()?;
        }
        let result = stream.finish().ok()?;
        let ExtendedTerminal::Completed(u) = result.terminal else {
            return None;
        };
        if result.text != "5" {
            return None;
        }
        Some(Suggestion {
            text: result.text,
            usage: json!({"input":u.input,"output":u.output,
            "cached_input":u.cached_input,"reasoning_output":u.reasoning_output}),
        })
    }
}

impl Adapter for Substitute {
    fn name(&self) -> &'static str {
        "substitute"
    }
    fn preview(&self, text: &str) -> Value {
        json!({"destination":"offline-fixture","body":{"input":text}})
    }
    fn receive(&self, outcome: Outcome) -> Option<Suggestion> {
        (outcome == Outcome::Complete).then(|| Suggestion {
            text: "Suggestion: review the project. No action taken.".into(),
            usage: Value::Null,
        })
    }
}

impl Route {
    fn adapter(self) -> &'static dyn Adapter {
        match self {
            Self::Openai => &Responses,
            Self::Substitute => &Substitute,
        }
    }
}

fn current(db: &Connection, id: &str, source: i64, revision: i64) -> Result<Option<String>> {
    Ok(db
        .query_row(
            "SELECT m.body FROM message_event m JOIN history h ON
        h.project=m.project AND h.position=m.target WHERE m.project=? AND m.target=?
        AND m.revision=? AND m.body IS NOT NULL AND h.kind='message'",
            params![id, source, revision],
            |r| r.get(0),
        )
        .optional()?)
}

fn review(db: &Connection, id: &str, s: &Selection) -> Result<Value> {
    key(&s.key)?;
    let source = position(id, &s.source, i64::MAX)?;
    let text = current(db, id, source, s.revision)?.ok_or("stale")?;
    check(text.len() <= 2048)?;
    let request = s.route.adapter().preview(&text);
    let data = json!({"project":id,"selection":s,"request":request,
        "scope":"selected_revision_only","tools":0,"live":false,"simulated":true});
    let hash = digest(&serde_json::to_vec(&data)?);
    Ok(json!({"review":hash,"preview":data}))
}

struct Turn {
    route: Route,
    source: i64,
    revision: i64,
    phase: String,
    held: bool,
    usage: Option<String>,
}

fn lookup(db: &Connection, id: &str, k: &str) -> Result<Option<Turn>> {
    key(k)?;
    Ok(db
        .query_row(
            "SELECT route,source,revision,phase,held,usage FROM replay_turn
        WHERE project=? AND token=?",
            params![id, k],
            |r| {
                Ok(Turn {
                    route: match r.get::<_, String>(0)?.as_str() {
                        "openai" => Route::Openai,
                        "substitute" => Route::Substitute,
                        _ => return Err(rusqlite::Error::InvalidQuery),
                    },
                    source: r.get(1)?,
                    revision: r.get(2)?,
                    phase: r.get(3)?,
                    held: r.get(4)?,
                    usage: r.get(5)?,
                })
            },
        )
        .optional()?)
}

fn status(db: &Connection, id: &str, k: &str) -> Result<Value> {
    let Some(t) = lookup(db, id, k)? else {
        return Ok(json!({"state":"missing"}));
    };
    let usage = t
        .usage
        .map(|u| serde_json::from_str::<Value>(&u))
        .transpose()?;
    Ok(
        json!({"project":id,"route":t.route,"state":t.phase,"held":t.held,"reported":usage,
        "source":cursor(id,t.source),"revision":t.revision,"simulated":true,"live":false}),
    )
}

fn event(tx: &Transaction, id: &str, k: &str, kind: &str, text: Option<&str>) -> Result<()> {
    let n: i64 = tx.query_row(
        "SELECT max(position)+1 FROM history WHERE project=?",
        [id],
        |r| r.get(0),
    )?;
    tx.execute(
        "INSERT INTO history VALUES(?,?,?,CAST(strftime('%s','now') AS INTEGER))",
        params![id, n, kind],
    )?;
    tx.execute("INSERT INTO replay_event VALUES(?,?,?)", params![id, n, k])?;
    if let Some(text) = text {
        // Synthetic reply keys cannot collide with owner submission keys.
        tx.execute(
            "INSERT INTO message_event VALUES(?,?,?,?,1,?,?)",
            params![
                id,
                n,
                format!("reply:{k}"),
                n,
                text,
                digest(text.as_bytes())
            ],
        )?;
    }
    Ok(())
}

pub(super) fn annotate(db: &Connection, id: &str, n: i64, e: &mut Value) -> Result<()> {
    let (route, source, revision): (String, i64, i64) = db.query_row(
        "SELECT route,source,revision FROM replay_event JOIN replay_turn USING(project,token)
         WHERE project=? AND position=?",
        params![id, n],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    e["actor"] = json!(if e["kind"] == "replay_suggestion" {
        "provider"
    } else {
        "instance"
    });
    e["provider"] = json!(route);
    e["source"] = json!(cursor(id, source));
    e["source_revision"] = json!(revision);
    e["simulated"] = json!(true);
    if e["kind"] == "replay_interrupted" {
        let reason: String = db.query_row(
            "SELECT phase FROM replay_event JOIN replay_turn USING(project,token)
            WHERE project=? AND position=?",
            params![id, n],
            |r| r.get(0),
        )?;
        e["reason"] = json!(reason);
    }
    e["verified"] = json!(false);
    Ok(())
}

// This catalog represents one synthetic OpenAI account. Only an explicit
// independent recheck can lift a pre-send pause, never a new submission.
fn signal(db: &mut Connection, access: Access, shared: bool) -> Result<Value> {
    let reason = match access {
        Access::ChangedAccount | Access::Revoked => Some("authorization"),
        Access::Unknown => Some("unknown"),
        Access::Exhausted => Some("limit"),
        Access::Unavailable => Some("unavailable"),
        Access::Eligible => None,
    };
    if shared {
        let tx = db.transaction()?;
        if reason == Some("authorization") {
            tx.execute(
                "UPDATE replay_turn SET revoked=1 WHERE route='openai' AND phase='pending'",
                [],
            )?;
        }
        check(tx.execute("UPDATE replay_gate SET pause=? WHERE id=1", [reason])? == 1)?;
        commit(tx)?;
    }
    Ok(
        json!({"state":if reason.is_some(){"blocked"}else{"rechecked"},
        "reason":reason,"simulated":true,"live":false}),
    )
}

fn begin(
    db: &mut Connection,
    id: &str,
    s: Selection,
    proof: String,
    access: Access,
) -> Result<Value> {
    let k = &s.key;
    let source = position(id, &s.source, i64::MAX)?;
    if let Some(t) = lookup(db, id, k)? {
        check((t.source, t.revision, t.route) == (source, s.revision, s.route))?;
        return status(db, id, k);
    }
    check(review(db, id, &s)?["review"] == proof)?;
    if access != Access::Eligible {
        return signal(db, access, s.route == Route::Openai);
    }
    let tx = db.transaction()?;
    let attempts: i64 = tx.query_row("SELECT count(*) FROM replay_turn", [], |r| r.get(0))?;
    if attempts >= 32 {
        return Ok(json!({"state":"capacity"}));
    }
    let held = s.route == Route::Openai;
    if held {
        let pause: Option<String> =
            tx.query_row("SELECT pause FROM replay_gate WHERE id=1", [], |r| r.get(0))?;
        if let Some(reason) = pause {
            return Ok(json!({"state":"blocked","reason":reason}));
        }
        // One possible send at a time. Two synthetic slots total, never
        // replenished by a reply, an account switch, cancellation or restart.
        let (used, blocked): (i64, bool) = tx.query_row(
            "SELECT count(*),
            coalesce(max(held OR phase='limit'),0) FROM replay_turn WHERE route='openai'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        if blocked || used >= 2 {
            return Ok(json!({"state":"blocked","reason":"shared_limit_or_hold"}));
        }
    }
    tx.execute(
        "INSERT INTO replay_turn VALUES(?,?,?,?,?,'pending',?,NULL,0)",
        params![k, id, source, s.revision, s.route.adapter().name(), held],
    )?;
    event(&tx, id, k, "replay_started", None)?;
    commit(tx)?;
    status(db, id, k)
}

fn finish(tx: &Transaction, id: &str, k: &str, t: &Turn, outcome: Outcome) -> Result<()> {
    let result = t.route.adapter().receive(outcome);
    if let Some(s) = &result {
        if t.held {
            tx.execute(
                "UPDATE replay_turn SET usage=? WHERE token=?",
                params![s.usage.to_string(), k],
            )?;
        }
    }
    if t.phase == "cancelled" {
        return Ok(());
    }
    let revoked = t.held
        && tx.query_row("SELECT revoked FROM replay_turn WHERE token=?", [k], |r| {
            r.get::<_, bool>(0)
        })?;
    let (phase, body) = match result {
        _ if revoked => ("authorization", None),
        _ if outcome == Outcome::Limit => ("limit", None),
        _ if outcome == Outcome::ChangedAccount => ("authorization", None),
        None => ("interrupted", None),
        Some(_) if current(tx, id, t.source, t.revision)?.is_none() => ("stale", None),
        Some(s) => {
            let room: bool = tx.query_row(
                "SELECT count(*)<2048 AND
                coalesce(sum(length(CAST(body AS BLOB))),0)+?<=2097152 FROM message_event",
                [s.text.len() as i64],
                |r| r.get(0),
            )?;
            if room {
                ("completed", Some(s.text))
            } else {
                ("capacity", None)
            }
        }
    };
    tx.execute(
        "UPDATE replay_turn SET phase=? WHERE token=?",
        params![phase, k],
    )?;
    let kind = if body.is_some() {
        "replay_suggestion"
    } else {
        "replay_interrupted"
    };
    event(tx, id, k, kind, body.as_deref())
}

pub(super) fn apply(db: &mut Connection, root: &Path, id: &str, action: Action) -> Result<Value> {
    check(matches!(version(db)?, 2 | 4 | 6 | 8))?;
    match action {
        Action::Recheck { access } => {
            space(root)?;
            return signal(db, access, true);
        }
        Action::Review { selection } => return review(db, id, &selection),
        Action::Status { key } => return status(db, id, &key),
        Action::Begin {
            selection,
            review,
            access,
        } => {
            space(root)?;
            return begin(db, id, selection, review, access);
        }
        _ => space(root)?,
    }
    let k = match &action {
        Action::Cancel { key } | Action::Finish { key, .. } | Action::Settle { key } => key,
        _ => unreachable!(),
    };
    let t = lookup(db, id, k)?.ok_or("missing")?;
    let tx = db.transaction()?;
    match action {
        Action::Cancel { .. } if t.phase == "pending" => {
            tx.execute(
                "UPDATE replay_turn SET phase='cancelled' WHERE token=?",
                [k],
            )?;
            event(&tx, id, k, "replay_cancelled", None)?;
        }
        Action::Finish { outcome, .. }
            if t.phase == "pending"
                || (t.phase == "cancelled"
                    && t.held
                    && t.usage.is_none()
                    && outcome == Outcome::Complete) =>
        {
            finish(&tx, id, k, &t, outcome)?
        }
        Action::Settle { .. } if t.held => {
            // Independent simulated reconciliation. No counts supplied by
            // the caller. Unresolved or partial streams cannot clear a hold.
            check(t.usage.is_some())?;
            tx.execute("UPDATE replay_turn SET held=0 WHERE token=?", [k])?;
            event(&tx, id, k, "replay_settled", None)?;
        }
        _ => return status(&tx, id, k),
    }
    commit(tx)?;
    status(db, id, k)
}
