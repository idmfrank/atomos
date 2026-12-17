//! Evidence belongs to a criterion, never to an entire project or work state.
#[path = "proof.rs"]
mod proof;
use super::{check, read, revision_keys, space, Document, Locked, Result};
use atomos_memory::{Error, MemoryReader, MemoryStore, SqliteReader, Value as Stored};
use atomos_tools::digest;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

const SUBJECT: &str = "criterion-evidence";

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub(in crate::selected) enum Request {
    LinkEvidence {
        generation: i64,
        key: String,
        revision: i64,
        workspace: String,
        task_key: String,
    },
    CheckEvidence {
        revision: i64,
        workspace: String,
        task_key: String,
    },
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Link {
    draft: i64,
    criterion: String,
    proof: proof::Proof,
}

impl Link {
    fn predicate(&self) -> Result<String> {
        Ok(digest(format!("evidence-v1:{}", self.encode()?).as_bytes()))
    }

    fn encode(&self) -> Result<String> {
        self.proof.validate()?;
        check(self.draft > 0 && proof::hex(&self.criterion, 64))?;
        let body = serde_json::to_string(self)?;
        check(body.len() <= atomos_spec::MAX_RECORD)?;
        Ok(body)
    }
}

fn criterion(reader: &SqliteReader, revision: i64, doc: &Document) -> Result<String> {
    let scope = crate::binding(reader.identity());
    Ok(digest(
        format!("criterion-v1:{scope}:{revision}:{}", doc.encode()?).as_bytes(),
    ))
}

// No fuzzy matching or general language evaluation. Both strings must match.
enum Criterion {
    Count,
    Detection,
}

impl Criterion {
    fn parse(doc: &Document) -> Result<Self> {
        match doc.draft.criterion() {
            ("the sample export is checked", "the sample export contains 12 records") => {
                Ok(Self::Count)
            }
            ("the sample export is checked", "the sample export is flagged as failed") => {
                Ok(Self::Detection)
            }
            _ => Err("unsupported criterion".into()),
        }
    }

    fn evaluate(&self, p: &proof::Proof) -> &'static str {
        let met = match self {
            Self::Count => p.received == p.expected,
            Self::Detection => p.failed,
        };
        if met {
            "met"
        } else {
            "unmet"
        }
    }
}

fn load(reader: &SqliteReader, generation: i64) -> Result<Option<BTreeMap<i64, Link>>> {
    let (seq, fields) = match reader.field_index(SUBJECT) {
        Err(Error::Missing) => return Ok(None),
        other => other?,
    };
    check(seq == generation && fields.len() <= 32)?;
    let mut links = BTreeMap::new();
    for (predicate, id) in fields {
        let fact = reader.recall(SUBJECT, &predicate)?.ok_or("missing")?;
        check(fact.revision == id && id <= generation && fact.supersedes.is_none())?;
        let Stored::Text(text) = fact.value else {
            return Err("type".into());
        };
        let link: Link = serde_json::from_str(&text)?;
        check(link.encode()? == text && link.draft < id && link.predicate()? == predicate)?;
        links.insert(id, link);
    }
    Ok(Some(links))
}

fn resolve(
    reader: &SqliteReader,
    keys: &BTreeMap<i64, String>,
    link: &Link,
) -> Result<Option<Criterion>> {
    let Some(key) = keys.get(&link.draft) else {
        return Ok(None);
    };
    let (basis, doc) = read(reader, key)?;
    check(basis.revision == link.draft && criterion(reader, link.draft, &doc)? == link.criterion)?;
    Ok(Some(Criterion::parse(&doc)?))
}

// This offline projection intentionally makes no live verification claim.
pub(super) fn list(reader: &SqliteReader, generation: i64) -> Result<Value> {
    let keys = revision_keys(reader, super::SUBJECT, generation)?;
    let mut saved = Vec::new();
    let mut stale = Vec::new();
    for (id, link) in load(reader, generation)?.unwrap_or_default() {
        if resolve(reader, &keys, &link)?.is_some() {
            saved.push(json!({"revision":id,"draft":link.draft}));
        } else {
            stale.push(id);
        }
    }
    Ok(json!({"generation":generation,"saved":saved,"stale":stale}))
}

pub(super) fn validate(reader: &SqliteReader, generation: i64) -> Result<()> {
    list(reader, generation).map(|_| ())
}

pub(super) fn remove(
    locked: &Locked,
    reader: SqliteReader,
    generation: i64,
    revision: i64,
) -> Result<Value> {
    let link = load(&reader, generation)?
        .and_then(|mut m| m.remove(&revision))
        .ok_or("missing")?;
    drop(reader);
    let removed =
        locked
            .writer()?
            .forget_after(SUBJECT, &link.predicate()?, generation, revision)?;
    Ok(json!({"removed_revisions":removed}))
}

pub(in crate::selected) fn query(
    locked: &Locked,
    reader: SqliteReader,
    generation: i64,
    request: Request,
) -> Result<Value> {
    let links = load(&reader, generation)?;
    match request {
        Request::LinkEvidence {
            generation: after,
            key,
            revision,
            workspace,
            task_key,
        } => {
            check(generation == after)?;
            let (basis, doc) = read(&reader, &key)?;
            check(basis.revision == revision)?;
            let source = proof::source(&workspace, &task_key)?;
            if let Some(existing) = &links {
                check(
                    existing.len() < 32
                        && !existing
                            .values()
                            .any(|l| l.draft == revision && l.proof.source == source),
                )?;
            }
            let evaluator = Criterion::parse(&doc)?;
            let proof = proof::fetch(locked, &workspace, &task_key)?;
            let result = evaluator.evaluate(&proof);
            let link = Link {
                draft: revision,
                criterion: criterion(&reader, revision, &doc)?,
                proof,
            };
            let value = Stored::Text(link.encode()?);
            drop(reader);
            space(&locked.path)?;
            let mut graph = locked.writer()?;
            if links.is_none() {
                graph.add_entity(SUBJECT, SUBJECT, "project")?;
            }
            let saved = graph.remember_after(SUBJECT, &link.predicate()?, generation, value)?;
            Ok(
                json!({"revision":saved.revision,"draft":revision,"verification":"verified","outcome":result}),
            )
        }
        Request::CheckEvidence {
            revision,
            workspace,
            task_key,
        } => {
            let link = links
                .and_then(|mut m| m.remove(&revision))
                .ok_or("missing")?;
            check(link.proof.source == proof::source(&workspace, &task_key)?)?;
            let keys = revision_keys(&reader, super::SUBJECT, generation)?;
            let Some(evaluator) = resolve(&reader, &keys, &link)? else {
                return Ok(json!({"revision":revision,"verification":"stale","outcome":null}));
            };
            if !proof::fetch(locked, &workspace, &task_key).is_ok_and(|p| p.confirms(&link.proof)) {
                return Ok(json!({"revision":revision,"verification":"unknown","outcome":null}));
            }
            Ok(
                json!({"revision":revision,"draft":link.draft,"verification":"verified","outcome":evaluator.evaluate(&link.proof)}),
            )
        }
    }
}
