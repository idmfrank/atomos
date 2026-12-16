//! One owner-reviewed, local presentation improvement. No dispatch or policy changes.
use super::{
    check, digest, identity, sample_key, saved_report, task, Command, Handle, ReportProcedure,
    Response, Result, State, GOAL,
};
use atomos_memory::{Fact, MemoryStore, SqliteMemory, Value as Stored};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;

const SUBJECT: &str = "sample";
const FIELD: &str = "report_improvement";
const RULE: &str = "missing_records_v1";

// Frozen independent examples. The motivating receipt is excluded.
const CASES: &[(&str, &str, Option<u64>)] = &[
    ("Failed", "Expected 43 records, received 18.", Some(25)),
    ("Failed", "Expected 1 records, received 0.", Some(1)),
    ("Failed", "Expected 725 records, received 724.", Some(1)),
    (
        "Failed",
        "Expected 80000 records, received 30.",
        Some(79970),
    ),
    ("Failed", "Expected 7 records, received 7.", None),
    ("Failed", "Expected 5 records, received 8.", None),
    ("Passed", "Expected 10 records, received 4.", None),
    ("Failed", "Expected 0 records, received 0.", None),
    ("Failed", "Expected 09 records, received 1.", None),
    ("Failed", "Expected 9 records, received -1.", None),
    ("Failed", "Expected 10 records, received 4. retry", None),
    (
        "Failed",
        "Expected 18446744073709551616 records, received 1.",
        None,
    ),
];

fn count(s: &str) -> Option<u64> {
    let n = s.parse::<u64>().ok()?;
    (n.to_string() == s).then_some(n)
}

fn shortfall(status: &str, evidence: &str) -> Option<u64> {
    if status != "Failed" {
        return None;
    }
    let (expected, received) = evidence
        .strip_prefix("Expected ")?
        .strip_suffix('.')?
        .split_once(" records, received ")?;
    count(expected)?
        .checked_sub(count(received)?)
        .filter(|n| *n > 0)
}

// This is also the baseline projection used by the existing result operation.
pub(super) fn report(status: &str, evidence: &str, enabled: bool) -> Value {
    let mut out = json!({"status":status,"evidence":evidence});
    if enabled {
        if let Some(n) = shortfall(status, evidence) {
            out["missing_records"] = json!(n);
        }
    }
    out
}

fn enhance(base: &Value) -> Result<Value> {
    let candidate = report(
        base["status"].as_str().ok_or("status")?,
        base["evidence"].as_str().ok_or("evidence")?,
        true,
    );
    check(candidate.get("missing_records").is_some() && candidate != *base)?;
    Ok(candidate)
}

