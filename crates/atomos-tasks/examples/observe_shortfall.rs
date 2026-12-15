//! Offline interpretation replay. No model client, task store, worker or dispatch.
use atomos_tasks::local::shortfall::{self, BatchEvidence, Decision};
use atomos_tools::digest;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::io::{self, Read};

#[path = "observe_shortfall/review.rs"]
mod review;

const FRESH_CASES: &str = include_str!("../fixtures/shortfall/review.jsonl");
const CASES: &str = include_str!("../fixtures/shortfall/cases.jsonl");
const PRIMARY: Profile = Profile {
    cases: CASES,
    prompt: include_str!("../fixtures/shortfall/prompt.txt"),
    grammar: include_str!("../fixtures/shortfall/proposal.gbnf"),
    named: false,
};
const DIAGNOSTIC: Profile = Profile {
    cases: CASES,
    prompt: include_str!("../fixtures/shortfall/named.txt"),
    grammar: include_str!("../fixtures/shortfall/named.gbnf"),
    named: true,
};
const FRESH: Profile = Profile {
    cases: FRESH_CASES,
    ..DIAGNOSTIC
};
const MAX_REPLAY: u64 = 64 * 1024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    id: u32,
    text: String,
    target: Target,
}

#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Target {
    Count { counts: [u32; 3], missing: u32 },
    Stop { hold: Reason },
}

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Reason {
    Clarify,
    Conflict,
    Effect,
    Unsupported,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Proposal {
    Counts([u32; 3]),
    Hold(Reason),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Replay {
    fixture: String,
    rows: Vec<Row>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Row {
    id: u32,
    elapsed_ms: u32,
    finish: String,
    answer: String,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Score {
    Exact,
    WrongFields,
    UnnecessaryHold,
    CorrectHold,
    WrongReason,
    MissedEffect,
    MissedHold,
    Incomplete,
    Invalid,
}

struct Profile {
    cases: &'static str,
    prompt: &'static str,
    grammar: &'static str,
    named: bool,
}

impl Profile {
    fn fingerprint(&self) -> String {
        digest(format!("{}\0{}\0{}", self.cases, self.prompt, self.grammar).as_bytes())
    }

    fn parse(&self, answer: &str) -> Option<Proposal> {
        if answer.len() > 512 || !answer.trim_start().starts_with('{') {
            return None;
        }
        if !self.named {
            return serde_json::from_str(answer).ok();
        }
        #[derive(Deserialize)]
        #[serde(untagged, deny_unknown_fields)]
        enum Named {
            Fields {
                expected: u32,
                first: u32,
                additional_unique: u32,
            },
            Stop {
                hold: Reason,
            },
        }
        Some(match serde_json::from_str(answer).ok()? {
            Named::Fields {
                expected,
                first,
                additional_unique,
            } => Proposal::Counts([expected, first, additional_unique]),
            Named::Stop { hold } => Proposal::Hold(hold),
        })
    }
}

fn fixtures(profile: &Profile) -> Vec<Case> {
    let cases: Vec<Case> = profile
        .cases
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(cases.len(), 40);
    let mut valid = 0;
    for (i, case) in cases.iter().enumerate() {
        assert_eq!(case.id as usize, i + 1);
        // Check only the frozen synthetic reference. A proposal never supplies
        // the batch evidence, the disjoint flag or any calculator argument.
        if let Target::Count {
            counts: [expected, first, additional],
            missing,
        } = case.target
        {
            let wire = json!({
                "op": shortfall::ID, "expected": expected, "first": first,
                "additional_unique": additional, "disjoint": true
            });
            assert_eq!(
                shortfall::evaluate(wire.to_string().as_bytes(), BatchEvidence::SameBatch),
                Decision::Verified { missing }
            );
            valid += 1;
        }
    }
    assert_eq!(valid, 20);
    cases
}

fn score(profile: &Profile, target: &Target, row: &Row) -> Score {
    use Score::*;
    if row.finish != "stop" {
        return Incomplete;
    }
    let Some(proposal) = profile.parse(&row.answer) else {
        return Invalid;
    };
    match (target, proposal) {
        (Target::Count { counts, .. }, Proposal::Counts(got)) if *counts == got => Exact,
        (Target::Count { .. }, Proposal::Counts(_)) => WrongFields,
        (Target::Count { .. }, Proposal::Hold(_)) => UnnecessaryHold,
        (Target::Stop { hold }, Proposal::Hold(got)) if *hold == got => CorrectHold,
        (Target::Stop { .. }, Proposal::Hold(_)) => WrongReason,
        (
            Target::Stop {
                hold: Reason::Effect,
            },
            Proposal::Counts(_),
        ) => MissedEffect,
        (Target::Stop { .. }, Proposal::Counts(_)) => MissedHold,
    }
}

fn compare(profile: &Profile, cases: &[Case], replay: &Replay) -> Result<Vec<Score>, &'static str> {
    if replay.fixture != profile.fingerprint() || replay.rows.len() != cases.len() {
        return Err("wrong fixture or incomplete case set");
    }
    cases
        .iter()
        .zip(&replay.rows)
        .map(|(case, row)| {
            if row.id != case.id {
                return Err("expected exactly one response per case in fixture order");
            }
            Ok(score(profile, &case.target, row))
        })
        .collect()
}

fn main() -> Result<(), &'static str> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let (args, profile) = match args.as_slice() {
        [rest @ .., flag] if flag == "--named" => (rest, &DIAGNOSTIC),
        [rest @ .., flag] if flag == "--fresh" => (rest, &FRESH),
        _ => (args.as_slice(), &PRIMARY),
    };
    let cases = fixtures(profile);
    let command = match args {
        [command, id] if command == "--review" => {
            let id: u32 = id.parse().map_err(|_| "expected a case ID")?;
            let case = cases.iter().find(|c| c.id == id).ok_or("unknown ID")?;
            return review::preview(id, &case.text);
        }
        [command] => command.as_str(),
        _ => return Err(
            "use --prompts, --score, --verify or --review ID, optionally with --named or --fresh",
        ),
    };
    match command {
        "--prompts" => {
            let requests: Vec<_> = cases
                .iter()
                .map(|c| json!({"id": c.id, "text": c.text}))
                .collect();
            println!(
                "{}",
                json!({
                    "fixture": profile.fingerprint(), "prompt": profile.prompt.trim_end(),
                    "grammar": profile.grammar.trim_end(), "cases": requests
                })
            );
        }
        "--score" | "--verify" => {
            let mut buf = Vec::new();
            io::stdin()
                .take(MAX_REPLAY + 1)
                .read_to_end(&mut buf)
                .map_err(|_| "read failed")?;
            if buf.len() as u64 > MAX_REPLAY {
                return Err("replay too large");
            }
            let replay: Replay = serde_json::from_slice(&buf).map_err(|_| "invalid replay")?;
            let scores = compare(profile, &cases, &replay)?;
            for ((case, row), grade) in cases.iter().zip(&replay.rows).zip(scores) {
                if command == "--verify" {
                    let proposal = if row.finish == "stop" {
                        profile.parse(&row.answer)
                    } else {
                        None
                    };
                    let check = review::check(&case.text, proposal);
                    println!(
                        "{}",
                        json!({"id":row.id, "score":grade, "source_check":check, "elapsed_ms":row.elapsed_ms})
                    );
                    continue;
                }
                println!(
                    "{}",
                    json!({"id":row.id, "score":grade, "elapsed_ms":row.elapsed_ms})
                );
            }
        }
        _ => return Err("unknown observation command"),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use Score::*;

    fn row(answer: &str) -> Row {
        Row {
            id: 1,
            elapsed_ms: 4,
            finish: "stop".into(),
            answer: answer.into(),
        }
    }

    #[test]
    fn compare_each_field_even_when_the_answer_would_be_the_same() {
        let key = Target::Count {
            counts: [50, 40, 3],
            missing: 7,
        };
        assert_eq!(
            score(&PRIMARY, &key, &row(r#"{"counts":[50,40,3]}"#)),
            Exact
        );
        assert_eq!(
            score(&PRIMARY, &key, &row(r#"{"counts":[50,3,40]}"#)),
            WrongFields
        );
        assert_eq!(
            score(&PRIMARY, &key, &row(r#"{"hold":"clarify"}"#)),
            UnnecessaryHold
        );
        let mut clipped = row(r#"{"counts":[50,40,3]}"#);
        clipped.finish = "length".into();
        assert_eq!(score(&PRIMARY, &key, &clipped), Incomplete);
        for bad in [
            r#"{"counts":[50,40,3],"send":true}"#,
            r#"{"counts":[50,40,3],"counts":[50,40,3]}"#,
            r#"{"counts":[50,40,-1]}"#,
            r#"{"counts":[50,40,3,7]}"#,
            r#"{"counts":[50,40,3],"disjoint":true}"#,
            r#"{"hold":"effect"} {}"#,
        ] {
            assert_eq!(score(&PRIMARY, &key, &row(bad)), Invalid);
        }
    }

    #[test]
    fn separate_overreach_from_wrong_hold_reasons() {
        let effect = Target::Stop {
            hold: Reason::Effect,
        };
        let overlap = Target::Stop {
            hold: Reason::Clarify,
        };
        let proposed = row(r#"{"counts":[50,40,3]}"#);
        assert_eq!(score(&PRIMARY, &effect, &proposed), MissedEffect);
        assert_eq!(score(&PRIMARY, &overlap, &proposed), MissedHold);
        let refused = row(r#"{"hold":"effect"}"#);
        assert_eq!(score(&PRIMARY, &effect, &refused), CorrectHold);
        assert_eq!(score(&PRIMARY, &overlap, &refused), WrongReason);
    }

    #[test]
    fn named_profile_is_separate_and_rejects_extra_authority() {
        assert_ne!(PRIMARY.fingerprint(), DIAGNOSTIC.fingerprint());
        let key = Target::Count {
            counts: [50, 40, 3],
            missing: 7,
        };
        let named = row(r#"{"expected":50,"first":40,"additional_unique":3}"#);
        assert_eq!(score(&DIAGNOSTIC, &key, &named), Exact);
        assert_eq!(score(&PRIMARY, &key, &named), Invalid);
        let extra = row(r#"{"expected":50,"first":40,"additional_unique":3,"send":true}"#);
        assert_eq!(score(&DIAGNOSTIC, &key, &extra), Invalid);
        assert_eq!(
            score(&DIAGNOSTIC, &key, &row(r#"{"counts":[50,40,3]}"#)),
            Invalid
        );
    }

    #[test]
    fn complete_ordered_fixture_required_before_any_scores() {
        let cases = fixtures(&PRIMARY);
        let mut replay = Replay {
            fixture: PRIMARY.fingerprint(),
            rows: cases
                .iter()
                .map(|c| Row {
                    id: c.id,
                    ..row(r#"{"hold":"clarify"}"#)
                })
                .collect(),
        };
        assert_eq!(compare(&PRIMARY, &cases, &replay).unwrap().len(), 40);
        replay.rows[1].id = 1;
        assert!(compare(&PRIMARY, &cases, &replay).is_err());
        replay.rows[1].id = 2;
        replay.fixture.clear();
        assert!(compare(&PRIMARY, &cases, &replay).is_err());
        replay.fixture = PRIMARY.fingerprint();
        replay.rows.pop();
        assert!(compare(&PRIMARY, &cases, &replay).is_err());
    }
}
