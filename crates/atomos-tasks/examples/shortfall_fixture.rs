//! Synthetic demonstration only. No owner input, task store or tool process.
use atomos_tasks::local::shortfall::{evaluate, BatchEvidence::SameBatch, Decision::*, ID, POLICY};
use serde_json::json;

fn main() {
    println!("{ID} ({POLICY})");
    for (case, additional, disjoint, expected) in [
        ("partial recovery", 17, true, Verified { missing: 17 }),
        ("complete recovery", 34, true, Verified { missing: 0 }),
        ("possible overlap", 17, false, ClarifyOverlap),
        ("excess records", 35, true, ConflictingCounts),
        ("compound send", 17, true, InvalidRequest),
    ] {
        let mut wire = json!({
            "op": ID, "expected": 320, "first": 286,
            "additional_unique": additional, "disjoint": disjoint
        });
        if case == "compound send" {
            wire["send"] = json!(true);
        }
        let result = evaluate(wire.to_string().as_bytes(), SameBatch);
        assert_eq!(result, expected);
        println!("{case} -> {result:?}");
    }
}
