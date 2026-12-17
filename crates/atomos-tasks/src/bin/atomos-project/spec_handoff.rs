//! Independent selection for one private project. Keep only numeric references.
//! The trusted client supplies a fresh disclosure ceiling for each invocation.
use super::{check, read, review, space, Locked, Result};
use crate::{records, LIMIT};
use atomos_memory::{Error, MemoryReader, MemoryStore, SqliteReader, Value as Stored};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

const SUBJECT: &str = "spec-handoff";
const KEY: &str = "selection";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Selection {
    specifications: Vec<i64>,
    work: Vec<i64>,
}

fn distinct(ids: impl Iterator<Item = i64>, ceiling: i64) -> Result<BTreeSet<i64>> {
    let mut seen = BTreeSet::new();
    for id in ids {
        check(id > 0 && id <= ceiling && seen.insert(id))?;
    }
    Ok(seen)
}

impl Selection {
    fn check(&self, ceiling: i64) -> Result<()> {
        check(
            (1..=4).contains(&self.specifications.len())
                && self.work.len() <= 4
                && self.specifications.len() + self.work.len() <= 6,
        )?;
        distinct(
            self.specifications.iter().chain(&self.work).copied(),
            ceiling,
        )?;
        Ok(())
    }
}

fn load(reader: &SqliteReader, generation: i64) -> Result<Option<(i64, Selection)>> {
    let Some(fact) = reader.recall(SUBJECT, KEY)? else {
        return Ok(None);
    };
    check(fact.revision > 0 && fact.revision <= generation)?;
    let Stored::Text(text) = fact.value else {
        return Err("type".into());
    };
    check(text.len() <= 1024)?;
    let selection: Selection = serde_json::from_str(&text)?;
    selection.check(fact.revision - 1)?;
    check(serde_json::to_string(&selection)? == text)?;
    Ok(Some((fact.revision, selection)))
}

pub(super) fn validate(reader: &SqliteReader, generation: i64) -> Result<()> {
    load(reader, generation)?;
    Ok(())
}

// Metadata for a fresh client. No selected IDs or record data are returned.
pub(super) fn status(reader: &SqliteReader, generation: i64) -> Result<Value> {
    let revision = load(reader, generation)?.map(|(revision, _)| revision);
    Ok(json!({"revision":revision,"generation":generation,
        "status":if revision.is_some() {"selected"} else {"unset"}}))
}

fn keys(reader: &SqliteReader, subject: &str, generation: i64) -> Result<BTreeMap<i64, String>> {
    match reader.field_index(subject) {
        Err(Error::Missing) => Ok(BTreeMap::new()),
        value => {
            let (seq, items) = value?;
            check(seq == generation)?;
            Ok(items.into_iter().map(|(key, id)| (id, key)).collect())
        }
    }
}

fn render(
    reader: &SqliteReader,
    generation: i64,
    revision: i64,
    selection: &Selection,
    allowed: &BTreeSet<i64>,
) -> Result<Value> {
    // Count withheld entries before looking at their freshness. A restricted
    // caller cannot distinguish an edit or deletion of a hidden record.
    let specs = keys(reader, super::SUBJECT, generation)?;
    let mut drafts = Vec::new();
    let mut open = Vec::new();
    let mut stale = 0;
    let mut withheld = 0;
    for &id in &selection.specifications {
        if !allowed.contains(&id) {
            withheld += 1;
            continue;
        }
        let Some(key) = specs.get(&id) else {
            stale += 1;
            continue;
        };
        let (basis, doc) = read(reader, key)?;
        check(basis.revision == id)?;
        let (decision, changed) = review::summary(reader, &basis, &doc, revision)?;
        drafts.push(
            json!({"key":key,"revision":id,"requirement":doc.draft.requirement(),
            "decision":decision,"decision_changed":changed}),
        );
    }
    if !selection.work.is_empty() {
        let work = keys(reader, records::Kind::Work.subject(), generation)?;
        for &id in &selection.work {
            if !allowed.contains(&id) {
                withheld += 1;
                continue;
            }
            let Some(key) = work.get(&id) else {
                stale += 1;
                continue;
            };
            if let Some(description) = records::open_description(reader, key, id)? {
                open.push(json!({"key":key,"revision":id,"description":description}));
            } else {
                stale += 1;
            }
        }
    }
    Ok(
        json!({"revision":revision,"status":if stale>0 {"stale"} else if withheld>0 {"partial"} else {"current"},
        "specifications":drafts,"open":open,"stale":stale,"withheld":withheld,
        "sources_verified":false,"execution_authorized":false}),
    )
}

pub(super) fn show(
    reader: &SqliteReader,
    generation: i64,
    revision: i64,
    disclose: &[i64],
) -> Result<Value> {
    let (current, selection) = load(reader, generation)?.ok_or("missing")?;
    check(current == revision && disclose.len() <= 64)?;
    let allowed = distinct(disclose.iter().copied(), generation)?;
    render(reader, generation, current, &selection, &allowed)
}

pub(super) fn save(
    locked: &Locked,
    reader: SqliteReader,
    generation: i64,
    revision: Option<i64>,
    specifications: Vec<i64>,
    work: Vec<i64>,
) -> Result<Value> {
    let current = load(&reader, generation)?.map(|(id, _)| id);
    check(current == revision)?;
    let selection = Selection {
        specifications,
        work,
    };
    selection.check(generation)?;
    let all = selection
        .specifications
        .iter()
        .chain(&selection.work)
        .copied()
        .collect();
    // Longest revision, decision label and boolean, plus final LF, before commit.
    let mut preview = render(&reader, generation, i64::MAX, &selection, &all)?;
    check(preview["status"] == "current")?;
    for item in preview["specifications"].as_array_mut().ok_or("summary")? {
        item["decision"] = json!("approved");
    }
    check(serde_json::to_vec(&preview)?.len() < LIMIT)?;
    let value = Stored::Text(serde_json::to_string(&selection)?);
    let missing = match reader.field_index(SUBJECT) {
        Err(Error::Missing) => true,
        result => {
            check(result?.0 == generation)?;
            false
        }
    };
    drop(reader);
    space(&locked.path)?;
    let mut graph = locked.writer()?;
    if missing {
        graph.add_entity(SUBJECT, SUBJECT, "project")?;
    }
    let saved = match revision {
        None => graph.remember_after(SUBJECT, KEY, generation, value)?,
        Some(id) => graph.correct_after(SUBJECT, KEY, generation, id, value)?,
    };
    Ok(json!({"revision":saved.revision}))
}

pub(super) fn clear(
    locked: &Locked,
    reader: SqliteReader,
    generation: i64,
    revision: i64,
) -> Result<Value> {
    check(load(&reader, generation)?.map(|(id, _)| id) == Some(revision))?;
    drop(reader);
    let removed = locked
        .writer()?
        .forget_after(SUBJECT, KEY, generation, revision)?;
    Ok(json!({"removed_revisions":removed}))
}
