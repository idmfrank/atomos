//! A saved selection contains revision numbers only. Resolve against current fields
//! under the project command lock. Never reuse a cached briefing or look up history.
use super::{binding, check, read, receipt, space, Kind, Record, Result, State};
use atomos_memory::{Error, MemoryReader, MemoryStore, SqliteReader, Value as Stored};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;

const SUBJECT: &str = "handoff";
const KEY: &str = "selection";

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Selection {
    decisions: Vec<i64>,
    work: Vec<i64>,
    next: Option<i64>,
}

impl Selection {
    fn validate(&self) -> Result<()> {
        let mut seen = std::collections::BTreeSet::new();
        check((1..=6).contains(&(self.decisions.len() + self.work.len())))?;
        for &rev in self.decisions.iter().chain(&self.work) {
            check(rev > 0 && seen.insert(rev))?;
        }
        match self.next {
            Some(rev) => check(self.work.contains(&rev)),
            None => check(self.work.is_empty()),
        }
    }
}

fn resolve(
    reader: &SqliteReader,
    kind: Kind,
    revisions: &[i64],
    generation: i64,
) -> Result<Vec<Value>> {
    if revisions.is_empty() {
        return Ok(Vec::new());
    }
    let (seq, fields) = reader.field_index(kind.subject())?;
    check(seq == generation)?;
    let mut rows = Vec::new();
    for rev in revisions {
        // A corrected, closed, reopened or forgotten field loses its selected revision.
        let Some((key, _)) = fields.iter().find(|(_, id)| id == rev) else {
            continue;
        };
        let (fact, record) = read(reader, kind, key)?;
        check(fact.revision == *rev)?;
        if matches!(
            record,
            Record::Work {
                state: State::Closed,
                ..
            }
        ) {
            continue;
        }
        let mut item = receipt(&fact);
        item["record"] = serde_json::to_value(record)?;
        rows.push(item);
    }
    Ok(rows)
}

fn render(
    reader: &SqliteReader,
    selection: &Selection,
    generation: i64,
    revision: i64,
) -> Result<Value> {
    selection.validate()?;
    let decisions = resolve(reader, Kind::Decision, &selection.decisions, generation)?;
    let open = resolve(reader, Kind::Work, &selection.work, generation)?;
    let omitted = selection.decisions.len() + selection.work.len() - decisions.len() - open.len();
    let next = if omitted == 0 { selection.next } else { None };
    Ok(json!({
        "status": if omitted==0 {"current"} else {"stale"},
        "revision":revision, "sources_verified":false,
        "decisions":decisions, "open":open, "next":next, "omitted":omitted
    }))
}

pub(super) fn show(reader: &SqliteReader, generation: i64) -> Result<Value> {
    let Some(saved) = reader.recall(SUBJECT, KEY)? else {
        return Ok(json!({"status":"unset"}));
    };
    let Stored::Text(text) = saved.value else {
        return Err("type".into());
    };
    check(text.len() <= 1024)?;
    render(
        reader,
        &serde_json::from_str(&text)?,
        generation,
        saved.revision,
    )
}

pub(super) enum Update {
    Save {
        after: i64,
        revision: Option<i64>,
        selection: Selection,
    },
    Clear {
        revision: i64,
    },
}

pub(super) fn update(
    reader: SqliteReader,
    path: &Path,
    owner: &str,
    scope: &str,
    generation: i64,
    update: Update,
) -> Result<Value> {
    let current = reader.recall(SUBJECT, KEY)?.map(|f| f.revision);
    let value = match update {
        Update::Clear { revision } => {
            check(current == Some(revision))?;
            None
        }
        Update::Save {
            after,
            revision,
            selection,
        } => {
            check(after == generation && current == revision)?;
            // Admit only a fully renderable selection. Reserve the longest revision
            // and the final newline before committing anything.
            let preview = render(&reader, &selection, generation, i64::MAX)?;
            check(
                preview["omitted"] == 0
                    && serde_json::to_vec(&preview)?.len() < super::super::LIMIT,
            )?;
            space(path)?;
            Some(Stored::Text(serde_json::to_string(&selection)?))
        }
    };
    let missing = match reader.field_index(SUBJECT) {
        Ok(_) => false,
        Err(Error::Missing) => true,
        Err(e) => return Err(e.into()),
    };
    drop(reader);
    let mut graph = atomos_memory::open(path, owner)?;
    check(binding(graph.identity()) == scope)?;
    match (current, value) {
        (Some(rev), None) => {
            let removed = graph.forget_revision(SUBJECT, KEY, rev)?;
            Ok(json!({"removed_revisions":removed}))
        }
        (Some(rev), Some(value)) => Ok(receipt(&graph.correct(SUBJECT, KEY, rev, value)?)),
        (None, Some(value)) => {
            if missing {
                graph.add_entity(SUBJECT, SUBJECT, "project")?;
            }
            Ok(receipt(
                &graph.remember_after(SUBJECT, KEY, generation, value)?,
            ))
        }
        (None, None) => Err("missing".into()),
    }
}
