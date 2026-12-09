#![forbid(unsafe_code)]
//! Deliberately faulty transport fixture, never a production executor.
use std::{
    io::{Read, Write},
    time::Duration,
};
fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    assert_eq!(args[0], "--child-of");
    atomos_tools::isolation::prepare_child(args[1].parse().unwrap()).unwrap();
    atomos_tools::isolation::startup().unwrap();
    let root = std::path::PathBuf::from(&args[3]);
    let mode = std::fs::read_to_string(root.join("fixture-mode")).unwrap();
    let mut wire = String::new();
    std::io::stdin()
        .take(65537)
        .read_to_string(&mut wire)
        .unwrap();
    if mode == "hang" {
        // Publish complete readiness, never an empty or partially written PID.
        let staged = root.join("started.tmp");
        std::fs::write(&staged, std::process::id().to_string()).unwrap();
        std::fs::rename(staged, root.join("started")).unwrap();
        loop {
            std::thread::sleep(Duration::from_millis(50))
        }
    }
    if mode == "malformed" {
        print!("{{");
        return;
    }
    if mode == "oversized" {
        let _ = std::io::stdout().write_all(&vec![b'x'; 100000]);
        return;
    }
    let req: serde_json::Value = serde_json::from_str(&wire).unwrap();
    let text = req["text"].as_str().unwrap();
    println!(
        "{}",
        serde_json::json!({"ok":true,"policy":atomos_tools::POLICY,"output":{"result":"changed","sha256":atomos_tools::digest(text.as_bytes()),"recovery":null}})
    );
}
