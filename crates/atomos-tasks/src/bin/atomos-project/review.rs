//! A decision records owner intent about one stored document. It grants nothing.
use super::{check, read, space, Document, Locked, Result};
use atomos_memory::{Error, Fact, MemoryReader, MemoryStore, SqliteReader, Value as Stored};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

pub(super) const SUBJECT: &str = "spec-reviews";

// The draft preview digest omits source and format version. Never accept it here.
fn target(
    reader: &SqliteReader,
    generation: i64,
    revision: i64,
    document: &Document,
) -> Result<String> {
    let mut hash = Sha256::new();
    hash.update(b"atomos-project-review-v1\0");
    hash.update(crate::binding(reader.identity()).as_bytes());
    hash.update(generation.to_be_bytes());
    hash.update(revision.to_be_bytes());
    hash.update(document.encode()?.as_bytes());
    Ok(format!("{:x}", hash.finalize()))
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(in crate::selected) enum Decision {
    Approve,
    Reject,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub(in crate::selected) enum Request {
    Decide {
        key: String,
        revision: i64,
        generation: i64,
        target: String,
        decision: Decision,
        reason: String,
    },
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    version: u8,
    revision: i64,
    generation: i64,
    target: String,
    decision: Decision,
    reason: String,
}

impl Record {
    fn encode(&self) -> Result<String> {
        check(
            self.version == 1
                && self.revision > 0
                && self.generation >= self.revision
                && self.target.len() == 64
                && self.target.bytes().all(|b| b.is_ascii_hexdigit())
                && !self.reason.trim().is_empty()
                && self.reason.len() <= 160
                && !self.reason.chars().any(char::is_control),
        )?;
        let value = serde_json::to_string(self)?;
        check(value.len() <= atomos_spec::MAX_RECORD)?;
        Ok(value)
    }
}

#[derive(Serialize)]
struct Current {
    revision: i64,
    recorded_at: i64,
    draft_revision: i64,
    decision: Decision,
    reason: String,
}

struct State {
    latest: Option<i64>,
    current: Option<Current>,
}

// Keep the old record as history after edits. Never project it onto another revision.
fn state(reader: &SqliteReader, basis: &Fact, doc: &Document) -> Result<State> {
    let Some(fact) = reader.recall(SUBJECT, &basis.predicate)? else {
        return Ok(State {
            latest: None,
            current: None,
        });
    };
    let Stored::Text(text) = &fact.value else {
        return Err("type".into());
    };
    let record: Record = serde_json::from_str(text)?;
    check(record.encode()? == *text && record.generation.checked_add(1) == Some(fact.revision))?;
    let current = if record.revision == basis.revision {
        check(record.target == target(reader, record.generation, basis.revision, doc)?)?;
        Some(Current {
            revision: fact.revision,
            recorded_at: fact.recorded_at,
            draft_revision: basis.revision,
            decision: record.decision,
            reason: record.reason,
        })
    } else {
        check(fact.revision < basis.revision)?;
        None
    };
    Ok(State {
        latest: Some(fact.revision),
        current,
    })
}

// Never project a reason, review token or private source into the handoff.
pub(super) fn summary(
    reader: &SqliteReader,
    basis: &Fact,
    doc: &Document,
    since: i64,
) -> Result<(&'static str, bool)> {
    let review = state(reader, basis, doc)?;
    let Some(current) = review.current else {
        return Ok(("pending", false));
    };
    let label = match current.decision {
        Decision::Approve => "approved",
        Decision::Reject => "rejected",
    };
    Ok((label, current.revision > since))
}

pub(super) fn validate(reader: &SqliteReader, generation: i64) -> Result<()> {
    match reader.field_index(SUBJECT) {
        Err(Error::Missing) => Ok(()),
        result => {
            let (seq, keys) = result?;
            check(seq == generation)?;
            for (key, revision) in keys {
                let (basis, doc) = super::read_any(reader, &key)?;
                check(state(reader, &basis, &doc)?.latest == Some(revision))?;
            }
            Ok(())
        }
    }
}

pub(super) fn show(reader: &SqliteReader, generation: i64, key: &str) -> Result<Value> {
    let (basis, doc) = read(reader, key)?;
    let review = state(reader, &basis, &doc)?.current;
    let token = if review.is_none() {
        Some(target(reader, generation, basis.revision, &doc)?)
    } else {
        None
    };
    Ok(
        json!({"document":doc,"generation":generation,"revision":basis.revision,
        "review":review,"target":token,"execution_authorized":false}),
    )
}

pub(in crate::selected) fn record(
    locked: &Locked,
    reader: SqliteReader,
    generation: i64,
    request: Request,
) -> Result<Value> {
    let Request::Decide {
        key,
        revision,
        generation: after,
        target: expected,
        decision,
        reason,
    } = request;
    let (basis, doc) = read(&reader, &key)?;
    check(
        after == generation
            && basis.revision == revision
            && expected == target(&reader, generation, revision, &doc)?,
    )?;
    let previous = state(&reader, &basis, &doc)?;
    check(previous.current.is_none())?;
    let record = Record {
        version: 1,
        revision,
        generation,
        target: expected,
        decision,
        reason,
    };
    let value = Stored::Text(record.encode()?);
    let create = match reader.field_index(SUBJECT) {
        Err(Error::Missing) => true,
        result => {
            let (seq, items) = result?;
            check(seq == generation && (previous.latest.is_some() || items.len() < 32))?;
            false
        }
    };
    drop(reader);
    space(&locked.path)?;
    let mut graph = locked.writer()?;
    if create {
        graph.add_entity(SUBJECT, SUBJECT, "project")?;
    }
    let saved = graph.record_against(SUBJECT, previous.latest, after, &basis, value)?;
    Ok(
        json!({"key":key,"revision":saved.revision,"draft_revision":revision,"decision":record.decision,
        "recorded_at":saved.recorded_at,"execution_authorized":false}),
    )
}
