//! Offline simulation only. The optional SDK queue uses one local fixture peer.
#[cfg(feature = "sdk-chat")]
#[path = "sdk_queue.rs"]
mod sdk_queue;
use super::{
    check, digest,
    history::{commit, cursor, position},
    key, space, Result,
};
use atomos_core::responses::{stream::Stream, ExtendedTerminal};
use rusqlite::{params, Connection, OptionalExtension, Transaction};
#[cfg(feature = "sdk-chat")]
pub(super) use sdk_queue::worker;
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
    Queue {
        selection: Selection,
        review: String,
        access: Access,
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
    let mut response = json!({"project":id,"route":t.route,"state":t.phase,"held":t.held,"reported":usage,
        "source":cursor(id,t.source),"revision":t.revision,"simulated":true,"live":false});
    if t.phase == "waiting_usage" {
        let pause: Option<String> =
            db.query_row("SELECT pause FROM replay_gate WHERE id=1", [], |r| r.get(0))?;
        response["reason"] = json!(pause.as_deref().unwrap_or(if room(db)? {
            "recheck_required"
        } else {
            "shared_limit_or_hold"
        }));
    }
    if t.phase == "limit" {
        response["resume_blocked"] = json!("unresolved_send");
    }
    Ok(response)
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
    if e["kind"] == "replay_suggestion" && route == "openai" {
        let raw: Option<String> = db.query_row(
            "SELECT usage FROM replay_event JOIN replay_turn USING(project,token)
            WHERE project=? AND position=?",
            params![id, n],
            |row| row.get(0),
        )?;
        if let Some(raw) = raw {
            let usage: Value = serde_json::from_str(&raw)?;
            if usage["sdk"] == true {
                e["sdk"] = json!(true);
                e["simulated_usage"] = json!({"input":usage["input"],"output":usage["output"]});
            }
        }
    }
    e["verified"] = json!(false);
    Ok(())
}

// A checkpoint is unsent. Only a fresh account-wide signal can move one
// reviewed turn in the selected, verified project to a possible send.
fn reason(access: Access) -> Option<&'static str> {
    match access {
        Access::ChangedAccount | Access::Revoked => Some("authorization"),
        Access::Unknown => Some("unknown"),
        Access::Exhausted => Some("limit"),
        Access::Unavailable => Some("unavailable"),
        Access::Eligible => None,
    }
}

fn gate(tx: &Transaction, pause: Option<&str>) -> Result<()> {
    if pause == Some("authorization") {
        tx.execute(
            "UPDATE replay_turn SET revoked=1 WHERE route='openai' AND phase IN ('pending','sdk_pending','sdk_queued','sdk_claimed','waiting_usage')",
            [],
        )?;
    }
    check(tx.execute("UPDATE replay_gate SET pause=? WHERE id=1", [pause])? == 1)
}

fn room(db: &Connection) -> Result<bool> {
    Ok(capacity(db)?
        && db.query_row(
            "SELECT NOT EXISTS(SELECT 1 FROM replay_turn WHERE phase='sdk_queued')",
            [],
            |row| row.get::<_, bool>(0),
        )?)
}

fn capacity(db: &Connection) -> Result<bool> {
    // Only a started turn spends one of the two admissions. Waiting and
    // cancelling before dispatch must never refund an earlier admission.
    Ok(db.query_row(
        "SELECT NOT EXISTS(SELECT 1 FROM replay_turn WHERE route='openai' AND (held OR phase='limit'))
         AND (SELECT count(*) FROM replay_event e JOIN history h USING(project,position)
              JOIN replay_turn t USING(project,token) WHERE h.kind='replay_started' AND t.route='openai')<2",
        [],
        |r| r.get(0),
    )?)
}

