//! One reserved queue position per catalog. Only the project-bound worker
//! can change an unsent SDK turn into a potentially dispatched request.
use super::super::{acquire, history, open, sdk_chat, DB};
use super::*;
use rustix::fs::{flock, inotify, FlockOperation};
use std::{fs::File, os::unix::fs::MetadataExt};

pub(super) fn describe(db: &Connection, id: &str, page: &mut Value) -> Result<()> {
    let (pause, count): (Option<String>, i64) = db.query_row(
        "SELECT pause,(SELECT count(*) FROM replay_turn) FROM replay_gate WHERE id=1",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    page["sdk_ready"] = json!(pause.is_none() && count < 32 && room(db)?);
    let state:Option<String>=db.query_row("SELECT phase FROM replay_turn WHERE project=? AND phase IN ('sdk_queued','sdk_claimed')",[id],|r|r.get(0)).optional()?;
    page["sdk_state"] = json!(match state.as_deref() {
        Some("sdk_claimed") => "running",
        Some(_) if pause.is_some() => "paused",
        Some(_) => "queued",
        None => "idle",
    });
    Ok(())
}

pub(super) fn enqueue(
    db: &mut Connection,
    root: &Path,
    id: &str,
    token: String,
    text: String,
) -> Result<Value> {
    let head: i64 = db.query_row(
        "SELECT max(position) FROM history WHERE project=?",
        [id],
        |r| r.get(0),
    )?;
    let k = digest(format!("offline-chat/{id}/{token}").as_bytes())[..32].to_owned();
    check(lookup(db, id, &k)?.is_none())?;
    let mut state = "blocked";
    let post = history::write(
        db,
        root,
        id,
        head,
        history::Action::Post { key: token, text },
        |tx, pos| {
            let eligible:bool=tx.query_row("SELECT pause IS NULL AND (SELECT count(*) FROM replay_turn)<32 FROM replay_gate WHERE id=1",[],|r|r.get(0))?;
            if !eligible || !room(tx)? {
                return Ok(());
            }
            let s = Selection {
                key: k.clone(),
                source: cursor(id, pos),
                revision: 1,
                route: Route::Openai,
            };
            let preview = review(tx, id, &s)?;
            check(serde_json::to_vec(&preview["preview"]["request"]["body"])?.len() <= 4096)?;
            // Store a commitment to the reviewed revision, never a second prompt.
            tx.execute_batch(
                "CREATE TABLE IF NOT EXISTS sdk_review(
          token TEXT PRIMARY KEY REFERENCES replay_turn(token), proof TEXT NOT NULL) STRICT;
          CREATE TRIGGER IF NOT EXISTS redact_sdk_review AFTER UPDATE OF body ON message_event
          WHEN old.body IS NOT NULL AND new.body IS NULL BEGIN
            DELETE FROM sdk_review WHERE token IN (SELECT token FROM replay_turn
             WHERE project=old.project AND source=old.target AND revision=old.revision);
          END;",
            )?;
            tx.execute(
                "INSERT INTO replay_turn VALUES(?,?,?,1,'openai','sdk_queued',0,NULL,0)",
                params![k, id, pos],
            )?;
            tx.execute(
                "INSERT INTO sdk_review VALUES(?,?)",
                params![k, preview["review"].as_str().ok_or("review")?],
            )?;
            event(tx, id, &k, "replay_queued", None)?;
            state = "queued";
            Ok(())
        },
    )?;
    check(post["target"].is_string())?;
    Ok(json!({"state":state,"live":false}))
}

