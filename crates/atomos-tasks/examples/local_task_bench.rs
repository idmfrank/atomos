#![forbid(unsafe_code)]
//! Synthetic complete-task measurements, not device or inference evidence.
use atomos_tasks::{
    local::{Config, POLICY},
    worker::{Command, Response, Worker},
    Runtime, State,
};
use atomos_tools::{Budget, Limits, Request, Workspace};
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    sync::{atomic::AtomicBool, Arc},
    time::{Duration, Instant},
};
fn main() {
    let a: Vec<_> = std::env::args_os().skip(1).collect();
    assert_eq!(a.len(), 2);
    let base = PathBuf::from(&a[0]);
    let source = PathBuf::from(&a[1]);
    let workspace = base.join("workspace");
    fs::create_dir(&workspace).unwrap();
    fs::set_permissions(&workspace, fs::Permissions::from_mode(0o700)).unwrap();
    let binary = base.join("tools");
    fs::copy(source, &binary).unwrap();
    fs::set_permissions(&binary, fs::Permissions::from_mode(0o700)).unwrap();
    Workspace::open(
        &workspace,
        Limits {
            bytes: 1048576,
            entries: 256,
            reserve_bytes: 65536,
        },
    )
    .unwrap()
    .execute(
        Request::Initialize {},
        &Budget::new(Arc::new(AtomicBool::new(false)), Duration::from_secs(4)).unwrap(),
    )
    .unwrap();
    let store = base.join("tasks");
    drop(Runtime::initialize(&store, "fixture", POLICY, 4194304).unwrap());
    let config = Config {
        workspace: workspace.clone(),
        binary,
        max_bytes: 1048576,
        max_entries: 256,
        reserve_bytes: 65536,
                services: None,
    };
    let worker = Worker::start_local(&store, "fixture", config).unwrap();
    let h = worker.handle();
    let mut ack = vec![];
    let mut complete = vec![];
    for n in 0..20 {
        let start = Instant::now();
        let t = match h
            .request(Command::LocalSubmit {
                key: format!("create{n}"),
                goal: "synthetic file fixture".into(),
                request: Request::Create {
                    path: format!("f{n}"),
                    text: "x".repeat(8192),
                },
            })
            .unwrap()
        {
            Response::Task(t) => t,
            _ => panic!(),
        };
        ack.push(start.elapsed().as_nanos());
        loop {
            match h.request(Command::Status(t.id)).unwrap() {
                Response::Task(t) if t.state == State::Completed => {
                    assert_eq!(t.dispatches, 1);
                    break;
                }
                Response::Task(t) => assert!(matches!(t.state, State::Queued | State::Running)),
                _ => panic!(),
            }
            assert!(start.elapsed() < Duration::from_secs(5));
            std::thread::sleep(Duration::from_millis(2));
        }
        complete.push(start.elapsed().as_nanos());
        assert_eq!(
            fs::read(workspace.join(format!("f{n}"))).unwrap(),
            vec![b'x'; 8192]
        );
    }
    worker.shutdown().unwrap();
    let mut r = Runtime::open(&store, "fixture", POLICY).unwrap();
    r.recover(i64::MAX / 4).unwrap();
    for id in 1..=20 {
        assert_eq!(r.get(id).unwrap().state, State::Completed);
    }
    for (name, mut values) in [("acceptance", ack), ("verified_completion", complete)] {
        values.sort();
        println!(
            "local_task mode={name} samples=20 errors=0 p50_ms={:.6} p95_ms={:.6} p99_ms={:.6}",
            values[10] as f64 / 1e6,
            values[18] as f64 / 1e6,
            values[19] as f64 / 1e6
        );
    }
    println!("PASS: 20 durable identities, exact 8-KiB file effects, one dispatch each, verified state after restart; no inference");
}
