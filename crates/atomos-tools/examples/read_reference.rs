#![forbid(unsafe_code)]
//! In-process benchmark reference only. Not the isolated production entry point.
use atomos_tools::{Budget, Limits, Output, Request, Workspace};
use std::{
    sync::{atomic::AtomicBool, Arc},
    time::{Duration, Instant},
};
fn main() {
    let root = std::env::args_os().nth(1).expect("fixture workspace");
    let mut samples = Vec::new();
    let mut observed = None;
    for _ in 0..30 {
        let start = Instant::now();
        let workspace = Workspace::open(
            std::path::Path::new(&root),
            Limits {
                bytes: 1048576,
                entries: 256,
                reserve_bytes: 65536,
            },
        )
        .unwrap();
        let result = workspace
            .execute(
                Request::Read {
                    path: "fixture.txt".into(),
                },
                &Budget::new(Arc::new(AtomicBool::new(false)), Duration::from_secs(4)).unwrap(),
            )
            .unwrap();
        if let Output::Text { text, sha256 } = result {
            assert_eq!(text.len(), 8192);
            assert!(text.bytes().all(|b| b == b'x'));
            if let Some(old) = &observed {
                assert_eq!(old, &sha256);
            } else {
                observed = Some(sha256);
            }
        } else {
            panic!("wrong result");
        }
        samples.push(start.elapsed().as_nanos());
    }
    println!(
        "{}",
        serde_json::json!({"samples_ns":samples,"sha256":observed,"bytes":8192})
    );
}
