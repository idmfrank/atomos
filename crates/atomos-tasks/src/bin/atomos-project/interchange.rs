//! Compare one owner-selected draft with its retained base and untrusted text.
use super::{check, decode, read, space, Document, Locked, Result, ACTIVE, SUBJECT};
use atomos_memory::{Fact, MemoryReader, SqliteReader, Value as Stored};
use atomos_spec::interchange::Profile;
use atomos_tools::digest;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(in crate::selected) struct Input {
    key: String,
    revision: i64,
    base_revision: i64,
    base_digest: String,
    profile: Profile,
    markdown: String,
}

fn fingerprint(
    reader: &SqliteReader,
    revision: i64,
    profile: Profile,
    doc: &Document,
) -> Result<String> {
    Ok(digest(&serde_json::to_vec(&(
        "atomos-export-v1",
        crate::binding(reader.identity()),
        revision,
        profile,
        doc,
    ))?))
}

pub(super) fn export(
    reader: &SqliteReader,
    key: &str,
    revision: i64,
    profile: Profile,
) -> Result<Value> {
    let (fact, doc) = read(reader, key)?;
    check(fact.revision == revision)?;
    Ok(
        json!({"key":key,"revision":revision,"base_revision":revision,"profile":profile,
        "base_digest":fingerprint(reader,revision,profile,&doc)?,"markdown":doc.draft.export(profile)}),
    )
}

// Walk only the current key's retained ancestry. Never accept a base supplied
// as text, jump over an archive or search the graph for a similar document.
fn base(reader: &SqliteReader, mut fact: Fact, input: &Input) -> Result<Document> {
    check(input.base_revision > 0 && input.base_revision <= fact.revision)?;
    for distance in 0..=32 {
        let doc = decode(&fact, &input.key)?;
        check(doc.version == ACTIVE)?;
        if fact.revision == input.base_revision {
            check(fingerprint(reader, fact.revision, input.profile, &doc)? == input.base_digest)?;
            return Ok(doc);
        }
        if distance == 32 {
            break;
        }
        let prior = fact.supersedes.ok_or("missing base")?;
        check(prior >= input.base_revision && prior < fact.revision)?;
        fact = reader
            .retained_revision(SUBJECT, &input.key, prior)?
            .ok_or("missing revision")?;
    }
    Err("base too old".into())
}

fn stage(
    reader: &SqliteReader,
    generation: i64,
    input: &Input,
) -> Result<(Value, Option<Document>)> {
    let (fact, local) = read(reader, &input.key)?;
    check(fact.revision == input.revision)?;
    let original = base(reader, fact, input)?;
    let comparison = original
        .draft
        .reconcile(&local.draft, input.profile, &input.markdown)
        .map_err(|_| "unsupported snapshot")?;
    let mut reply = json!({"generation":generation,"revision":input.revision,
        "local":comparison.local,"incoming":comparison.incoming,"conflicts":comparison.conflicts,
        "saved":false});
    let Some(merged) = comparison.merged else {
        reply["state"] = json!("conflict");
        return Ok((reply, None));
    };
    if merged.canonical() == local.draft.canonical() {
        reply["state"] = json!("unchanged");
        return Ok((reply, None));
    }
    let doc = Document {
        version: ACTIVE,
        source: local.source,
        draft: merged,
    };
    doc.encode()?;
    reply["state"] = json!("ready");
    reply["markdown"] = json!(doc.draft.export(input.profile));
    reply["target"] = json!(digest(&serde_json::to_vec(&(
        "atomos-import-v1",
        crate::binding(reader.identity()),
        generation,
        input,
        &doc
    ))?));
    Ok((reply, Some(doc)))
}

pub(super) fn preview(reader: &SqliteReader, generation: i64, input: &Input) -> Result<Value> {
    Ok(stage(reader, generation, input)?.0)
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub(in crate::selected) enum Request {
    ApplyImport {
        input: Input,
        generation: i64,
        target: String,
    },
}

// The trusted owner client must confirm this exact change. A digest only
// identifies the reviewed input and candidate, never the owner's consent.
pub(in crate::selected) fn apply(
    locked: &Locked,
    reader: SqliteReader,
    generation: i64,
    request: Request,
) -> Result<Value> {
    let Request::ApplyImport {
        input,
        generation: after,
        target,
    } = request;
    check(generation == after)?;
    let (preview, candidate) = stage(&reader, generation, &input)?;
    let doc = candidate.ok_or("no applicable change")?;
    check(preview["target"].as_str() == Some(target.as_str()))?;
    let value = Stored::Text(doc.encode()?);
    drop(reader);
    space(&locked.path)?;
    let saved =
        locked
            .writer()?
            .correct_after(SUBJECT, &input.key, generation, input.revision, value)?;
    Ok(json!({"revision":saved.revision,"review":"pending","execution_authorized":false}))
}
