//! One explicitly saved project assessment. The original receipt is never edited.
use super::{check, identity, Command, Handle, Response, Result, State, GOAL};
use atomos_memory::{Fact, MemoryStore, SqliteMemory, Value as Stored};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;

const SUBJECT: &str = "sample";
const PREDICATE: &str = "assessment";

pub(super) fn initialize(owner: &str) -> Result<()> {
    let mut graph = atomos_memory::init(Path::new("memory"), owner, "Sample project")?;
    graph.add_entity(SUBJECT, "Sample export", "report")?;
    Ok(())
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    Remember {
        scope: String,
        key: String,
        generation: i64,
    },
    Recall {
        scope: String,
    },
    Correct {
        scope: String,
        revision: i64,
        assessment: Assessment,
    },
    Forget {
        scope: String,
        revision: i64,
    },
}

#[derive(Clone, Copy, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Assessment {
    Failed,
    UnderReview,
    Resolved,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Record {
    project: String,
    task: i64,
    completed_ms: i64,
    verified_ms: i64,
    binding: String,
    assessment: Assessment,
}

impl Record {
    fn encode(&self) -> Result<Stored> {
        Ok(Stored::Text(serde_json::to_string(self)?))
    }

    fn verified(h: &Handle, scope: &str, task: i64) -> Result<Self> {
        let Ok(Response::ReportProof {
            binding,
            completed_ms,
            checked_ms,
        }) = h.request(Command::ReportProof(task))
        else {
            return Err("unverified source".into());
        };
        Ok(Self {
            project: scope.into(),
            task,
            completed_ms,
            verified_ms: checked_ms,
            binding,
            assessment: Assessment::Failed,
        })
    }

    fn decode(fact: &Fact) -> Result<Self> {
        let Stored::Text(body) = &fact.value else {
            return Err("invalid fact".into());
        };
        Ok(serde_json::from_str(body)?)
    }

    fn load(h: &Handle, scope: &str, fact: &Fact) -> Result<Self> {
        let stored = Self::decode(fact)?;
        stored.validate(h, scope, fact)?;
        Ok(stored)
    }

    fn validate(&self, h: &Handle, scope: &str, fact: &Fact) -> Result<()> {
        let stored = self;
        check(stored.project == scope && stored.task > 0)?;
        let fresh = Self::verified(h, scope, stored.task)?;
        check(
            stored.binding == fresh.binding
                && stored.completed_ms == fresh.completed_ms
                && stored.completed_ms <= stored.verified_ms
                && stored.verified_ms <= fresh.verified_ms
                && (fact.supersedes.is_some() || stored.assessment == Assessment::Failed),
        )
    }

    fn summary(&self, fact: &Fact) -> Value {
        let basis = if fact.supersedes.is_some() {
            "owner_correction"
        } else {
            "verified_report"
        };
        json!({
            "state":"remembered", "revision":fact.revision, "assessment":self.assessment,
            "basis":basis, "recorded_at_s":fact.recorded_at,
            "source":{"id":fact.source_id, "task_id":self.task,
                "completed_at_ms":self.completed_ms, "verified_at_ms":self.verified_ms,
                "report_status":"Failed"},
            "model_calls":0
        })
    }
}

// An explicitly requested correction is relevant only to its own verified task.
pub(super) fn correction(h: &Handle, scope: &str, task: i64) -> Result<Option<&'static str>> {
    let graph = atomos_memory::open(Path::new("memory"), &identity()?)?;
    let Some(fact) = graph.recall(SUBJECT, PREDICATE)? else {
        return Ok(None);
    };
    let record = Record::decode(&fact)?;
    if record.task != task {
        return Ok(None);
    }
    record.validate(h, scope, &fact)?;
    Ok(fact.supersedes.map(|_| match record.assessment {
        Assessment::Failed => "failed",
        Assessment::UnderReview => "under_review",
        Assessment::Resolved => "resolved",
    }))
}

fn empty(graph: &SqliteMemory) -> Result<Value> {
    Ok(json!({"state":"empty","generation":graph.generation()?}))
}

pub(super) fn query(h: &Handle, scope: &str, data: &[u8]) -> Result<Value> {
    let request: Request = serde_json::from_slice(data)?;
    let requested = match &request {
        Request::Remember { scope, .. }
        | Request::Recall { scope }
        | Request::Correct { scope, .. }
        | Request::Forget { scope, .. } => scope,
    };
    let owner = identity()?;
    check(requested == scope && h.matches_local_owner(&owner))?;
    // One dedicated graph per project. A missing graph never triggers implicit setup.
    let mut graph = atomos_memory::open(Path::new("memory"), &owner)?;
    match request {
        Request::Remember {
            key, generation, ..
        } => {
            let key = super::sample_key(&key)?;
            let Ok(Response::Task(t)) = h.request(Command::ReportByKey { key }) else {
                return Err("missing task".into());
            };
            check(t.goal == GOAL && t.state == State::Completed)?;
            let record = Record::verified(h, scope, t.id)?;
            let saved = graph.remember_after(SUBJECT, PREDICATE, generation, record.encode()?)?;
            Ok(record.summary(&saved))
        }
        Request::Recall { .. } => match graph.recall(SUBJECT, PREDICATE)? {
            None => empty(&graph),
            Some(fact) => Ok(Record::load(h, scope, &fact)?.summary(&fact)),
        },
        Request::Correct {
            revision,
            assessment,
            ..
        } => {
            let fact = graph.recall(SUBJECT, PREDICATE)?.ok_or("missing fact")?;
            check(fact.revision == revision)?;
            let mut record = Record::load(h, scope, &fact)?;
            check(record.assessment != assessment)?;
            record.assessment = assessment;
            let saved = graph.correct(SUBJECT, PREDICATE, revision, record.encode()?)?;
            Ok(record.summary(&saved))
        }
        Request::Forget { revision, .. } => {
            // A lost or damaged receipt must not prevent an owner from deleting a fact.
            graph.forget_revision(SUBJECT, PREDICATE, revision)?;
            empty(&graph)
        }
    }
}
