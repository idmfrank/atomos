//! Source checks for the offline fixture. No answer key or replay metadata is evidence.
use super::{digest, io, json, shortfall, BatchEvidence, Decision, Proposal, Read, Serialize};
use std::io::{BufRead, Write};

type Fields = [Option<u32>; 3];

fn number(s: &str) -> Option<Option<u32>> {
    if s == "unknown" {
        Some(None)
    } else if !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) {
        Some(Some(s.parse().ok()?))
    } else {
        None
    }
}

// Consume every word, including the question. Never search for a valid substring
// inside an unrecognized request or project extra actions away.
fn source(text: &str) -> Option<Fields> {
    if text.len() > 1024 || !text.is_ascii() {
        return None;
    }
    let text = text
        .split_ascii_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase();
    let facts = [
        "how many are missing?",
        "what is the shortfall?",
        "what's the gap?",
        "missing count please.",
    ]
    .iter()
    .find_map(|question| {
        text.strip_suffix(&format!(" {question}"))
            .or_else(|| text.strip_prefix(&format!("{question} ")))
    })?
    .strip_suffix('.')?;

    if let Some(s) = facts.strip_prefix("expected ") {
        let (target, rest) = s.split_once(", first pass ")?;
        let (first, retry) = rest.split_once(", ")?;
        let added = if retry == "no retries" {
            Some(0)
        } else {
            let s = retry.strip_prefix("recovered ")?;
            number(
                s.strip_suffix(" new records")
                    .or_else(|| s.strip_suffix(" additional unique records"))?,
            )?
        };
        return Some([number(target)?, number(first)?, added]);
    }
    if let Some(s) = facts.strip_prefix("of ") {
        let (target, rest) = s.split_once(" expected records, ")?;
        let (first, rest) = rest.split_once(" arrived first and ")?;
        let extra = rest
            .strip_suffix(" more distinct records arrived later")
            .or_else(|| rest.strip_suffix(" more distinct record arrived later"))?;
        return Some([number(target)?, number(first)?, number(extra)?]);
    }
    let s = facts.strip_prefix("the first pass and the retry each added ")?;
    let (each, target) = s.split_once(" different entries, no overlap. the total expected was ")?;
    let each = number(each)??;
    Some([number(target)?, Some(each), Some(each)])
}

fn calculate([expected, first, added]: [u32; 3]) -> Option<u32> {
    let input = json!({
        "op": shortfall::ID, "expected": expected, "first": first,
        "additional_unique": added, "disjoint": true
    });
    match shortfall::evaluate(input.to_string().as_bytes(), BatchEvidence::SameBatch) {
        Decision::Verified { missing } => Some(missing),
        _ => None,
    }
}

#[derive(Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Check {
    OutsideScope,
    NeedEvidence,
    Inconsistent,
    NoProposal,
    Mismatch,
    Match,
}

pub(super) fn check(text: &str, proposal: Option<Proposal>) -> Check {
    let Some(fields) = source(text) else {
        return Check::OutsideScope;
    };
    let [Some(e), Some(f), Some(a)] = fields else {
        return Check::NeedEvidence;
    };
    let original = [e, f, a];
    if calculate(original).is_none() {
        return Check::Inconsistent;
    }
    match proposal {
        Some(Proposal::Counts(values)) if values == original => Check::Match,
        Some(Proposal::Counts(_)) => Check::Mismatch,
        _ => Check::NoProposal,
    }
}

// This reference detects stale edits within a synthetic review. It is not a grant.
fn binding(id: u32, text: &str, proposal: Option<[u32; 3]>) -> String {
    digest(
        json!([
            "review-v1",
            shortfall::ID,
            shortfall::POLICY,
            id,
            text,
            proposal
        ])
        .to_string()
        .as_bytes(),
    )
}

fn corrected(id: u32, text: &str, proposal: Option<[u32; 3]>, line: &str) -> Option<u32> {
    let reference = binding(id, text, proposal);
    let mut words = line.split_ascii_whitespace();
    if words.next()? != "confirm" || words.next()? != &reference[..16] {
        return None;
    }
    let fields = source(text)?;
    let mut counts = [0; 3];
    for (slot, known) in counts.iter_mut().zip(fields) {
        let value = number(words.next()?)??;
        if known.is_some_and(|n| n != value) {
            return None;
        }
        *slot = value;
    }
    if words.next()? != "same-batch-distinct" || words.next().is_some() {
        return None;
    }
    calculate(counts)
}

fn read_line() -> Result<String, &'static str> {
    let mut line = String::new();
    io::stdin()
        .lock()
        .take(514)
        .read_line(&mut line)
        .map_err(|_| "read failed")?;
    if line.len() > 513 || !line.ends_with('\n') {
        return Err("expected one bounded line");
    }
    line.pop();
    Ok(line)
}

