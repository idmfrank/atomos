//! Explicit project relationships. Never follow a key into another revision.
use super::{check, read, revision_keys, space, Locked, Result};
use crate::records;
use atomos_memory::{Error, MemoryReader, MemoryStore, SqliteReader, Value as Stored};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

const SUBJECT: &str = "spec-work-links";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::selected) struct Endpoint {
    scope: String,
    key: String,
    revision: i64,
}

#[derive(Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Pair {
    work: i64,
    specification: i64,
}

impl Pair {
    fn predicate(&self) -> String {
        format!("work-{}-spec-{}", self.work, self.specification)
    }
}

// An absent subject and an interrupted first insert are both valid.
// Numeric references may outlive forgotten endpoints. Never copy their keys.
fn load(reader: &SqliteReader, generation: i64) -> Result<Option<BTreeMap<i64, Pair>>> {
    let (seq, fields) = match reader.field_index(SUBJECT) {
        Err(Error::Missing) => return Ok(None),
        other => other?,
    };
    check(seq == generation && fields.len() <= 32)?;
    let mut links = BTreeMap::new();
    for (predicate, revision) in fields {
        let fact = reader.recall(SUBJECT, &predicate)?.ok_or("missing")?;
        check(fact.revision == revision && revision <= generation && fact.supersedes.is_none())?;
        let Stored::Text(text) = fact.value else {
            return Err("type".into());
        };
        let pair: Pair = serde_json::from_str(&text)?;
        check(
            pair.work != pair.specification
                && (1..revision).contains(&pair.work)
                && (1..revision).contains(&pair.specification)
                && pair.predicate() == predicate
                && serde_json::to_string(&pair)? == text,
        )?;
        links.insert(revision, pair);
    }
    Ok(Some(links))
}

pub(super) fn validate(reader: &SqliteReader, generation: i64) -> Result<()> {
    load(reader, generation)?;
    Ok(())
}

pub(super) fn list(reader: &SqliteReader, generation: i64) -> Result<Value> {
    let links = load(reader, generation)?.unwrap_or_default();
    let work = revision_keys(reader, records::Kind::Work.subject(), generation)?;
    let specs = revision_keys(reader, super::SUBJECT, generation)?;
    let mut current = Vec::new();
    let mut stale = Vec::new();
    for (revision, pair) in links {
        if let (Some(w), Some(s)) = (work.get(&pair.work), specs.get(&pair.specification)) {
            check(read(reader, s)?.0.revision == pair.specification)?;
            if records::open_description(reader, w, pair.work)?.is_some() {
                current.push(json!({"revision":revision,"work":pair.work,"specification":pair.specification}));
                continue;
            }
        }
        stale.push(revision);
    }
    Ok(json!({"generation":generation,"current":current,"stale":stale}))
}

pub(super) fn create(
    locked: &Locked,
    reader: SqliteReader,
    generation: i64,
    work: Endpoint,
    specification: Endpoint,
) -> Result<Value> {
    check(work.scope == locked.selection.scope && specification.scope == locked.selection.scope)?;
    check(records::open_description(&reader, &work.key, work.revision)?.is_some())?;
    check(read(&reader, &specification.key)?.0.revision == specification.revision)?;
    let pair = Pair {
        work: work.revision,
        specification: specification.revision,
    };
    let links = load(&reader, generation)?;
    if let Some(existing) = &links {
        check(existing.len() < 32 && !existing.values().any(|p| *p == pair))?;
    }
    drop(reader);
    space(&locked.path)?;
    let mut graph = locked.writer()?;
    if links.is_none() {
        graph.add_entity(SUBJECT, SUBJECT, "project")?;
    }
    let value = Stored::Text(serde_json::to_string(&pair)?);
    let fact = graph.remember_after(SUBJECT, &pair.predicate(), generation, value)?;
    Ok(json!({"revision":fact.revision}))
}

pub(super) fn remove(
    locked: &Locked,
    reader: SqliteReader,
    generation: i64,
    revision: i64,
) -> Result<Value> {
    let pair = load(&reader, generation)?
        .and_then(|mut links| links.remove(&revision))
        .ok_or("missing")?;
    drop(reader);
    let removed =
        locked
            .writer()?
            .forget_after(SUBJECT, &pair.predicate(), generation, revision)?;
    Ok(json!({"removed_revisions":removed}))
}
