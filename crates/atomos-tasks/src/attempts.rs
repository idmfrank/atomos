//! Offline-only call accounting against synthetic task identities.
//! No provider, credential, text output, callable permit or network path.
use crate::{params, task, transition, Error, Result, Runtime, State, Task};
use rusqlite::{Connection, OptionalExtension};
use std::path::Path;

const SCHEMA: &str = include_str!("attempts.sql");

/// Immutable limits in synthetic credits. A changed budget cannot reopen a store.
#[derive(Clone, Copy)]
pub struct Limits {
    pub task_calls: u16,
    pub total_calls: u16,
    pub task_cost: u32,
    pub total_cost: u32,
}

impl Limits {
    fn policy(self) -> Result<String> {
        if self.task_calls == 0
            || self.task_calls > 32
            || self.task_calls > self.total_calls
            || self.total_calls > 1024
            || self.task_cost == 0
            || self.task_cost > self.total_cost
        {
            return Err(Error::Invalid);
        }
        Ok(format!(
            "offline-cost-v1.{}.{}.{}.{}",
            self.task_calls, self.total_calls, self.task_cost, self.total_cost
        ))
    }
}

/// One store-wide attempt ID, bound to a task and exact synthetic request bounds.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Attempt {
    pub task: i64,
    pub id: i64,
    pub input: u32,
    pub output: u32,
    pub tools: u32,
}

/// Counts from a trusted offline fixture. Cached and reasoning counts are subsets.
#[derive(Clone, Copy)]
pub struct Usage {
    pub input: u32,
    pub cached: u32,
    pub output: u32,
    pub reasoning: u32,
    pub tools: u32,
}

impl Usage {
    fn cost(self) -> Result<i64> {
        if self.input == 0 || self.cached > self.input || self.reasoning > self.output {
            return Err(Error::Invalid);
        }
        // Widen before pricing. Even five u32 maxima fit comfortably in i64.
        Ok(2 * i64::from(self.input) - i64::from(self.cached)
            + 4 * i64::from(self.output)
            + 8 * i64::from(self.tools))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Reserved,
    Void,
    Unknown,
    Settled,
    Delivered,
    Suppressed,
    Overrun,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Status {
    pub phase: Phase,
    pub reserved: i64,
    pub actual: Option<i64>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Totals {
    pub calls: i64,
    pub held: i64,
    pub spent: i64,
}

fn totals(c: &Connection, task_id: Option<i64>) -> Result<Totals> {
    Ok(c.query_row(
        "SELECT count(*),coalesce(sum(CASE WHEN actual IS NULL THEN reserved END),0),
                coalesce(sum(actual),0) FROM attempt
         WHERE phase!='void' AND (?1 IS NULL OR task_id=?1)",
        [task_id],
        |r| {
            Ok(Totals {
                calls: r.get(0)?,
                held: r.get(1)?,
                spent: r.get(2)?,
            })
        },
    )?)
}

fn lookup(c: &Connection, a: Attempt) -> Result<Option<Status>> {
    let saved = c.query_row(
        "SELECT task_id,input_cap,output_cap,tool_cap,phase,reserved,actual FROM attempt WHERE id=?1",
        [a.id],
        |r| {
            let original = Attempt {
                task: r.get(0)?,
                id: a.id,
                input: r.get(1)?,
                output: r.get(2)?,
                tools: r.get(3)?,
            };
            Ok((original, r.get::<_, String>(4)?, r.get(5)?, r.get(6)?))
        },
    ).optional()?;
    let Some((original, phase, reserved, actual)) = saved else {
        return Ok(None);
    };
    if a != original {
        return Err(Error::Conflict);
    }
    let phase = match phase.as_str() {
        "reserved" => Phase::Reserved,
        "void" => Phase::Void,
        "unknown" => Phase::Unknown,
        "settled" => Phase::Settled,
        "delivered" => Phase::Delivered,
        "suppressed" => Phase::Suppressed,
        "overrun" => Phase::Overrun,
        _ => return Err(Error::Storage),
    };
    Ok(Some(Status {
        phase,
        reserved,
        actual,
    }))
}

fn require(c: &Connection, a: Attempt, phase: Phase) -> Result<()> {
    if lookup(c, a)?.ok_or(Error::Missing)?.phase != phase {
        return Err(Error::State);
    }
    Ok(())
}

// Return a value so the caller can commit a timeout before reporting failure.
fn active(c: &Connection, id: i64, now: i64) -> Result<bool> {
    if task(c, id)?.state != State::Running {
        return Ok(false);
    }
    if crate::charge(c, id, now)? {
        crate::fail(c, id, "task_time", now)?;
        return Ok(false);
    }
    Ok(true)
}

/// Exclusive, size-capped SQLite fixture. Never opens a local worker or inference store.
pub struct Simulation {
    runtime: Runtime,
    limits: Limits,
}

impl Simulation {
    pub fn initialize(dir: &Path, owner: &str, limits: Limits, bytes: u64) -> Result<Self> {
        let runtime =
            Runtime::initialize_with_schema(dir, owner, &limits.policy()?, bytes, SCHEMA)?;
        Ok(Self { runtime, limits })
    }

    pub fn open(dir: &Path, owner: &str, limits: Limits, now: i64) -> Result<Self> {
        let mut runtime = Runtime::open(dir, owner, &limits.policy()?)?;
        let present: bool = runtime.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='trigger' AND name='close_attempt')",
            [],
            |r| r.get(0),
        )?;
        if !present {
            return Err(Error::Storage);
        }
        totals(&runtime.conn, None)?;
        runtime.recover(now)?;
        Ok(Self { runtime, limits })
    }

    pub fn submit(&mut self, key: &str, now: i64) -> Result<Task> {
        self.runtime.submit(key, "Offline accounting fixture", now)
    }

    pub fn start(&mut self, id: i64, now: i64) -> Result<()> {
        self.runtime.start(id, now)
    }

    pub fn cancel(&mut self, id: i64, now: i64) -> Result<()> {
        self.runtime.cancel(id, now)
    }

    pub fn task(&self, id: i64) -> Result<Task> {
        self.runtime.get(id)
    }

    pub fn status(&self, a: Attempt) -> Result<Status> {
        if !self.runtime.healthy {
            return Err(Error::Unhealthy);
        }
        lookup(&self.runtime.conn, a)?.ok_or(Error::Missing)
    }

    pub fn totals(&self) -> Result<Totals> {
        if !self.runtime.healthy {
            return Err(Error::Unhealthy);
        }
        totals(&self.runtime.conn, None)
    }

    /// An exact duplicate returns the durable phase without allocating a new call.
    pub fn reserve(&mut self, a: Attempt, now: i64) -> Result<Phase> {
        if a.id <= 0 || a.task <= 0 || a.output == 0 {
            return Err(Error::Invalid);
        }
        let amount = Usage {
            input: a.input,
            cached: 0,
            output: a.output,
            reasoning: 0,
            tools: a.tools,
        }
        .cost()?;
        let limits = self.limits;
        self.runtime
            .write(now, |c| {
                if let Some(old) = lookup(c, a)? {
                    return Ok(Some(old.phase));
                }
                if !active(c, a.task, now)? {
                    return Ok(None);
                }
                let blocked: bool = c.query_row(
                    "SELECT EXISTS(SELECT 1 FROM attempt
                     WHERE phase IN ('unknown','overrun','settled','reserved'))",
                    [],
                    |r| r.get(0),
                )?;
                if blocked {
                    return Err(Error::Ambiguous);
                }
                for (id, calls, cost) in [
                    (Some(a.task), limits.task_calls, limits.task_cost),
                    (None, limits.total_calls, limits.total_cost),
                ] {
                    let used = totals(c, id)?;
                    if used.calls >= i64::from(calls)
                        || used.held + used.spent + amount > i64::from(cost)
                    {
                        return Err(Error::Budget);
                    }
                }
                c.execute(
                    "INSERT INTO attempt(id,task_id,input_cap,output_cap,tool_cap,reserved,phase)
                     VALUES(?1,?2,?3,?4,?5,?6,'reserved')",
                    params![a.id, a.task, a.input, a.output, a.tools, amount],
                )?;
                Ok(Some(Phase::Reserved))
            })?
            .ok_or(Error::State)
    }

