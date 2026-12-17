//! Owner assertions only. Record keys never address tasks or ordinary notes.
use super::{binding, check, name, receipt, space, Result, SUBJECT};
use atomos_memory::{Error, Fact, MemoryReader, MemoryStore, SqliteReader, Value as Stored};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;

#[path = "handoff.rs"]
mod handoff;

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub(super) enum Kind {
    Decision,
    Work,
}

impl Kind {
    pub(super) fn subject(self) -> &'static str {
        match self {
            Self::Decision => "decisions",
            Self::Work => "work",
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum View {
    Decisions,
    Open,
    Closed,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Action {
    Handoff {},
    SaveHandoff {
        generation: i64,
        revision: Option<i64>,
        selection: handoff::Selection,
    },
    ClearHandoff {
        revision: i64,
    },
    List {
        view: View,
    },
    Get {
        kind: Kind,
        key: String,
    },
    Decide {
        key: String,
        generation: i64,
        decision: String,
        reason: String,
        source: String,
    },
    ReviseDecision {
        key: String,
        revision: i64,
        decision: String,
        reason: String,
        source: String,
    },
    AddWork {
        key: String,
        generation: i64,
        description: String,
        source: String,
    },
    EditWork {
        key: String,
        revision: i64,
        description: String,
        source: String,
    },
    Close {
        key: String,
        revision: i64,
        reason: String,
        source: String,
    },
    Reopen {
        key: String,
        revision: i64,
        reason: String,
        source: String,
    },
    Forget {
        kind: Kind,
        key: String,
        revision: i64,
    },
}

#[derive(Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
enum State {
    Open,
    Closed,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Change {
    reason: String,
    source: String,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Record {
    Decision {
        decision: String,
        reason: String,
        source: String,
    },
    Work {
        description: String,
        source: String,
        state: State,
        change: Option<Change>,
    },
}

fn field(s: &str, max: usize) -> Result<()> {
    check(!s.trim().is_empty() && s.len() <= max && !s.chars().any(char::is_control))
}

impl Record {
    fn validate(&self) -> Result<Kind> {
        match self {
            Self::Decision {
                decision,
                reason,
                source,
            } => {
                field(decision, 160)?;
                field(reason, 96)?;
                field(source, 80)?;
                Ok(Kind::Decision)
            }
            Self::Work {
                description,
                source,
                state,
                change,
            } => {
                field(description, 160)?;
                field(source, 80)?;
                check(*state == State::Open || change.is_some())?;
                if let Some(c) = change {
                    field(&c.reason, 96)?;
                    field(&c.source, 80)?;
                }
                Ok(Kind::Work)
            }
        }
    }
}

fn read(reader: &SqliteReader, kind: Kind, key: &str) -> Result<(Fact, Record)> {
    name(key)?;
    let fact = reader.recall(kind.subject(), key)?.ok_or("missing")?;
    let Stored::Text(text) = &fact.value else {
        return Err("type".into());
    };
    check(text.len() <= 1024)?;
    let record: Record = serde_json::from_str(text)?;
    check(record.validate()? == kind)?;
    Ok((fact, record))
}

#[cfg(feature = "project-specs")]
pub(super) fn open_description(
    reader: &SqliteReader,
    key: &str,
    revision: i64,
) -> Result<Option<String>> {
    let (fact, record) = read(reader, Kind::Work, key)?;
    check(fact.revision == revision)?;
    match record {
        Record::Work {
            state: State::Open,
            description,
            ..
        } => Ok(Some(description)),
        Record::Work {
            state: State::Closed,
            ..
        } => Ok(None),
        _ => Err("type".into()),
    }
}

fn list(reader: &SqliteReader, generation: i64, view: View) -> Result<Value> {
    let kind = match view {
        View::Decisions => Kind::Decision,
        _ => Kind::Work,
    };
    let mut items = serde_json::Map::new();
    match reader.field_index(kind.subject()) {
        Ok((seq, fields)) => {
            check(seq == generation)?;
            for (key, rev) in fields {
                let (fact, record) = read(reader, kind, &key)?;
                check(fact.revision == rev)?;
                let include = matches!(
                    (&view, record),
                    (View::Decisions, Record::Decision { .. })
                        | (
                            View::Open,
                            Record::Work {
                                state: State::Open,
                                ..
                            }
                        )
                        | (
                            View::Closed,
                            Record::Work {
                                state: State::Closed,
                                ..
                            }
                        )
                );
                if include {
                    items.insert(key, json!(rev));
                }
            }
        }
        // Projects created before the first structured write have no such subject.
        Err(Error::Missing) => (),
        Err(e) => return Err(e.into()),
    }
    Ok(json!({"generation":generation,"items":items}))
}

fn current(reader: &SqliteReader, kind: Kind, key: &str, revision: i64) -> Result<Record> {
    let (fact, record) = read(reader, kind, key)?;
    check(fact.revision == revision)?;
    Ok(record)
}

fn encode(record: Record) -> Result<Stored> {
    record.validate()?;
    let encoded = serde_json::to_string(&record)?;
    check(encoded.len() <= 1024)?;
    Ok(Stored::Text(encoded))
}

enum Write {
    Insert(i64, Stored),
    Replace(i64, Stored),
    Forget(i64),
}

pub(super) fn apply(
    action: Action,
    reader: SqliteReader,
    path: &Path,
    owner: &str,
    scope: &str,
) -> Result<Value> {
    use Action::*;
    let (generation, _) = reader.field_index(SUBJECT)?;
    let close = matches!(action, Close { .. });
    let (kind, key, write) = match action {
        Handoff {} => return handoff::show(&reader, generation),
        SaveHandoff {
            generation: after,
            revision,
            selection,
        } => {
            return handoff::update(
                reader,
                path,
                owner,
                scope,
                generation,
                handoff::Update::Save {
                    after,
                    revision,
                    selection,
                },
            )
        }
        ClearHandoff { revision } => {
            return handoff::update(
                reader,
                path,
                owner,
                scope,
                generation,
                handoff::Update::Clear { revision },
            )
        }
        List { view } => return list(&reader, generation, view),
        Get { kind, key } => {
            let (fact, record) = read(&reader, kind, &key)?;
            let mut data = receipt(&fact);
            data["record"] = serde_json::to_value(record)?;
            return Ok(data);
        }
        Decide {
            key,
            generation,
            decision,
            reason,
            source,
        } => (
            Kind::Decision,
            key,
            Write::Insert(
                generation,
                encode(Record::Decision {
                    decision,
                    reason,
                    source,
                })?,
            ),
        ),
        ReviseDecision {
            key,
            revision,
            decision,
            reason,
            source,
        } => {
            current(&reader, Kind::Decision, &key, revision)?;
            (
                Kind::Decision,
                key,
                Write::Replace(
                    revision,
                    encode(Record::Decision {
                        decision,
                        reason,
                        source,
                    })?,
                ),
            )
        }
        AddWork {
            key,
            generation,
            description,
            source,
        } => (
            Kind::Work,
            key,
            Write::Insert(
                generation,
                encode(Record::Work {
                    description,
                    source,
                    state: State::Open,
                    change: None,
                })?,
            ),
        ),
        EditWork {
            key,
            revision,
            description,
            source,
        } => {
            let Record::Work { state, change, .. } = current(&reader, Kind::Work, &key, revision)?
            else {
                return Err("type".into());
            };
            (
                Kind::Work,
                key,
                Write::Replace(
                    revision,
                    encode(Record::Work {
                        description,
                        source,
                        state,
                        change,
                    })?,
                ),
            )
        }
        Close {
            key,
            revision,
            reason,
            source,
        }
        | Reopen {
            key,
            revision,
            reason,
            source,
        } => {
            let mut record = current(&reader, Kind::Work, &key, revision)?;
            let Record::Work { state, change, .. } = &mut record else {
                return Err("type".into());
            };
            check((*state == State::Open) == close)?;
            *state = if close { State::Closed } else { State::Open };
            *change = Some(Change { reason, source });
            (Kind::Work, key, Write::Replace(revision, encode(record)?))
        }
        Forget {
            kind,
            key,
            revision,
        } => {
            current(&reader, kind, &key, revision)?;
            (kind, key, Write::Forget(revision))
        }
    };
    name(&key)?;
    let subject = kind.subject();
    let create_subject = match &write {
        Write::Insert(after, _) => {
            check(*after == generation)?;
            match reader.field_index(subject) {
                Ok((seq, fields)) => {
                    check(seq == generation && fields.len() < 32)?;
                    false
                }
                Err(Error::Missing) => true,
                Err(e) => return Err(e.into()),
            }
        }
        _ => false,
    };
    drop(reader);
    if !matches!(write, Write::Forget(_)) {
        space(path)?;
    }
    let mut graph = atomos_memory::open(path, owner)?;
    check(binding(graph.identity()) == scope)?;
    let fact = match write {
        Write::Insert(after, value) => {
            // Empty subjects are harmless if interrupted. Only the assertion commits a record.
            if create_subject {
                graph.add_entity(subject, subject, "project")?;
            }
            graph.remember_after(subject, &key, after, value)?
        }
        Write::Replace(rev, value) => graph.correct(subject, &key, rev, value)?,
        Write::Forget(revision) => {
            let removed = graph.forget_revision(subject, &key, revision)?;
            return Ok(json!({"removed_revisions":removed}));
        }
    };
    Ok(receipt(&fact))
}
