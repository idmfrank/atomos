//! Finite catalog checks. A schedule never grants access to publication,
//! provider calls or outside decisions. All transitions hold the catalog lease.
use super::{
    check, digest,
    execution::{self, now, Job},
    history::commit,
    key, open, space, Result,
};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    path::Path,
    sync::atomic::{AtomicI64, Ordering},
};

const GRACE: i64 = 30;
const SCHEMA: &str = "
CREATE TABLE project_schedule(
 project TEXT NOT NULL REFERENCES project(id),generation INTEGER NOT NULL,
 first_at INTEGER NOT NULL,interval_seconds INTEGER NOT NULL,runs INTEGER NOT NULL,
 authority TEXT NOT NULL,observed INTEGER NOT NULL,
 accepted INTEGER NOT NULL DEFAULT 0,completed INTEGER NOT NULL DEFAULT 0,
 state TEXT NOT NULL DEFAULT 'active',reason TEXT,
 PRIMARY KEY(project,generation),
 CHECK(completed BETWEEN 0 AND accepted AND accepted BETWEEN 0 AND runs)
) STRICT;
CREATE UNIQUE INDEX active_series ON project_schedule(project) WHERE state='active';
CREATE TABLE occurrence(
 project TEXT NOT NULL,generation INTEGER NOT NULL,position INTEGER NOT NULL,
 task TEXT NOT NULL UNIQUE,PRIMARY KEY(project,generation,position),
 FOREIGN KEY(project,generation) REFERENCES project_schedule(project,generation),
 FOREIGN KEY(project,task) REFERENCES assignment(project,token)
) STRICT;
CREATE TABLE schedule_event(
 project TEXT NOT NULL,position INTEGER NOT NULL,generation INTEGER NOT NULL,
 state TEXT NOT NULL,reason TEXT,PRIMARY KEY(project,position),
 FOREIGN KEY(project,position) REFERENCES history(project,position),
 FOREIGN KEY(project,generation) REFERENCES project_schedule(project,generation)
) STRICT;";

pub(super) fn enabled(db: &Connection) -> Result<bool> {
    Ok(matches!(
        db.query_row("PRAGMA main.user_version", [], |r| r.get::<_, i64>(0))?,
        7 | 8
    ))
}

pub(super) fn enable(db: &mut Connection, root: &Path) -> Result<Value> {
    let v: i64 = db.query_row("PRAGMA main.user_version", [], |r| r.get(0))?;
    if matches!(v, 5 | 6) {
        space(root)?;
        let tx = db.transaction()?;
        tx.execute_batch(SCHEMA)?;
        tx.pragma_update(None, "user_version", v + 2)?;
        commit(tx)?;
    }
    check(enabled(db)?)?;
    Ok(json!({"state":"schedules_enabled"}))
}

#[derive(Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Plan {
    generation: u32,
    first_at: i64,
    interval_seconds: u32,
    runs: u8,
}