fn evaluate() -> Result<Value> {
    let mut before = 0;
    let mut after = 0;
    for &(status, evidence, expected) in CASES {
        let baseline = report(status, evidence, false);
        let candidate = report(status, evidence, true);
        let mut wanted = json!({"status":status,"evidence":evidence});
        check(baseline == wanted)?;
        if let Some(n) = expected {
            wanted["missing_records"] = json!(n);
        }
        before += usize::from(baseline == wanted);
        after += usize::from(candidate == wanted);
    }
    check(after == CASES.len() && after > before)?;
    Ok(
        json!({"metric":"exact_report_with_shortfall_when_applicable","cases":CASES.len(),
        "baseline":before,"candidate":after}),
    )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Query {
    op: String,
    scope: String,
    action: Action,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Action {
    Review {},
    Propose {
        key: String,
        generation: i64,
    },
    Approve {
        revision: i64,
        review_digest: String,
    },
    Reject {
        revision: i64,
    },
    Rollback {
        revision: i64,
    },
    Forget {
        revision: i64,
    },
    Summary {
        key: String,
    },
}

#[derive(Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Stage {
    Pending,
    Active,
    Rejected,
    RolledBack,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Proposal {
    scope: String,
    task: i64,
    proof: String,
    completed_ms: i64,
    checked_ms: i64,
    version: String,
    state: Stage,
}

fn version() -> String {
    // Pin the implementation and holdouts, including changes within a named rule.
    digest(include_bytes!("learning.rs"))
}

fn verified(h: &Handle, scope: &str, id: i64) -> Result<(Proposal, Value)> {
    let t = task(h, Command::Status(id))?;
    check(
        t.id == id
            && t.goal == GOAL
            && t.state == State::Completed
            && t.report.as_ref().and_then(|a| a.procedure.as_ref())
                == Some(&ReportProcedure::reviewed()),
    )?;
    let Ok(Response::ReportProof {
        binding,
        completed_ms,
        checked_ms,
    }) = h.request(Command::ReportProof(id))
    else {
        return Err("unverified procedure".into());
    };
    Ok((
        Proposal {
            scope: scope.into(),
            task: id,
            proof: binding,
            completed_ms,
            checked_ms,
            version: version(),
            state: Stage::Pending,
        },
        saved_report(h, &t)?,
    ))
}

fn result(h: &Handle, scope: &str, key: &str) -> Result<(Proposal, Value)> {
    let t = task(
        h,
        Command::ReportByKey {
            key: sample_key(key)?,
        },
    )?;
    verified(h, scope, t.id)
}

impl Proposal {
    fn encode(&self) -> Result<Stored> {
        Ok(Stored::Text(serde_json::to_string(self)?))
    }
    fn decode(fact: &Fact) -> Result<Self> {
        let Stored::Text(s) = &fact.value else {
            return Err("type".into());
        };
        Ok(serde_json::from_str(s)?)
    }
    fn validate(&self, h: &Handle, scope: &str, fact: &Fact) -> Result<(Value, Value)> {
        check(self.scope == scope && self.version == version() && self.task > 0)?;
        check((self.state == Stage::Pending) == fact.supersedes.is_none())?;
        let (fresh, base) = verified(h, scope, self.task)?;
        check(
            self.proof == fresh.proof
                && self.completed_ms == fresh.completed_ms
                && self.completed_ms <= self.checked_ms
                && self.checked_ms <= fresh.checked_ms,
        )?;
        Ok((evaluate()?, base))
    }
    fn review(&self, h: &Handle, scope: &str, fact: &Fact) -> Result<Value> {
        let (score, base) = self.validate(h, scope, fact)?;
        let candidate = enhance(&base)?;
        let mut view = json!({"state":self.state,"revision":fact.revision,"rule":RULE,
            "effect":"Add missing_records only to local procedure summaries.",
            "source":{"task":self.task,"completed_ms":self.completed_ms,"verified_ms":self.checked_ms},
            "baseline":base,"candidate":candidate,"evaluation":score,"model_calls":0});
        if self.state == Stage::Pending {
            view["review_digest"] = json!(digest(serde_json::to_vec(&(self, &view))?.as_slice()));
        }
        Ok(view)
    }
}

fn empty(graph: &SqliteMemory) -> Result<Value> {
    Ok(json!({"state":"empty","generation":graph.generation()?}))
}

fn receipt(state: Stage, revision: i64) -> Value {
    json!({"state":state,"revision":revision})
}

pub(super) fn query(h: &Handle, scope: &str, q: Query) -> Result<Value> {
    use Action::*;
    let owner = identity()?;
    check(q.op == "learning" && q.scope == scope && h.matches_local_owner(&owner))?;
    let mut graph = atomos_memory::open(Path::new("memory"), &owner)?;
    let current = graph.recall(SUBJECT, FIELD)?;
    match q.action {
        Review {} => {
            let Some(fact) = current else {
                return empty(&graph);
            };
            // Missing evidence must not prevent inspection of the revision for removal.
            Ok(Proposal::decode(&fact)
                .and_then(|p| p.review(h, scope, &fact))
                .unwrap_or_else(|_| json!({"state":"blocked","revision":fact.revision})))
        }
        Propose { key, generation } => {
            check(current.is_none() && graph.generation()? == generation)?;
            let (proposal, base) = result(h, scope, &key)?;
            let candidate = enhance(&base)?;
            evaluate()?;
            let fact = graph.remember_after(SUBJECT, FIELD, generation, proposal.encode()?)?;
            Ok(
                json!({"state":"pending","revision":fact.revision,"baseline":base,"candidate":candidate}),
            )
        }
        Summary { key } => {
            let (target, base) = result(h, scope, &key)?;
            let mut output = base;
            let mut applied = false;
            if let Some(fact) = current {
                let proposal = Proposal::decode(&fact)?;
                if proposal.state == Stage::Active {
                    proposal.validate(h, scope, &fact)?;
                    output = enhance(&output)?;
                    applied = true;
                }
            }
            Ok(json!({"task":target.task,"report":output,"applied":applied,"model_calls":0}))
        }
        Forget { revision } => {
            graph.forget_revision(SUBJECT, FIELD, revision)?;
            empty(&graph)
        }
        action => {
            let fact = current.ok_or("missing")?;
            let mut proposal = Proposal::decode(&fact)?;
            let (revision, state) = match action {
                Approve {
                    revision,
                    review_digest,
                } if proposal.state == Stage::Pending => {
                    let review = proposal.review(h, scope, &fact)?;
                    check(review["review_digest"].as_str() == Some(review_digest.as_str()))?;
                    (revision, Stage::Active)
                }
                Reject { revision } if proposal.state == Stage::Pending => {
                    (revision, Stage::Rejected)
                }
                Rollback { revision } if proposal.state == Stage::Active => {
                    (revision, Stage::RolledBack)
                }
                _ => return Err("transition".into()),
            };
            check(fact.revision == revision)?;
            proposal.state = state;
            let saved = graph.correct(SUBJECT, FIELD, revision, proposal.encode()?)?;
            Ok(receipt(proposal.state, saved.revision))
        }
    }
}
