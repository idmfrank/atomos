//! One finite, explicitly authorized sample schedule per project.
//! Only the local actor advances it. Its cursor commits with the task and plan.
use super::{registry::SAMPLE_REPORT, ReportProcedure, Request, Route, Scope, SAMPLE_GOAL};
use crate::{params, Error, Result, Runtime, State};
use atomos_tools::digest;
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

const GRACE_MS: i64 = 30_000;
const OFF: i64 = i64::MAX;
const TABLE: &str = "CREATE TABLE IF NOT EXISTS report_schedule(
    generation INTEGER PRIMARY KEY CHECK(generation>0),
    spec TEXT NOT NULL, binding TEXT NOT NULL,
    accepted INTEGER NOT NULL DEFAULT 0 CHECK(accepted BETWEEN 0 AND 24),
    last_task INTEGER REFERENCES task(id),
    state TEXT NOT NULL DEFAULT 'active'
) STRICT";

#[derive(Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ScheduleSpec {
    generation: u32,
    procedure: ReportProcedure,
    first_at: i64,
    interval_seconds: u32,
    runs: u8,
}

pub enum ScheduleCommand {
    Set(ScheduleSpec),
    Status(Option<u32>),
    /// Read a named series only if its stored authorization still matches.
    Review(u32),
    Cancel(u32),
}

impl ScheduleSpec {
    pub(crate) fn valid(&self) -> bool {
        self.generation > 0
            && self.procedure == ReportProcedure::reviewed()
            && (1..=24).contains(&self.runs)
            && (60..=86400).contains(&self.interval_seconds)
            && (1..=253402300799).contains(&self.first_at)
    }
    fn due(&self, accepted: u8) -> i64 {
        (self.first_at + i64::from(accepted) * i64::from(self.interval_seconds)) * 1000
    }
    fn binding(&self, c: &Connection, scope: &Scope) -> Result<String> {
        let owner: String = c.query_row(
            "SELECT owner FROM configuration WHERE singleton=1",
            [],
            |r| r.get(0),
        )?;
        let cap = SAMPLE_REPORT;
        Ok(digest(
            json!([
                "schedule-v1",
                self,
                owner,
                scope.binding,
                SAMPLE_GOAL,
                cap.policy,
                cap.capability,
                cap.resource,
                cap.deadline_ms,
                cap.max_dispatches,
                cap.max_model_calls,
                GRACE_MS
            ])
            .to_string()
            .as_bytes(),
        ))
    }
}

pub fn occurrence_key(generation: u32, occurrence: u8) -> String {
    format!("scheduled:{generation}:{occurrence}")
}

struct Entry {
    spec: ScheduleSpec,
    binding: String,
    accepted: u8,
    last_task: Option<i64>,
    state: String,
}

fn load(c: &Connection, generation: Option<u32>) -> Result<Option<Entry>> {
    let exists: bool = c.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='report_schedule')",
        [],
        |r| r.get(0),
    )?;
    if !exists {
        return Ok(None);
    }
    let id = match generation {
        Some(id) => id,
        None => c.query_row(
            "SELECT coalesce(max(generation),0) FROM report_schedule",
            [],
            |r| r.get(0),
        )?,
    };
    let row: Option<(String, String, u8, Option<i64>, String)> = c
        .query_row(
            "SELECT spec,binding,accepted,last_task,state FROM report_schedule WHERE generation=?1",
            [id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                ))
            },
        )
        .optional()?;
    let Some((wire, binding, accepted, last_task, state)) = row else {
        return Ok(None);
    };
    let spec: ScheduleSpec = serde_json::from_str(&wire).map_err(|_| Error::Invalid)?;
    if !(1..=253402300799).contains(&spec.first_at) || wire.len() > 512 {
        return Err(Error::Invalid);
    }
    if spec.generation != id || accepted > spec.runs || (accepted == 0) != last_task.is_none() {
        return Err(Error::Invalid);
    }
    Ok(Some(Entry {
        spec,
        binding,
        accepted,
        last_task,
        state,
    }))
}