    /// The send itself is simulated by this durable transition. No detachable permit.
    pub fn simulate_send(&mut self, a: Attempt, now: i64) -> Result<()> {
        self.runtime
            .write(now, |c| {
                require(c, a, Phase::Reserved)?;
                if !active(c, a.task, now)? {
                    return Ok(None);
                }
                c.execute("UPDATE attempt SET phase='unknown' WHERE id=?1", [a.id])?;
                Ok(Some(()))
            })?
            .ok_or(Error::State)
    }

    /// Late terminal usage can settle a charge, never revive cancelled work.
    pub fn settle(&mut self, a: Attempt, usage: Usage, now: i64) -> Result<Phase> {
        let cost = usage.cost()?;
        self.runtime.write(now, |c| {
            require(c, a, Phase::Unknown)?;
            let (phase, label) =
                if usage.input > a.input || usage.output > a.output || usage.tools > a.tools {
                    (Phase::Overrun, "overrun")
                } else if active(c, a.task, now)? {
                    (Phase::Settled, "settled")
                } else {
                    (Phase::Suppressed, "suppressed")
                };
            c.execute(
                "UPDATE attempt SET actual=?1,phase=?2 WHERE id=?3",
                params![cost, label, a.id],
            )?;
            Ok(phase)
        })
    }

    /// Commit the one-time simulated delivery before acknowledging it.
    pub fn deliver(&mut self, a: Attempt, finish: bool, now: i64) -> Result<()> {
        self.runtime
            .write(now, |c| {
                require(c, a, Phase::Settled)?;
                if !active(c, a.task, now)? {
                    return Ok(None);
                }
                c.execute("UPDATE attempt SET phase='delivered' WHERE id=?1", [a.id])?;
                if finish {
                    transition(c, a.task, State::Completed, now)?;
                }
                Ok(Some(()))
            })?
            .ok_or(Error::State)
    }
}
