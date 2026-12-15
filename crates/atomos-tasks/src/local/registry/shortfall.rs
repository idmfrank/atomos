//! Offline candidate only. The worker has no command or dispatch route for this operation.
use serde::Deserialize;
use std::time::{Duration, Instant};

pub const ID: &str = "count.shortfall@1";
pub const POLICY: &str = "count-v1";
const MAX_BYTES: usize = 512;
const DEADLINE: Duration = Duration::from_secs(1);

/// Supplied by the fixture separately from the proposed fields.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BatchEvidence {
    SameBatch,
    Unknown,
    Conflicting,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Decision {
    Verified { missing: u32 },
    ClarifyBatch,
    ClarifyOverlap,
    InvalidRequest,
    ConflictingCounts,
    VerificationFailed,
    DeadlineExceeded,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Fields<'a> {
    op: &'a str,
    expected: u32,
    first: u32,
    additional_unique: u32,
    disjoint: Option<bool>,
}

/// Accept exactly one bounded operation. Never strip additional actions or trust
/// a supplied result. Unknown evidence yields no numerical answer.
pub fn evaluate(wire: &[u8], batch: BatchEvidence) -> Decision {
    let start = Instant::now();
    let decision = calculate(wire, batch);
    if start.elapsed() >= DEADLINE {
        return Decision::DeadlineExceeded;
    }
    decision
}

fn calculate(wire: &[u8], batch: BatchEvidence) -> Decision {
    use Decision::*;
    // Serde also permits positional struct input. Only named fields are valid.
    if wire.len() > MAX_BYTES || wire.iter().find(|b| !b.is_ascii_whitespace()) != Some(&b'{') {
        return InvalidRequest;
    }
    let Ok(fields) = serde_json::from_slice::<Fields<'_>>(wire) else {
        return InvalidRequest;
    };
    if fields.op != ID || fields.expected == 0 {
        return InvalidRequest;
    }
    match batch {
        BatchEvidence::Unknown => return ClarifyBatch,
        BatchEvidence::Conflicting => return ConflictingCounts,
        BatchEvidence::SameBatch => {}
    }
    let Some(remaining) = fields.expected.checked_sub(fields.first) else {
        return ConflictingCounts;
    };
    if fields.disjoint != Some(true) {
        return ClarifyOverlap;
    }
    let Some(missing) = remaining.checked_sub(fields.additional_unique) else {
        return ConflictingCounts;
    };
    if !verify(&fields, batch, missing) {
        return VerificationFailed;
    }
    Verified { missing }
}

// Independent conservation check. The sum of three u32 values fits in u64.
fn verify(fields: &Fields<'_>, batch: BatchEvidence, missing: u32) -> bool {
    fields.op == ID
        && fields.expected > 0
        && batch == BatchEvidence::SameBatch
        && fields.disjoint == Some(true)
        && u64::from(fields.first) + u64::from(fields.additional_unique) + u64::from(missing)
            == u64::from(fields.expected)
}

#[cfg(test)]
mod tests {
    use super::{BatchEvidence::*, Decision::*, *};

    const CASE: &str = r#"{"op":"count.shortfall@1","expected":320,"first":286,"additional_unique":17,"disjoint":true}"#;

    #[test]
    fn only_confirmed_disjoint_counts_produce_a_number() {
        assert_eq!(
            evaluate(CASE.as_bytes(), SameBatch),
            Verified { missing: 17 }
        );
        assert_eq!(evaluate(CASE.as_bytes(), Unknown), ClarifyBatch);
        assert_eq!(evaluate(CASE.as_bytes(), Conflicting), ConflictingCounts);
        for flag in ["false", "null"] {
            let wire = CASE.replace("true", flag);
            assert_eq!(evaluate(wire.as_bytes(), SameBatch), ClarifyOverlap);
        }
        let absent = CASE.replace(r#","disjoint":true"#, "");
        assert_eq!(evaluate(absent.as_bytes(), SameBatch), ClarifyOverlap);
    }

    #[test]
    fn conservation_including_exact_completion_and_overflow_boundaries() {
        // Derive the oracle from the total, independently of the two subtractions.
        for expected in [1u32, 2, 17, 320, u32::MAX] {
            for first in [0, 1, 17, 286, expected, u32::MAX] {
                for additional in [0, 1, 17, 34, expected, u32::MAX] {
                    let wire = serde_json::json!({
                        "op": ID, "expected": expected, "first": first,
                        "additional_unique": additional, "disjoint": true
                    });
                    let total = u64::from(first) + u64::from(additional);
                    let want = if total > u64::from(expected) {
                        ConflictingCounts
                    } else {
                        Verified {
                            missing: expected - total as u32,
                        }
                    };
                    assert_eq!(
                        evaluate(wire.to_string().as_bytes(), SameBatch),
                        want,
                        "{wire}"
                    );
                }
            }
        }
    }

    #[test]
    fn invalid_fields_and_compound_actions_are_refused_in_full() {
        for bad in ["0", "-1", "320.0", "4294967296", "\"320\"", "null", "true"] {
            assert_eq!(
                evaluate(CASE.replace("320", bad).as_bytes(), SameBatch),
                InvalidRequest
            );
        }
        for bad in [
            CASE.replace("shortfall@1", "shortfall@2"),
            CASE.replace("shortfall@1", "shortfall@1 and email it"),
            CASE.replace("286", "286,\"first\":287"),
            CASE.replace("286", "286,\"send\":true"),
            CASE.replace("286", "286,\"missing\":17"),
            CASE.replace("286", "286,\"same_batch\":true"),
            CASE.replace("true", r#""true""#),
            CASE.replace(r#","first":286"#, ""),
            format!("{CASE} {CASE}"),
            format!(r#"[{CASE},{{"op":"email"}}]"#),
            r#"["count.shortfall@1",320,286,17,true]"#.into(),
            format!("{CASE:MAX_BYTES$} "),
        ] {
            assert_eq!(evaluate(bad.as_bytes(), SameBatch), InvalidRequest, "{bad}");
        }
    }

    #[test]
    fn verifier_checks_original_evidence_and_rejects_wrong_results() {
        let mut fields: Fields<'_> = serde_json::from_str(CASE).unwrap();
        assert!(verify(&fields, SameBatch, 17));
        assert!(!verify(&fields, SameBatch, 4));
        assert!(!verify(&fields, Unknown, 17));
        fields.disjoint = Some(false);
        assert!(!verify(&fields, SameBatch, 17));
        fields.disjoint = Some(true);
        fields.first = u32::MAX;
        fields.additional_unique = 321;
        assert!(!verify(&fields, SameBatch, 0));
    }
}
