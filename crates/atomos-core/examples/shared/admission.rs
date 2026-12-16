//! Identical request fixtures and measurements for both offline comparisons.
use atomos_core::{
    authorization::{Envelope, Policy},
    broker::Request,
    governor::{Limits, Priority},
};
use std::{fs, path::Path, time::Duration};

pub(super) fn policy() -> Policy {
    Policy {
        account: 1,
        host: 2,
        grant: 3,
        window_start: 100,
        window_end: 1000,
        grant_expiry: 900,
        eligible: true,
        direct_scope: true,
        credits_disabled: true,
        auto_purchase_disabled: true,
        app_limit_percent: 90,
        limits: Limits {
            total: 1_000_000,
            background: 100_000,
            interactive_reserve: 300_000,
            per_request: 1500,
        },
    }
}

pub(super) fn env(id: u64) -> Envelope {
    Envelope {
        account: 1,
        host: 2,
        grant: 3,
        request_id: id,
        now: 200,
        expires_at: 230,
    }
}

pub(super) fn req(id: u64) -> Request<'static> {
    Request {
        turn: 4,
        task: 5,
        text: "question",
        priority: if id % 2 == 0 {
            Priority::Background
        } else {
            Priority::Interactive
        },
        max_output: 64,
    }
}

pub(super) fn stats(name: &str, mut data: Vec<Duration>) {
    data.sort();
    let n = data.len();
    let p = |v: usize| data[(n * v).div_ceil(100).saturating_sub(1)].as_secs_f64() * 1000.;
    println!(
        "metric={name} samples={n} p50_ms={:.6} p95_ms={:.6} p99_ms={:.6}",
        p(50),
        p(95),
        p(99)
    );
}

pub(super) fn bytes(root: &Path) -> u64 {
    fs::read_dir(root)
        .unwrap()
        .map(|e| {
            let p = e.unwrap().path();
            if p.is_dir() {
                bytes(&p)
            } else if p.file_name().unwrap() != "writer.lock" {
                fs::metadata(p).unwrap().len()
            } else {
                0
            }
        })
        .sum()
}