fn resume(tx: &Transaction, id: &str) -> Result<bool> {
    let mut stmt = tx.prepare(
        "SELECT token,source,revision,revoked FROM replay_turn WHERE project=?
         AND phase='waiting_usage' AND route='openai' AND held=0 AND usage IS NULL ORDER BY rowid LIMIT 32",
    )?;
    let waits = stmt
        .query_map([id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, bool>(3)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (k, source, revision, revoked) in waits {
        let s = Selection {
            key: k.clone(),
            source: cursor(id, source),
            revision,
            route: Route::Openai,
        };
        let proof: String = tx.query_row(
            "SELECT proof FROM replay_checkpoint WHERE token=?",
            [&k],
            |r| r.get(0),
        )?;
        let phase = if revoked {
            "authorization"
        } else if current(tx, id, source, revision)?.is_none()
            || review(tx, id, &s)?["review"] != proof
        {
            "stale"
        } else if !room(tx)? {
            return Ok(false);
        } else {
            "pending"
        };
        let start = phase == "pending";
        check(
            tx.execute(
                "UPDATE replay_turn SET phase=?,held=? WHERE token=? AND phase='waiting_usage'",
                params![phase, start, k],
            )? == 1,
        )?;
        tx.execute("DELETE FROM replay_checkpoint WHERE token=?", [&k])?;
        event(
            tx,
            id,
            &k,
            if start {
                "replay_started"
            } else {
                "replay_interrupted"
            },
            None,
        )?;
        if start {
            return Ok(true);
        }
    }
    Ok(false)
}

fn recheck(db: &mut Connection, id: &str, access: Access) -> Result<Value> {
    let pause = reason(access);
    let tx = db.transaction()?;
    gate(&tx, pause)?;
    let resumed = pause.is_none() && resume(&tx, id)?;
    commit(tx)?;
    Ok(
        json!({"state":if pause.is_some(){"blocked"}else{"rechecked"},
        "reason":pause,"resumed":resumed,"simulated":true,"live":false}),
    )
}

enum Mode {
    Begin,
    Queue,
}

fn begin(
    db: &mut Connection,
    id: &str,
    s: Selection,
    proof: String,
    access: Access,
    mode: Mode,
) -> Result<Value> {
    let queue = matches!(mode, Mode::Queue);
    let k = &s.key;
    let source = position(id, &s.source, i64::MAX)?;
    let shared = s.route == Route::Openai;
    check(!queue || shared)?;
    if let Some(t) = lookup(db, id, k)? {
        check((t.source, t.revision, t.route) == (source, s.revision, s.route))?;
        return status(db, id, k);
    }
    check(review(db, id, &s)?["review"] == proof)?;
    let tx = db.transaction()?;
    let mut pause = reason(access).map(str::to_owned);
    if shared {
        if pause.is_some() {
            gate(&tx, pause.as_deref())?;
        } else {
            pause = tx.query_row("SELECT pause FROM replay_gate WHERE id=1", [], |r| r.get(0))?;
        }
    }
    let wait = queue && matches!(pause.as_deref(), Some("limit" | "unknown" | "unavailable"));
    if pause.is_some() && !wait {
        commit(tx)?;
        return Ok(json!({"state":"blocked","reason":pause,"simulated":true,"live":false}));
    }
    let attempts: i64 = tx.query_row("SELECT count(*) FROM replay_turn", [], |r| r.get(0))?;
    if attempts >= 32 {
        commit(tx)?;
        return Ok(json!({"state":"capacity"}));
    }
    if shared && !wait && !room(&tx)? {
        return Ok(json!({"state":"blocked","reason":"shared_limit_or_hold"}));
    }
    let phase = match mode {
        Mode::Queue if wait => "waiting_usage",
        _ => "pending",
    };
    tx.execute(
        "INSERT INTO replay_turn VALUES(?,?,?,?,?,?,?,NULL,0)",
        params![
            k,
            id,
            source,
            s.revision,
            s.route.adapter().name(),
            phase,
            shared && !wait
        ],
    )?;
    if wait {
        // Additive and lazy so previously enabled catalogs remain readable.
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS replay_checkpoint(
            token TEXT PRIMARY KEY REFERENCES replay_turn(token), proof TEXT NOT NULL) STRICT;
            CREATE TRIGGER IF NOT EXISTS redact_checkpoint AFTER UPDATE OF body ON message_event
            WHEN old.body IS NOT NULL AND new.body IS NULL
            BEGIN
              UPDATE replay_checkpoint SET proof='' WHERE token IN (
                SELECT token FROM replay_turn WHERE project=old.project AND source=old.target
                AND revision=old.revision AND phase='waiting_usage'
              );
            END;",
        )?;
        tx.execute(
            "INSERT INTO replay_checkpoint VALUES(?,?)",
            params![k, proof],
        )?;
    }
    event(
        &tx,
        id,
        k,
        if wait {
            "replay_waiting_usage"
        } else {
            "replay_started"
        },
        None,
    )?;
    commit(tx)?;
    status(db, id, k)
}

fn finish(tx: &Transaction, id: &str, k: &str, t: &Turn, outcome: Outcome) -> Result<()> {
    if t.held && outcome == Outcome::Limit {
        gate(tx, Some("limit"))?;
    }
    record_result(tx, id, k, t, outcome, t.route.adapter().receive(outcome))
}

fn record_result(
    tx: &Transaction,
    id: &str,
    k: &str,
    t: &Turn,
    outcome: Outcome,
    result: Option<Suggestion>,
) -> Result<()> {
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
            return recheck(db, id, access);
        }
        Action::Review { selection } => return review(db, id, &selection),
        Action::Status { key } => return status(db, id, &key),
        Action::Begin {
            selection,
            review,
            access,
        } => {
            space(root)?;
            return begin(db, id, selection, review, access, Mode::Begin);
        }
        Action::Queue {
            selection,
            review,
            access,
        } => {
            space(root)?;
            return begin(db, id, selection, review, access, Mode::Queue);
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
        Action::Cancel { .. }
            if matches!(t.phase.as_str(), "pending" | "waiting_usage" | "sdk_queued") =>
        {
            if t.phase == "sdk_queued" {
                tx.execute("DELETE FROM sdk_review WHERE token=?", [k])?;
            }
            if t.phase == "waiting_usage" {
                tx.execute("DELETE FROM replay_checkpoint WHERE token=?", [k])?;
            }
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

// The web peer can only read one timeline or append a local message.
// A browser cannot supply a provider, proof, outcome or catalog operation.
#[cfg(feature = "offline-chat")]
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Chat {
    #[cfg(feature = "chat-session")]
    Ask {
        grant: String,
        key: String,
        text: String,
    },
    #[cfg(feature = "chat-session")]
    StopSession {
        grant: String,
    },
    #[cfg(feature = "browser-plan")]
    Prepare {
        key: String,
        text: String,
    },
    Page {
        before: Option<String>,
    },
    Send {
        key: String,
        text: String,
        #[cfg(feature = "sdk-chat")]
        #[serde(default)]
        sdk: bool,
    },
}

#[cfg(feature = "offline-chat")]
pub(super) fn chat(
    db: &mut Connection,
    root: &Path,
    id: &str,
    name: Value,
    action: Chat,
) -> Result<Value> {
    use super::history::{self, Action as History};
    check(version(db)? == 2)?;
    match action {
        #[cfg(feature = "browser-plan")]
        Chat::Prepare { key, text } => super::browser::prepare(db, root, id, key, text),
        #[cfg(feature = "chat-session")]
        Chat::Ask { grant, key, text } => super::dialog::enqueue(db, root, id, grant, key, text),
        #[cfg(feature = "chat-session")]
        Chat::StopSession { grant } => super::dialog::stop(db, id, &grant),
        Chat::Page { before } => {
            let mut page = history::apply(
                db,
                root,
                id,
                History::Page {
                    after: None,
                    before,
                    query: None,
                },
            )?;
            page["name"] = name;
            page["live"] = json!(false);
            #[cfg(feature = "sdk-chat")]
            {
                sdk_queue::describe(db, id, &mut page)?;
            }
            #[cfg(feature = "browser-plan")]
            {
                page["browser_state"] = json!(super::browser::state(db, id)?);
            }
            #[cfg(feature = "chat-session")]
            if page["browser_state"] == "answered" {
                page["chat_session"] = super::dialog::describe(db, id)?;
            }
            Ok(page)
        }
        Chat::Send {
            key: token,
            text,
            #[cfg(feature = "sdk-chat")]
            sdk,
        } => {
            #[cfg(not(feature = "sdk-chat"))]
            let sdk = false;
            check(text.len() <= 2048)?;
            let route = if sdk || text == "Reply with only the digit for 2 + 3." {
                Route::Openai
            } else {
                Route::Substitute
            };
            // Under one catalog lock, check for an existing receipt and validate
            // any duplicate against the original post. Never resume on redelivery,
            // even after interruption between the independent durable commits.
            let seen = history::apply(db, root, id, History::Lookup { key: token.clone() })?;
            #[cfg(feature = "sdk-chat")]
            if sdk && seen["state"] == "missing" {
                return sdk_queue::enqueue(db, root, id, token, text);
            }
            let post = history::apply(
                db,
                root,
                id,
                History::Post {
                    key: token.clone(),
                    text,
                },
            )?;
            if seen["state"] != "missing" {
                return Ok(json!({"state":"duplicate","live":false}));
            }
            // Separate the adapter's token from browser-selected message keys.
            let k = digest(format!("offline-chat/{id}/{token}").as_bytes())[..32].to_owned();
            check(lookup(db, id, &k)?.is_none())?;
            let selection = Selection {
                key: k.clone(),
                source: post["target"].as_str().ok_or("cursor")?.into(),
                revision: 1,
                route,
            };
            let preview = review(db, id, &selection)?;
            let proof = preview["review"].as_str().ok_or("review")?.to_owned();
            let mut result = apply(
                db,
                root,
                id,
                Action::Begin {
                    selection,
                    review: proof,
                    access: Access::Eligible,
                },
            )?;
            if result["state"] == "pending" {
                result = apply(
                    db,
                    root,
                    id,
                    Action::Finish {
                        key: k,
                        outcome: Outcome::Complete,
                    },
                )?;
            }
            Ok(json!({"state":result["state"],"live":false}))
        }
    }
}