impl Entry {
    fn summary(&self) -> Value {
        let (state, reason) = match self.state.as_str() {
            "active" | "cancelled" | "completed" => (self.state.as_str(), None),
            "missed"
            | "overlap"
            | "pressure"
            | "interrupted"
            | "failed"
            | "authority_changed"
            | "occurrence_cancelled" => ("needs_review", Some(self.state.as_str())),
            _ => ("needs_review", Some("invalid")),
        };
        json!({"state":state,"reason":reason,"schedule":self.spec.valid().then_some(&self.spec),
               "generation":self.spec.generation,"accepted":self.accepted,
               "last_task":self.last_task,"next_at":(state=="active" && self.accepted<self.spec.runs)
               .then(|| self.spec.due(self.accepted)/1000)})
    }
    fn close(&self, r: &mut Runtime, now: i64, state: &str) -> Result<i64> {
        r.write(now, |c| {
            if c.execute(
                "UPDATE report_schedule SET state=?1 WHERE generation=?2 AND state='active'",
                params![state, self.spec.generation],
            )? != 1
            {
                return Err(Error::Conflict);
            }
            Ok(OFF)
        })
    }
}

// No schema change until the first explicit, valid authorization.
pub(super) fn command(
    r: &mut Runtime,
    scope: &Scope,
    now: i64,
    cmd: ScheduleCommand,
) -> Result<Value> {
    match cmd {
        ScheduleCommand::Status(None) => {
            return Ok(load(&r.conn, None)?
                .map(|x| x.summary())
                .unwrap_or_else(|| json!({"state":"off"})))
        }
        ScheduleCommand::Status(Some(id)) => {
            return Ok(load(&r.conn, Some(id))?.ok_or(Error::Missing)?.summary())
        }
        ScheduleCommand::Review(id) => {
            let entry = load(&r.conn, Some(id))?.ok_or(Error::Missing)?;
            scope.check()?;
            ReportProcedure::check_contract()?;
            if !entry.spec.valid() || entry.binding != entry.spec.binding(&r.conn, scope)? {
                return Err(Error::Conflict);
            }
            if let Some(task) = entry.last_task {
                if r.get(task)?.submission_key != occurrence_key(id, entry.accepted) {
                    return Err(Error::Conflict);
                }
            }
            return Ok(entry.summary());
        }
        ScheduleCommand::Cancel(id) => {
            let entry = load(&r.conn, None)?
                .filter(|e| e.spec.generation == id)
                .ok_or(Error::Conflict)?;
            if entry.state == "active" {
                entry.close(r, now, "cancelled")?;
            }
        }
        ScheduleCommand::Set(spec) => {
            if !spec.valid() {
                return Err(Error::Invalid);
            }
            scope.check()?;
            ReportProcedure::check_contract()?;
            let binding = spec.binding(&r.conn, scope)?;
            let latest = load(&r.conn, None)?;
            if let Some(entry) = &latest {
                if entry.spec == spec && entry.binding == binding {
                    return Ok(entry.summary());
                }
                if entry.state == "active" {
                    return Err(Error::Conflict);
                }
            }
            let prev = latest.map_or(0, |e| e.spec.generation);
            if prev.checked_add(1) != Some(spec.generation)
                || spec.due(0) <= now
                || spec.due(0) - now > 30 * 86400 * 1000
            {
                return Err(Error::Conflict);
            }
            let wire = serde_json::to_string(&spec).map_err(|_| Error::Invalid)?;
            r.write(now, |c| {
                c.execute_batch(TABLE)?;
                c.execute(
                    "INSERT INTO report_schedule(generation,spec,binding) VALUES(?1,?2,?3)",
                    params![spec.generation, wire, binding],
                )?;
                Ok(())
            })?;
        }
    }
    Ok(load(&r.conn, None)?.ok_or(Error::Missing)?.summary())
}

pub(super) fn record(c: &Connection, generation: u32, slot: u8, id: i64) -> Result<()> {
    if c.execute(
        "UPDATE report_schedule SET accepted=?1,last_task=?2
        WHERE generation=?3 AND accepted=?1-1 AND state='active'",
        params![slot, id, generation],
    )? != 1
    {
        return Err(Error::Conflict);
    }
    Ok(())
}

