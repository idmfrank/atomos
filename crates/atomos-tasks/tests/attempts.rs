use atomos_tasks::attempts::{Attempt, Limits, Phase, Simulation, Totals, Usage};
use atomos_tasks::{Error, State, MAX_ACTIVE_MS};
use std::fs;
use std::os::unix::fs::DirBuilderExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

const LIMITS: Limits = Limits {
    task_calls: 2,
    total_calls: 3,
    task_cost: 100,
    total_cost: 150,
};
// Reserve 10*2 + 5*4 + 1*8 = 48. Settle (8*2 - 4) + 3*4 + 1*8 = 32.
const A: Attempt = Attempt {
    task: 1,
    id: 1,
    input: 10,
    output: 5,
    tools: 1,
};
const USED: Usage = Usage {
    input: 8,
    cached: 4,
    output: 3,
    reasoning: 2,
    tools: 1,
};

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let p = std::env::temp_dir().join(format!(
            "atomos-attempts-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::DirBuilder::new().mode(0o700).create(&p).unwrap();
        Self(p)
    }
    fn init(&self, limits: Limits) -> Simulation {
        let mut s = Simulation::initialize(&self.0, "fixture", limits, 1024 * 1024).unwrap();
        assert_eq!(s.submit("one", 1).unwrap().id, 1);
        s.start(1, 2).unwrap();
        s
    }
    fn open(&self, now: i64) -> Simulation {
        Simulation::open(&self.0, "fixture", LIMITS, now).unwrap()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn finish(s: &mut Simulation, a: Attempt, last: bool, now: i64) {
    assert_eq!(s.reserve(a, now), Ok(Phase::Reserved));
    s.simulate_send(a, now).unwrap();
    assert_eq!(s.settle(a, USED, now), Ok(Phase::Settled));
    s.deliver(a, last, now).unwrap();
}

#[test]
fn exact_retry_conflicts_call_limits_and_one_time_delivery_survive_restart() {
    let f = Fixture::new();
    let mut s = f.init(LIMITS);
    assert_eq!(s.reserve(A, 3), Ok(Phase::Reserved));
    assert_eq!(s.reserve(A, 3), Ok(Phase::Reserved));
    assert_eq!(
        s.totals().unwrap(),
        Totals {
            calls: 1,
            held: 48,
            spent: 0
        }
    );
    for changed in [
        Attempt { task: 2, ..A },
        Attempt { output: 4, ..A },
        Attempt { input: 12, ..A },
        Attempt { tools: 2, ..A },
    ] {
        assert_eq!(s.reserve(changed, 3), Err(Error::Conflict));
        assert_eq!(s.simulate_send(changed, 3), Err(Error::Conflict));
    }
    assert_eq!(s.settle(A, USED, 3), Err(Error::State));
    assert_eq!(s.simulate_send(A, 2), Err(Error::Clock));
    s.simulate_send(A, 4).unwrap();
    assert_eq!(s.simulate_send(A, 4), Err(Error::State));
    assert_eq!(s.deliver(A, true, 4), Err(Error::State));
    assert_eq!(s.settle(A, USED, 5), Ok(Phase::Settled));
    assert_eq!(s.settle(A, USED, 5), Err(Error::State));
    s.deliver(A, false, 6).unwrap();
    assert_eq!(s.deliver(A, false, 6), Err(Error::State));
    finish(&mut s, Attempt { id: 2, ..A }, false, 7);
    let tiny = Attempt {
        id: 3,
        input: 1,
        output: 1,
        tools: 0,
        ..A
    };
    assert_eq!(s.reserve(tiny, 8), Err(Error::Budget));
    s.cancel(1, 9).unwrap();
    let second = s.submit("two", 10).unwrap().id;
    s.start(second, 11).unwrap();
    finish(
        &mut s,
        Attempt {
            task: second,
            id: 3,
            ..A
        },
        true,
        12,
    );
    drop(s);
    let mut s = f.open(13);
    assert_eq!(s.task(second).unwrap().state, State::Completed);
    assert_eq!(s.submit("two", 14).unwrap().id, second);
    assert_eq!(s.reserve(A, 14), Ok(Phase::Delivered));
    assert_eq!(s.deliver(A, true, 14), Err(Error::State));
    let third = s.submit("three", 15).unwrap().id;
    s.start(third, 16).unwrap();
    assert_eq!(
        s.reserve(
            Attempt {
                task: third,
                id: 4,
                ..tiny
            },
            17
        ),
        Err(Error::Budget)
    );
    assert_eq!(
        s.totals().unwrap(),
        Totals {
            calls: 3,
            held: 0,
            spent: 96
        }
    );
}

#[test]
fn cost_bounds_are_atomic_for_task_and_store_and_cannot_be_reset() {
    for limits in [
        Limits {
            task_cost: 79,
            ..LIMITS
        },
        Limits {
            task_cost: 79,
            total_cost: 79,
            ..LIMITS
        },
    ] {
        let f = Fixture::new();
        let mut s = f.init(limits);
        assert_eq!(
            s.reserve(
                Attempt {
                    input: u32::MAX,
                    ..A
                },
                2
            ),
            Err(Error::Budget)
        );
        finish(&mut s, A, false, 3);
        let mut next = Attempt { id: 2, ..A };
        if limits.total_cost == 79 {
            s.cancel(1, 4).unwrap();
            next.task = s.submit("second", 5).unwrap().id;
            s.start(next.task, 6).unwrap();
        }
        assert_eq!(s.reserve(next, 7), Err(Error::Budget));
        assert_eq!(s.status(next), Err(Error::Missing));
        assert_eq!(
            s.totals().unwrap(),
            Totals {
                calls: 1,
                held: 0,
                spent: 32
            }
        );
        drop(s);
        assert!(matches!(
            Simulation::open(&f.0, "fixture", LIMITS, 8),
            Err(Error::Conflict)
        ));
        assert!(matches!(
            Simulation::open(&f.0, "other", limits, 8),
            Err(Error::Conflict)
        ));
        let mut s = Simulation::open(&f.0, "fixture", limits, 8).unwrap();
        assert_eq!(s.totals().unwrap().spent, 32);
        assert_eq!(s.simulate_send(A, 9), Err(Error::State));
    }
}

#[test]
fn cancellation_before_send_releases_only_unsent_work() {
    let f = Fixture::new();
    let mut s = f.init(LIMITS);
    s.reserve(A, 3).unwrap();
    s.cancel(1, 4).unwrap();
    drop(s);
    let mut s = f.open(5);
    assert_eq!(s.reserve(A, 6), Ok(Phase::Void));
    assert_eq!(s.simulate_send(A, 7), Err(Error::State));
    assert_eq!(
        s.totals().unwrap(),
        Totals {
            calls: 0,
            held: 0,
            spent: 0
        }
    );
    assert_eq!(s.task(1).unwrap().state, State::Cancelled);
}

#[test]
fn unknown_usage_blocks_across_tasks_until_matching_late_evidence() {
    let f = Fixture::new();
    let mut s = f.init(LIMITS);
    s.reserve(A, 3).unwrap();
    s.simulate_send(A, 4).unwrap();
    s.cancel(1, 5).unwrap();
    drop(s);
    let mut s = f.open(6);
    let task = s.submit("next", 7).unwrap().id;
    s.start(task, 8).unwrap();
    let next = Attempt { task, id: 2, ..A };
    assert_eq!(s.reserve(next, 9), Err(Error::Ambiguous));
    assert_eq!(
        s.settle(Attempt { task, ..A }, USED, 9),
        Err(Error::Conflict)
    );
    for usage in [
        Usage { input: 0, ..USED },
        Usage { cached: 9, ..USED },
        Usage {
            reasoning: 4,
            ..USED
        },
    ] {
        assert_eq!(s.settle(A, usage, 9), Err(Error::Invalid));
    }
    assert_eq!(s.reserve(A, 9), Ok(Phase::Unknown));
    assert_eq!(
        s.totals().unwrap(),
        Totals {
            calls: 1,
            held: 48,
            spent: 0
        }
    );
    assert_eq!(s.settle(A, USED, 10), Ok(Phase::Suppressed));
    assert_eq!(s.deliver(A, true, 10), Err(Error::State));
    assert_eq!(s.task(1).unwrap().state, State::Cancelled);
    finish(&mut s, next, true, 11);
    assert_eq!(
        s.totals().unwrap(),
        Totals {
            calls: 2,
            held: 0,
            spent: 64
        }
    );
}

#[test]
fn component_overrun_halts_even_when_total_cost_fits() {
    let f = Fixture::new();
    let mut s = f.init(LIMITS);
    s.reserve(A, 3).unwrap();
    s.simulate_send(A, 4).unwrap();
    let usage = Usage {
        input: 1,
        cached: 0,
        output: 6,
        reasoning: 6,
        tools: 0,
    };
    assert_eq!(s.settle(A, usage, 5), Ok(Phase::Overrun));
    s.cancel(1, 6).unwrap();
    drop(s);
    let mut s = f.open(7);
    assert_eq!(s.status(A).unwrap().actual, Some(26));
    assert_eq!(s.deliver(A, true, 8), Err(Error::State));
    let task = s.submit("two", 9).unwrap().id;
    s.start(task, 10).unwrap();
    assert_eq!(
        s.reserve(Attempt { task, id: 2, ..A }, 11),
        Err(Error::Ambiguous)
    );
}

#[test]
fn cancellation_or_timeout_after_settlement_suppresses_delivery_without_refund() {
    for cancel in [true, false] {
        let f = Fixture::new();
        let mut s = f.init(LIMITS);
        s.reserve(A, 3).unwrap();
        s.simulate_send(A, 4).unwrap();
        s.settle(A, USED, 5).unwrap();
        if cancel {
            s.cancel(1, 6).unwrap();
        }
        assert_eq!(s.deliver(A, true, MAX_ACTIVE_MS + 2), Err(Error::State));
        let expected = if cancel {
            State::Cancelled
        } else {
            State::Failed
        };
        assert_eq!(s.task(1).unwrap().state, expected);
        assert_eq!(s.status(A).unwrap().phase, Phase::Suppressed);
        drop(s);
        let s = f.open(MAX_ACTIVE_MS + 3);
        assert_eq!(s.status(A).unwrap().phase, Phase::Suppressed);
        assert_eq!(
            s.totals().unwrap(),
            Totals {
                calls: 1,
                held: 0,
                spent: 32
            }
        );
    }
}

#[test]
fn process_death_before_and_after_send_settlement_and_delivery() {
    for (stage, phase, calls, held, spent) in [
        ("reserved", Phase::Void, 0, 0, 0),
        ("sent", Phase::Unknown, 1, 48, 0),
        ("settled", Phase::Suppressed, 1, 0, 32),
        ("delivered", Phase::Delivered, 1, 0, 32),
    ] {
        let f = Fixture::new();
        let ready = f.0.join("ready");
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact", "attempt_child"])
            .env("ATTEMPT_FIXTURE", &f.0)
            .env("ATTEMPT_BOUNDARY", stage)
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(8);
        while !ready.exists() && Instant::now() < deadline {
            assert!(
                child.try_wait().unwrap().is_none(),
                "child exited at {stage}"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        child.kill().unwrap();
        child.wait().unwrap();
        assert!(ready.exists(), "timeout at {stage}");
        for now in [10, 11] {
            let mut s = f.open(now);
            let t = s.submit("one", now).unwrap();
            assert_eq!(t.id, 1);
            assert_eq!(
                t.state,
                if stage == "delivered" {
                    State::Completed
                } else {
                    State::Interrupted
                }
            );
            assert_eq!(s.reserve(A, now), Ok(phase));
            assert_eq!(s.simulate_send(A, now), Err(Error::State));
            assert_eq!(s.deliver(A, true, now), Err(Error::State));
            assert_eq!(s.totals().unwrap(), Totals { calls, held, spent });
        }
    }
}

#[test]
#[ignore = "subprocess-only fixture"]
fn attempt_child() {
    let dir = PathBuf::from(std::env::var_os("ATTEMPT_FIXTURE").unwrap());
    let stage = std::env::var("ATTEMPT_BOUNDARY").unwrap();
    let mut s = Simulation::initialize(&dir, "fixture", LIMITS, 1024 * 1024).unwrap();
    s.submit("one", 1).unwrap();
    s.start(1, 2).unwrap();
    s.reserve(A, 3).unwrap();
    if stage != "reserved" {
        s.simulate_send(A, 4).unwrap();
    }
    if stage == "settled" || stage == "delivered" {
        s.settle(A, USED, 5).unwrap();
    }
    if stage == "delivered" {
        s.deliver(A, true, 6).unwrap();
    }
    fs::write(dir.join("ready"), b"ready").unwrap();
    std::thread::sleep(Duration::from_secs(15));
}

#[test]
fn failed_writes_never_acknowledge_send_settlement_or_delivery() {
    for (phase, expected, held, spent) in [
        ("unknown", Phase::Void, 0, 0),
        ("settled", Phase::Unknown, 48, 0),
        ("delivered", Phase::Suppressed, 0, 32),
    ] {
        let f = Fixture::new();
        let mut s = f.init(LIMITS);
        s.reserve(A, 3).unwrap();
        if phase != "unknown" {
            s.simulate_send(A, 4).unwrap();
        }
        if phase == "delivered" {
            s.settle(A, USED, 5).unwrap();
        }
        // Fault injection only in this disposable store. Abort after the row update.
        let db = rusqlite::Connection::open(f.0.join("tasks.db")).unwrap();
        db.execute_batch(&format!(
            "CREATE TRIGGER fault AFTER UPDATE ON attempt WHEN NEW.phase='{phase}'
             BEGIN SELECT RAISE(ABORT,'fixture'); END;"
        ))
        .unwrap();
        drop(db);
        let result = match phase {
            "unknown" => s.simulate_send(A, 6),
            "settled" => s.settle(A, USED, 6).map(|_| ()),
            _ => s.deliver(A, true, 6),
        };
        assert_eq!(result, Err(Error::Storage));
        assert_eq!(s.status(A), Err(Error::Unhealthy));
        assert_eq!(s.deliver(A, true, 7), Err(Error::Unhealthy));
        drop(s);
        let s = f.open(8);
        assert_eq!(s.status(A).unwrap().phase, expected);
        assert_eq!(
            s.totals().unwrap(),
            Totals {
                calls: if held + spent == 0 { 0 } else { 1 },
                held,
                spent
            }
        );
        assert_eq!(s.task(1).unwrap().state, State::Interrupted);
    }
}

#[test]
fn expired_unsent_attempt_never_dispatches_or_keeps_the_active_slot() {
    let f = Fixture::new();
    let mut s = f.init(LIMITS);
    s.reserve(A, 3).unwrap();
    assert_eq!(s.simulate_send(A, MAX_ACTIVE_MS + 2), Err(Error::State));
    assert_eq!(s.status(A).unwrap().phase, Phase::Void);
    assert_eq!(s.task(1).unwrap().failure.as_deref(), Some("task_time"));
    let next = s.submit("two", MAX_ACTIVE_MS + 3).unwrap();
    s.start(next.id, MAX_ACTIVE_MS + 4).unwrap();
    finish(
        &mut s,
        Attempt {
            task: next.id,
            id: 2,
            ..A
        },
        true,
        MAX_ACTIVE_MS + 5,
    );
}