fn claim(db: &mut Connection, root: &Path, id: &str) -> Result<Option<(String, Value)>> {
    let next:Option<String>=db.query_row("SELECT token FROM replay_turn WHERE project=? AND phase IN ('sdk_queued','sdk_claimed') ORDER BY rowid LIMIT 1",[id],|r|r.get(0)).optional()?;
    let Some(k) = next else { return Ok(None) };
    space(root)?;
    open(db, id)?;
    let t = lookup(db, id, &k)?.ok_or("turn")?;
    check(t.route == Route::Openai && t.usage.is_none())?;
    let tx = db.transaction()?;
    if t.phase == "sdk_claimed" {
        // The sole worker lease was lost after durable dispatch intent.
        // Even a crash before the socket write is ambiguous. Never resend.
        check(t.held)?;
        record_result(&tx, id, &k, &t, Outcome::Truncated, None)?;
        commit(tx)?;
        return Ok(None);
    }
    check(t.phase == "sdk_queued" && !t.held)?;
    let (revoked, paused): (bool, bool) = tx.query_row(
        "SELECT revoked,pause IS NOT NULL FROM replay_turn CROSS JOIN replay_gate WHERE token=?",
        [&k],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let s = Selection {
        key: k.clone(),
        source: cursor(id, t.source),
        revision: t.revision,
        route: t.route,
    };
    let proof: Option<String> = tx
        .query_row("SELECT proof FROM sdk_review WHERE token=?", [&k], |r| {
            r.get(0)
        })
        .optional()?;
    let mut body = None;
    let phase = if revoked {
        "authorization"
    } else if current(&tx, id, t.source, t.revision)?.is_none() {
        "stale"
    } else {
        let preview = review(&tx, id, &s)?;
        if proof.is_none() || preview["review"].as_str() != proof.as_deref() {
            "stale"
        } else if paused || !capacity(&tx)? {
            return Ok(None);
        } else {
            body = Some(preview["preview"]["request"]["body"].clone());
            "sdk_claimed"
        }
    };
    check(
        tx.execute(
            "UPDATE replay_turn SET phase=?,held=? WHERE token=? AND phase='sdk_queued'",
            params![phase, body.is_some(), k],
        )? == 1,
    )?;
    tx.execute("DELETE FROM sdk_review WHERE token=?", [&k])?;
    event(
        &tx,
        id,
        &k,
        if body.is_some() {
            "replay_started"
        } else {
            "replay_interrupted"
        },
        None,
    )?;
    commit(tx)?;
    Ok(body.map(|b| (k, b)))
}

fn cycle(id: &str, lease: &File) -> Result<()> {
    let connect = || -> Result<_> {
        let (lock, root, db, enabled) = acquire(false, false, true)?;
        let now = std::fs::symlink_metadata(DB)?;
        let pin = lease.metadata()?;
        check(enabled && version(&db)? == 2 && now.ino() == pin.ino() && now.dev() == pin.dev())?;
        Ok((lock, root, db))
    };
    let job = {
        let (_lock, root, mut db) = connect()?;
        claim(&mut db, &root, id)?
    };
    let Some((k, body)) = job else { return Ok(()) };
    // No SQLite connection or catalog directory lock across SDK I/O.
    let result = sdk_chat::run(&body)
        .ok()
        .map(|(text, usage)| Suggestion { text, usage });
    let (_lock, root, mut db) = connect()?;
    open(&db, id)?;
    space(&root)?;
    let t = lookup(&db, id, &k)?.ok_or("turn")?;
    check(t.phase == "sdk_claimed" && t.held && t.usage.is_none() && t.route == Route::Openai)?;
    let tx = db.transaction()?;
    record_result(&tx, id, &k, &t, Outcome::Complete, result)?;
    commit(tx)
}

pub(crate) fn worker(id: &str, watch: bool) -> Result<Value> {
    use std::os::unix::fs::OpenOptionsExt;
    key(id)?;
    // Linux flock is independent of SQLite's POSIX byte-range locks.
    let lease = File::options()
        .read(true)
        .custom_flags(rustix::fs::OFlags::NOFOLLOW.bits() as i32)
        .open(DB)?;
    flock(&lease, FlockOperation::NonBlockingLockExclusive)?;
    {
        let (_lock, _, db, enabled) = acquire(false, false, true)?;
        check(enabled && version(&db)? == 2)?;
        open(&db, id)?;
    }
    if watch {
        // Arm before the first scan so startup and missed notifications are safe.
        let fd = inotify::init(inotify::CreateFlags::CLOEXEC)?;
        inotify::add_watch(
            &fd,
            DB,
            inotify::WatchFlags::MODIFY
                | inotify::WatchFlags::MOVE_SELF
                | inotify::WatchFlags::DELETE_SELF,
        )?;
        let mut buf = [std::mem::MaybeUninit::uninit(); 512];
        let mut reader = inotify::Reader::new(fd, &mut buf);
        loop {
            cycle(id, &lease)?;
            reader.next()?;
        }
    }
    cycle(id, &lease)?;
    Ok(json!({"state":"checked","live":false}))
}