fn room(c: &Connection, scope: &Scope) -> Result<bool> {
    // Reserve task pages for recording a stop and leave filesystem headroom.
    let pages: i64 = c.query_row("PRAGMA page_count", [], |r| r.get(0))?;
    let cap: i64 = c.query_row(
        "SELECT page_cap FROM configuration WHERE singleton=1",
        [],
        |r| r.get(0),
    )?;
    let Some(path) = c.path() else {
        return Ok(false);
    };
    for root in [std::path::Path::new(path), scope.config.workspace.as_path()] {
        let Ok(v) = rustix::fs::statvfs(root) else {
            return Ok(false);
        };
        if v.f_bavail.saturating_mul(v.f_frsize)
            < scope.config.reserve_bytes.saturating_add(1 << 20)
        {
            return Ok(false);
        }
    }
    Ok(cap - pages >= 16)
}

// The actor admits only when idle and starts the task in that same turn.
// Finding a queued occurrence on open means it died between those commits.
// Stop it before the ordinary queue scan, even if its original window is still open.
pub(super) fn recover(r: &mut Runtime, now: i64) -> Result<()> {
    let Some(entry) = load(&r.conn, None)? else {
        return Ok(());
    };
    let Some(id) = entry.last_task else {
        return Ok(());
    };
    let t = r.get(id)?;
    if t.state != State::Queued {
        return Ok(());
    }
    if t.submission_key != occurrence_key(entry.spec.generation, entry.accepted)
        || t.dispatches != 0
    {
        return Err(Error::Conflict);
    }
    r.write(now, |c| {
        crate::transition(c, id, State::Cancelled, now)?;
        c.execute(
            "UPDATE report_schedule SET state='interrupted' WHERE generation=?1 AND state='active'",
            [entry.spec.generation],
        )?;
        Ok(())
    })
}

// Return the next wake time. Never loop over a backlog or resubmit an accepted slot.
pub(super) fn poll(r: &mut Runtime, scope: &Scope, now: i64, busy: bool) -> Result<i64> {
    let Some(e) = load(&r.conn, None)? else {
        return Ok(OFF);
    };
    if e.state != "active" {
        return Ok(OFF);
    }
    if !e.spec.valid()
        || e.binding != e.spec.binding(&r.conn, scope)?
        || ReportProcedure::check_contract().is_err()
        || scope.check().is_err()
    {
        return e.close(r, now, "authority_changed");
    }
    if let Some(id) = e.last_task {
        let t = r.get(id)?;
        if t.submission_key != occurrence_key(e.spec.generation, e.accepted) {
            return e.close(r, now, "authority_changed");
        }
        match t.state {
            State::Completed => {
                match r.report_proof(id, scope, now) {
                    Ok(_) => {}
                    Err(err @ (Error::Storage | Error::Unhealthy | Error::Clock)) => {
                        return Err(err)
                    }
                    Err(_) => return e.close(r, now, "failed"),
                }
                if e.accepted == e.spec.runs {
                    return e.close(r, now, "completed");
                }
            }
            State::Cancelled | State::Cancelling => return e.close(r, now, "occurrence_cancelled"),
            State::Interrupted => return e.close(r, now, "interrupted"),
            State::Failed | State::WaitingApproval => return e.close(r, now, "failed"),
            State::Queued | State::Running => {
                if e.accepted < e.spec.runs && now >= e.spec.due(e.accepted) {
                    return e.close(r, now, "overlap");
                }
                return Ok(now + 500);
            }
        }
    }
    let due = e.spec.due(e.accepted);
    if now < due {
        return Ok(due);
    }
    if now - due >= GRACE_MS {
        return e.close(r, now, "missed");
    }
    if busy || r.next_queued()?.is_some() {
        return e.close(r, now, "overlap");
    }
    if !room(&r.conn, scope)? {
        return e.close(r, now, "pressure");
    }
    let slot = e.accepted + 1;
    let key = occurrence_key(e.spec.generation, slot);
    match r.submit_plan(
        &key,
        SAMPLE_GOAL,
        &Request::SampleReport {},
        Route::Scheduled(e.spec.generation, slot),
        scope,
        now,
    ) {
        Ok(_) => Ok(now + 500),
        Err(Error::Capacity) => e.close(r, now, "pressure"),
        Err(Error::Invalid | Error::Conflict) => e.close(r, now, "authority_changed"),
        Err(err) => Err(err),
    }
}
