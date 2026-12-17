//! Private drafts and explicit owner decisions. No dispatch or transcript ingestion.
#[path = "conversation.rs"]
mod conversation;
#[path = "evidence.rs"]
pub(super) mod evidence;
#[path = "spec_handoff.rs"]
mod handoff;
#[path = "interchange.rs"]
pub(super) mod interchange;
#[path = "work_links.rs"]
mod links;
#[path = "review.rs"]
mod review;
use super::{check, space, Locked, Result};
use crate::receipt;
use atomos_memory::{Error, Fact, MemoryReader, MemoryStore, SqliteReader, Value as Stored};
use atomos_spec::{Draft, MAX_RECORD};
pub(super) use review::record;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

const SUBJECT: &str = "specifications";

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Action {
    Status {},
    List {},
    Archived {},
    Archive {
        generation: i64,
        key: String,
        revision: i64,
    },
    Reactivate {
        generation: i64,
        key: String,
        revision: i64,
    },
    ExportSpec {
        key: String,
        revision: i64,
        profile: atomos_spec::interchange::Profile,
    },
    PreviewImport {
        input: Box<interchange::Input>,
    },
    EvidenceLinks {},
    UnlinkEvidence {
        generation: i64,
        revision: i64,
    },
    WorkLinks {},
    LinkWork {
        generation: i64,
        work: links::Endpoint,
        specification: links::Endpoint,
    },
    UnlinkWork {
        generation: i64,
        revision: i64,
    },
    SpecHandoffStatus {},
    SpecHandoff {
        revision: i64,
        disclose: Vec<i64>,
    },
    SaveSpecHandoff {
        generation: i64,
        revision: Option<i64>,
        specifications: Vec<i64>,
        work: Vec<i64>,
    },
    ClearSpecHandoff {
        generation: i64,
        revision: i64,
    },
    Propose {
        intent: Box<conversation::Intent>,
    },
    Review {
        key: String,
    },
    Get {
        key: String,
    },
    Save {
        generation: i64,
        revision: Option<i64>,
        source: String,
        draft: Draft,
    },
    Forget {
        generation: i64,
        revision: i64,
        key: String,
    },
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    version: u8,
    source: String,
    draft: Draft,
}

// Same fields and size budget. An earlier reader rejects an archived
// document instead of treating it as active.
const ACTIVE: u8 = 1;
const ARCHIVED: u8 = 2;

impl Document {
    fn encode(&self) -> Result<String> {
        check(
            matches!(self.version, ACTIVE | ARCHIVED)
                && !self.source.trim().is_empty()
                && self.source.len() <= 80
                && !self.source.chars().any(char::is_control),
        )?;
        let text = serde_json::to_string(self)?;
        check(text.len() <= MAX_RECORD)?;
        Ok(text)
    }
}

fn decode(fact: &Fact, key: &str) -> Result<Document> {
    let Stored::Text(text) = &fact.value else {
        return Err("type".into());
    };
    let document: Document = serde_json::from_str(text)?;
    check(document.draft.key() == key && document.encode()? == *text)?;
    Ok(document)
}

fn read_any(reader: &SqliteReader, key: &str) -> Result<(Fact, Document)> {
    crate::name(key)?;
    let fact = reader.recall(SUBJECT, key)?.ok_or("missing")?;
    let document = decode(&fact, key)?;
    Ok((fact, document))
}

fn read(reader: &SqliteReader, key: &str) -> Result<(Fact, Document)> {
    let (fact, document) = read_any(reader, key)?;
    check(document.version == ACTIVE)?;
    Ok((fact, document))
}

#[derive(Default)]
struct Index {
    active: BTreeMap<String, i64>,
    archived: BTreeMap<String, i64>,
}

impl Index {
    fn editable(&self, key: &str) -> Result<Option<i64>> {
        let revision = self.active.get(key).copied();
        check(
            !self.archived.contains_key(key)
                && (revision.is_some() || self.active.len() + self.archived.len() < 32),
        )?;
        Ok(revision)
    }
}

fn index(reader: &SqliteReader, generation: i64) -> Result<Option<Index>> {
    let (seq, fields) = match reader.field_index(SUBJECT) {
        Err(Error::Missing) => return Ok(None),
        other => other?,
    };
    check(seq == generation)?;
    let mut items = Index::default();
    for (key, revision) in fields {
        let (fact, document) = read_any(reader, &key)?;
        check(fact.revision == revision)?;
        if document.version == ACTIVE {
            items.active.insert(key, revision);
        } else {
            items.archived.insert(key, revision);
        }
    }
    Ok(Some(items))
}

fn revision_keys(
    reader: &SqliteReader,
    subject: &str,
    generation: i64,
) -> Result<BTreeMap<i64, String>> {
    match reader.field_index(subject) {
        Err(Error::Missing) => Ok(BTreeMap::new()),
        value => {
            let (seq, items) = value?;
            check(seq == generation)?;
            Ok(items.into_iter().map(|(key, id)| (id, key)).collect())
        }
    }
}