impl Plan {
    fn valid(&self) -> bool {
        self.generation > 0
            && (1..=253402300799).contains(&self.first_at)
            && (60..=86400).contains(&self.interval_seconds)
            && (1..=24).contains(&self.runs)
    }
    fn due(&self, n: u8) -> i64 {
        self.first_at + i64::from(n) * i64::from(self.interval_seconds)
    }
    fn pin(&self, db: &Connection, id: &str) -> Result<String> {
        let scope = execution::authority(db, id, "schedule", &Job::CheckCatalog {})?;
        Ok(digest(&serde_json::to_vec(&(
            "catalog-series-v1",
            scope,
            self,
            GRACE,
        ))?))
    }
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Action {
    Set { plan: Plan },
    Status { generation: Option<u32> },
    Cancel { generation: u32 },
}

struct Series {
    plan: Plan,
    authority: String,
    observed: i64,
    accepted: u8,
    completed: u8,
    state: String,
    reason: Option<String>,
}

fn load(db: &Connection, id: &str, g: Option<u32>) -> Result<Option<Series>> {
    let row = db
        .query_row(
            "SELECT generation,first_at,interval_seconds,runs,authority,observed,
        accepted,completed,state,reason FROM project_schedule WHERE project=?1
        AND (?2 IS NULL OR generation=?2) ORDER BY generation DESC LIMIT 1",
            params![id, g],
            |r| {
                Ok(Series {
                    plan: Plan {
                        generation: r.get(0)?,
                        first_at: r.get(1)?,
                        interval_seconds: r.get(2)?,
                        runs: r.get(3)?,
                    },
                    authority: r.get(4)?,
                    observed: r.get(5)?,
                    accepted: r.get(6)?,
                    completed: r.get(7)?,
                    state: r.get(8)?,
                    reason: r.get(9)?,
                })
            },
        )
        .optional()?;
    if let Some(s) = &row {
        check(s.plan.valid())?;
    }
    Ok(row)
}

fn event(db: &Connection, id: &str, g: u32) -> Result<()> {
    db.execute(
        "INSERT INTO history(project,position,kind,recorded_s)
        SELECT ?,max(position)+1,'schedule',? FROM history WHERE project=?",
        params![id, now()?, id],
    )?;
    check(
        db.execute(
            "INSERT INTO schedule_event SELECT project,
        (SELECT max(position) FROM history WHERE project=?1),generation,state,reason
        FROM project_schedule WHERE project=?1 AND generation=?2",
            params![id, g],
        )? == 1,
    )
}

pub(super) fn annotate(db: &Connection, id: &str, n: i64, e: &mut Value) -> Result<()> {
    let (g, state, reason): (u32, String, Option<String>) = db.query_row(
        "SELECT generation,state,reason FROM schedule_event WHERE project=? AND position=?",
        params![id, n],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    e["actor"] = json!(if matches!(state.as_str(), "active" | "cancelled") {
        "owner"
    } else {
        "instance"
    });
    e["generation"] = json!(g);
    e["state"] = json!(state);
    e["reason"] = json!(reason);
    Ok(())
}

fn status(db: &Connection, id: &str, g: Option<u32>) -> Result<Value> {
    let Some(s) = load(db, id, g)? else {
        return Ok(json!({"state":if g.is_some(){"missing"}else{"off"}}));
    };
    let mut stmt=db.prepare("SELECT o.position,o.task,a.state,a.evidence FROM occurrence o JOIN assignment a
        ON a.project=o.project AND a.token=o.task WHERE o.project=? AND o.generation=? ORDER BY o.position LIMIT 24")?;
    let items = stmt
        .query_map(params![id, s.plan.generation], |r| {
            Ok(json!({
        "position":r.get::<_,u8>(0)?,"task":r.get::<_,String>(1)?,
        "state":r.get::<_,String>(2)?,"local_evidence":r.get::<_,Option<String>>(3)?}))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    check(items.len() == usize::from(s.accepted))?;
    let next = (s.state == "active" && s.accepted < s.plan.runs).then(|| s.plan.due(s.accepted));
    Ok(
        json!({"project":id,"operation":"check_catalog","plan":s.plan,"state":s.state,"reason":s.reason,
        "accepted":s.accepted,"completed":s.completed,"next_at":next,"occurrences":items}),
    )
}

pub(super) fn apply(db: &mut Connection, root: &Path, id: &str, action: Action) -> Result<Value> {
    check(enabled(db)?)?;
    key(id)?;
    if !matches!(action, Action::Cancel { .. }) {
        open(db, id)?;
    }
    match action {
        Action::Status { generation } => status(db, id, generation),
        Action::Set { plan } => {
            check(plan.valid())?;
            if let Some(prior) = load(db, id, None)? {
                if prior.plan == plan {
                    return status(db, id, None);
                }
                check(
                    prior.state != "active"
                        && prior.plan.generation.checked_add(1) == Some(plan.generation),
                )?;
            } else {
                check(plan.generation == 1)?;
            }
            let time = now()?;
            check(plan.first_at > time && plan.first_at <= time + 30 * 86400)?;
            if db.query_row("SELECT count(*)>=128 FROM project_schedule", [], |r| {
                r.get(0)
            })? {
                return Ok(json!({"state":"capacity"}));
            }
            space(root)?;
            let pin = plan.pin(db, id)?;
            let tx = db.transaction()?;
            tx.execute("INSERT INTO project_schedule(project,generation,first_at,interval_seconds,runs,authority,observed)
                VALUES(?,?,?,?,?,?,?)",params![id,plan.generation,plan.first_at,plan.interval_seconds,plan.runs,pin,time])?;
            event(&tx, id, plan.generation)?;
            commit(tx)?;
            status(db, id, None)
        }
        Action::Cancel { generation: g } => {
            // Stopping work remains possible even when the checkout has gone.
            let s = load(db, id, None)?.ok_or("off")?;
            check(g == s.plan.generation && matches!(s.state.as_str(), "active" | "cancelled"))?;
            if s.state == "active" {
                let tx = db.transaction()?;
                tx.execute("UPDATE project_schedule SET state='cancelled' WHERE project=? AND generation=?",params![id,g])?;
                event(&tx, id, g)?;
                if s.accepted > s.completed {
                    let task:String=tx.query_row("SELECT task FROM occurrence WHERE project=? AND generation=? AND position=?",
                        params![id,g,s.accepted],|r|r.get(0))?;
                    execution::record(tx, id, &task, "cancelled")?;
                } else {
                    commit(tx)?;
                }
            }
            Ok(json!({"generation":g,"state":"cancelled"}))
        }
    }
}

// Observe rollback within a worker, and across restart at durable checkpoints.
// Idle polling makes no writes. An untrusted clock is outside this contract.
static HIGH: AtomicI64 = AtomicI64::new(0);
fn clock() -> Result<(i64, i64)> {
    let t = now()?;
    Ok((t, HIGH.fetch_max(t, Ordering::Relaxed)))
}

fn window(t: i64, floor: i64, due: i64) -> std::result::Result<bool, &'static str> {
    if t < floor {
        Err("clock_rollback")
    } else if t >= due + GRACE {
        Err("missed_window")
    } else {
        Ok(t >= due)
    }
}

fn stop(db: &Connection, id: &str, g: u32, reason: &str) -> Result<()> {
    check(
        db.execute(
            "UPDATE project_schedule SET state='needs_review',reason=?
        WHERE project=? AND generation=? AND state='active'",
            params![reason, id, g],
        )? == 1,
    )?;
    event(db, id, g)
}

fn occurrence(id: &str, g: u32, n: u8) -> Result<String> {
    let hash = digest(&serde_json::to_vec(&("catalog-check-v1", id, g, n))?);
    Ok(format!("schedule-{}", &hash[..32]))
}

// At most one admission per lease. Existing interactive and scheduled jobs
// compete for the same slots. Never create a backlog after an outage.
pub(super) fn tick(db: &mut Connection, root: &Path) -> Result<bool> {
    let (time, high) = clock()?;
    let Some(id) = db
        .query_row(
            "SELECT project FROM project_schedule WHERE state='active'
        AND accepted=completed AND (observed>?1 OR ?2>?1 OR first_at+interval_seconds*accepted<=?1)
        ORDER BY first_at+interval_seconds*accepted,project LIMIT 1",
            params![time, high],
            |r| r.get::<_, String>(0),
        )
        .optional()?
    else {
        return Ok(false);
    };
    let s = load(db, &id, None)?.ok_or("series")?;
    let g = s.plan.generation;
    let due = s.plan.due(s.accepted);
    let reason = match window(time, high.max(s.observed), due) {
        Err(why) => Some(why),
        Ok(false) => return Ok(false),
        Ok(true) if open(db, &id).is_err() || s.plan.pin(db, &id)? != s.authority => {
            Some("authority_changed")
        }
        Ok(true) if !execution::room(db)? || space(root).is_err() => Some("capacity"),
        _ => None,
    };
    let tx = db.transaction()?;
    if let Some(reason) = reason {
        stop(&tx, &id, g, reason)?;
        commit(tx)?;
        return Ok(true);
    }
    let n = s.accepted + 1;
    let k = occurrence(&id, g, n)?;
    let job = Job::CheckCatalog {};
    let grant = execution::authority(&tx, &id, &k, &job)?;
    tx.execute(
        "INSERT INTO assignment(token,project,job,authority,state) VALUES(?,?,?,?,'queued')",
        params![k, id, serde_json::to_string(&job)?, grant],
    )?;
    tx.execute(
        "INSERT INTO occurrence VALUES(?,?,?,?)",
        params![id, g, n, k],
    )?;
    check(
        tx.execute(
            "UPDATE project_schedule SET accepted=?,observed=?
        WHERE project=? AND generation=? AND accepted=? AND state='active'",
            params![n, time, id, g, s.accepted],
        )? == 1,
    )?;
    execution::record(tx, &id, &k, "queued")?;
    Ok(true)
}

fn find(db: &Connection, id: &str, k: &str) -> Result<(Series, u8)> {
    let (g, n): (u32, u8) = db.query_row(
        "SELECT generation,position FROM occurrence WHERE project=? AND task=?",
        params![id, k],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    check(n > 0 && occurrence(id, g, n)? == k)?;
    Ok((load(db, id, Some(g))?.ok_or("series")?, n))
}

pub(super) fn dispatchable(db: &Connection, id: &str, k: &str, state: &str) -> Result<bool> {
    let (s, n) = find(db, id, k)?;
    let (time, high) = clock()?;
    // A running occurrence left by a crash may already have performed the
    // check. Keep its uncertainty visible instead of repeating it.
    Ok(state == "queued"
        && s.state == "active"
        && n == s.accepted
        && n == s.completed + 1
        && s.authority == s.plan.pin(db, id)?
        && window(time, high.max(s.observed), s.plan.due(n - 1)) == Ok(true))
}

// Run in the assignment transition transaction. The terminal receipt and
// series cursor cannot disagree after a failed commit or a restart.
pub(super) fn transition(db: &Connection, id: &str, k: &str, state: &str) -> Result<()> {
    if matches!(state, "queued" | "running") {
        return Ok(());
    }
    let (s, n) = find(db, id, k)?;
    if s.state == "cancelled" && state == "cancelled" {
        return Ok(());
    }
    let g = s.plan.generation;
    check(s.state == "active" && n == s.accepted && n == s.completed + 1)?;
    if state != "completed" {
        return stop(db, id, g, state);
    }
    let (time, high) = clock()?;
    let done = n == s.plan.runs;
    check(
        db.execute(
            "UPDATE project_schedule SET completed=?,observed=max(observed,?),
        state=CASE WHEN ? THEN 'completed' ELSE 'active' END WHERE project=? AND generation=?",
            params![n, time, done, id, g],
        )? == 1,
    )?;
    if done {
        event(db, id, g)?;
    } else if time < high.max(s.observed) {
        stop(db, id, g, "clock_rollback")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_excludes_late_and_rolled_back_delivery() {
        assert_eq!(window(99, 98, 100), Ok(false));
        assert_eq!(window(100, 98, 100), Ok(true));
        assert_eq!(window(129, 100, 100), Ok(true));
        assert_eq!(window(130, 100, 100), Err("missed_window"));
        assert_eq!(window(101, 103, 100), Err("clock_rollback"));
    }

    #[test]
    fn each_generation_project_and_position_owns_one_key() {
        let k = occurrence("a", 1, 1).unwrap();
        assert_eq!(k, occurrence("a", 1, 1).unwrap());
        assert_ne!(k, occurrence("a", 2, 1).unwrap());
        assert_ne!(k, occurrence("b", 1, 1).unwrap());
        assert_ne!(k, occurrence("a", 1, 2).unwrap());
    }
}