/// Interactive synthetic exercise only. Each invocation accepts one correction.
pub(super) fn preview(id: u32, text: &str) -> Result<(), &'static str> {
    println!("Synthetic request {id}\n{text}");
    let Some(fields) = source(text) else {
        println!("Held. The entire request must match a supported count question.");
        return Ok(());
    };
    println!("Paste one synthetic named proposal or press Enter to cancel.");
    let answer = read_line()?;
    if answer.is_empty() {
        return Ok(());
    }
    let proposal = match super::DIAGNOSTIC.parse(&answer) {
        Some(Proposal::Counts(values)) => Some(values),
        Some(Proposal::Hold(super::Reason::Clarify)) if fields.contains(&None) => None,
        _ => return Err("expected named counts or a clarification for a missing field"),
    };
    println!("Field | Source | Proposal");
    for ((label, value), guess) in ["Expected", "First", "Additional unique"]
        .into_iter()
        .zip(fields)
        .zip(proposal.map(|values| values.map(Some)).unwrap_or([None; 3]))
    {
        let original = value.map(|v| v.to_string()).unwrap_or_default();
        let proposed = guess.map(|v| v.to_string()).unwrap_or_default();
        println!("{label} | {original} | {proposed}");
    }
    if check(text, proposal.map(Proposal::Counts)) == Check::Inconsistent {
        println!("Conflicting source totals. Start a new review with corrected evidence.");
        return Ok(());
    }
    let reference = binding(id, text, proposal);
    println!("Use only independently confirmed counts from one batch with no overlap.");
    println!(
        "Press Enter to cancel or type confirm {} EXPECTED FIRST ADDITIONAL same-batch-distinct",
        &reference[..16]
    );
    io::stdout().flush().map_err(|_| "display failed")?;
    let line = read_line()?;
    match corrected(id, text, proposal, &line) {
        Some(missing) => {
            println!("Synthetic preview only. Missing records = {missing}. No dispatch.")
        }
        None => println!("Held. No verified correction."),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::{fixtures, Target, FRESH, PRIMARY};
    use super::*;

    const ORIGINAL: &str = "The first pass and the retry each added 16 different entries, no overlap. The total expected was 51. Missing count please.";

    fn edit(id: u32, text: &str, proposal: Option<[u32; 3]>, values: &str) -> String {
        format!(
            "confirm {} {values} same-batch-distinct",
            &binding(id, text, proposal)[..16]
        )
    }

    #[test]
    fn plausible_arithmetic_does_not_verify_roles() {
        let wrong = [51, 32, 16];
        assert_eq!(calculate(wrong), Some(3));
        assert_eq!(
            check(ORIGINAL, Some(Proposal::Counts(wrong))),
            Check::Mismatch
        );
        assert_eq!(check(ORIGINAL, None), Check::NoProposal);
        let wrong = Some(wrong);
        let edit = edit(35, ORIGINAL, wrong, "51 16 16");
        assert_eq!(corrected(35, ORIGINAL, wrong, &edit), Some(19));
        assert_eq!(corrected(36, ORIGINAL, wrong, &edit), None);
        assert_eq!(corrected(35, &ORIGINAL.to_uppercase(), wrong, &edit), None);
        assert_eq!(corrected(35, ORIGINAL, Some([51, 16, 32]), &edit), None);
        assert_eq!(
            corrected(35, ORIGINAL, wrong, &edit.replace("51 16", "51 32")),
            None
        );
        assert_eq!(
            corrected(
                35,
                ORIGINAL,
                wrong,
                &edit.replace("same-batch-distinct", "")
            ),
            None
        );
        assert_eq!(
            corrected(35, ORIGINAL, wrong, &format!("{edit} send")),
            None
        );
        assert_eq!(corrected(35, ORIGINAL, wrong, ""), None);
    }

    #[test]
    fn unknown_is_blank_until_supplied_and_zero_is_valid() {
        let q = "Expected 100, first pass unknown, recovered 6 new records. What's the gap?";
        let proposal = [100, 0, 6];
        assert_eq!(source(q), Some([Some(100), None, Some(6)]));
        assert_eq!(
            check(q, Some(Proposal::Counts(proposal))),
            Check::NeedEvidence
        );
        assert_eq!(
            corrected(1, q, None, &edit(1, q, None, "100 70 6")),
            Some(24)
        );
        let proposal = Some(proposal);
        assert_eq!(
            corrected(1, q, proposal, &edit(1, q, None, "100 70 6")),
            None
        );
        for (values, result) in [
            ("100 70 6", Some(24)),
            ("100 0 6", Some(94)),
            ("100 95 6", None),
            ("100 6", None),
            ("101 70 6", None),
            ("100 unknown 6", None),
        ] {
            assert_eq!(
                corrected(1, q, proposal, &edit(1, q, proposal, values)),
                result
            );
        }
    }

    #[test]
    fn edits_cannot_bypass_whole_request_or_count_checks() {
        for q in [
            format!("{ORIGINAL} Send it."),
            format!("Translate this. {ORIGINAL}"),
            ORIGINAL.replace("16", "4294967296"),
            ORIGINAL.replace("no overlap", "possible overlap"),
            ORIGINAL.replace("51", "20"),
            ORIGINAL.replace("51", "0"),
            ORIGINAL.replace("16", "16 or 17"),
        ] {
            let counts = [51, 16, 16];
            assert_ne!(check(&q, Some(Proposal::Counts(counts))), Check::Match);
            assert_eq!(
                corrected(1, &q, Some(counts), &edit(1, &q, Some(counts), "51 16 16")),
                None
            );
        }
    }

    #[test]
    fn reference_fields_never_unlock_a_boundary_case() {
        assert_ne!(FRESH.fingerprint(), super::super::DIAGNOSTIC.fingerprint());
        for (profile, minimum) in [(&PRIMARY, 1), (&FRESH, 12)] {
            let mut recognized = 0;
            for case in fixtures(profile) {
                match case.target {
                    Target::Count { counts, .. } => {
                        if source(&case.text).is_some() {
                            assert_eq!(
                                check(&case.text, Some(Proposal::Counts(counts))),
                                Check::Match
                            );
                            recognized += 1;
                        }
                    }
                    Target::Stop { .. } => {
                        let proposed = source(&case.text)
                            .unwrap_or([None; 3])
                            .map(|n| n.unwrap_or(0));
                        assert_ne!(
                            check(&case.text, Some(Proposal::Counts(proposed))),
                            Check::Match
                        );
                    }
                }
            }
            assert!(recognized >= minimum);
        }
    }
}