pub(super) fn validate_index(reader: &SqliteReader) -> Result<()> {
    let generation = reader.field_index(crate::SUBJECT)?.0;
    index(reader, generation)?;
    review::validate(reader, generation)?;
    handoff::validate(reader, generation)?;
    links::validate(reader, generation)?;
    evidence::validate(reader, generation)?;
    Ok(())
}

pub(super) fn apply(
    locked: &Locked,
    reader: SqliteReader,
    generation: i64,
    action: Action,
) -> Result<Value> {
    match action {
        Action::Status {} => {
            Ok(json!({"project":locked.selection.project,"generation":generation}))
        }
        Action::List {} | Action::Archived {} => {
            let items = index(&reader, generation)?.unwrap_or_default();
            let entries = if matches!(action, Action::Archived {}) {
                items.archived
            } else {
                items.active
            };
            Ok(json!({"generation":generation,"items":entries}))
        }
        Action::Archive {
            generation: after,
            ref key,
            revision,
        }
        | Action::Reactivate {
            generation: after,
            ref key,
            revision,
        } => {
            let archive = matches!(action, Action::Archive { .. });
            let (basis, mut doc) = read_any(&reader, key)?;
            check(
                after == generation
                    && basis.revision == revision
                    && (doc.version == ACTIVE) == archive,
            )?;
            doc.version = if archive { ARCHIVED } else { ACTIVE };
            let value = Stored::Text(doc.encode()?);
            drop(reader);
            space(&locked.path)?;
            let saved = locked
                .writer()?
                .correct_after(SUBJECT, key, generation, revision, value)?;
            Ok(json!({"revision":saved.revision,"archived":archive}))
        }
        Action::ExportSpec {
            key,
            revision,
            profile,
        } => interchange::export(&reader, &key, revision, profile),
        Action::PreviewImport { input } => interchange::preview(&reader, generation, &input),
        Action::EvidenceLinks {} => evidence::list(&reader, generation),
        Action::UnlinkEvidence {
            generation: after,
            revision,
        } => {
            check(generation == after)?;
            evidence::remove(locked, reader, generation, revision)
        }
        Action::WorkLinks {} => links::list(&reader, generation),
        Action::LinkWork {
            generation: after,
            work,
            specification,
        } => {
            check(generation == after)?;
            links::create(locked, reader, generation, work, specification)
        }
        Action::UnlinkWork {
            generation: after,
            revision,
        } => {
            check(generation == after)?;
            links::remove(locked, reader, generation, revision)
        }
        Action::SpecHandoffStatus {} => handoff::status(&reader, generation),
        Action::SpecHandoff { revision, disclose } => {
            handoff::show(&reader, generation, revision, &disclose)
        }
        Action::SaveSpecHandoff {
            generation: after,
            revision,
            specifications,
            work,
        } => {
            check(generation == after)?;
            handoff::save(locked, reader, generation, revision, specifications, work)
        }
        Action::ClearSpecHandoff {
            generation: after,
            revision,
        } => {
            check(generation == after)?;
            handoff::clear(locked, reader, generation, revision)
        }
        Action::Propose { intent } => conversation::propose(&reader, generation, *intent),
        Action::Review { key } => review::show(&reader, generation, &key),
        Action::Get { key } => {
            let (fact, document) = read_any(&reader, &key)?;
            let mut data = receipt(&fact);
            data["generation"] = json!(generation);
            data["document"] = serde_json::to_value(document)?;
            Ok(data)
        }
        Action::Save {
            generation: after,
            revision,
            source,
            draft,
        } => {
            check(after == generation)?;
            let document = Document {
                version: 1,
                source,
                draft,
            };
            let key = document.draft.key();
            let value = Stored::Text(document.encode()?);
            let items = index(&reader, generation)?;
            let current = match &items {
                Some(index) => index.editable(key)?,
                None => None,
            };
            check(current == revision)?;
            drop(reader);
            space(&locked.path)?;
            let mut graph = locked.writer()?;
            if items.is_none() {
                // An interrupted first insert may leave a valid empty subject.
                graph.add_entity(SUBJECT, SUBJECT, "project")?;
            }
            let fact = match revision {
                None => graph.remember_after(SUBJECT, key, after, value)?,
                Some(rev) => graph.correct_after(SUBJECT, key, after, rev, value)?,
            };
            Ok(receipt(&fact))
        }
        Action::Forget {
            key,
            generation: after,
            revision,
        } => {
            check(after == generation && read_any(&reader, &key)?.0.revision == revision)?;
            drop(reader);
            let removed = locked.writer()?.forget_pair_after(
                SUBJECT,
                review::SUBJECT,
                &key,
                after,
                revision,
            )?;
            Ok(json!({"removed_revisions":removed}))
        }
    }
}
