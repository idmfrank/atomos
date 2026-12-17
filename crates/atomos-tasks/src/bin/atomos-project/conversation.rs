//! The chat client selects one intent. No transcript, model or inferred consent.
use super::{check, index, Document, Result};
use atomos_memory::SqliteReader;
use atomos_spec::Draft;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub(in crate::selected) struct Intent {
    key: String,
    source: String,
    objective: String,
    constraint: String,
    requirement: String,
    when: String,
    then: String,
    acceptance: String,
    questions: Vec<String>,
}

fn bounded(value: &str, limit: usize) -> bool {
    value.len() <= limit && !value.chars().any(char::is_control)
}

// Split only an explicit single condition and observation. Anything less
// precise remains a question for the owner, never a guessed completion.
fn split(input: &str) -> Option<(&str, &str)> {
    let text = input
        .strip_prefix("When ")
        .or_else(|| input.strip_prefix("when "))?;
    let (condition, result) = text.split_once(", then ")?;
    if result.contains(',') || condition.contains(',') {
        return None;
    }
    let observation = result;
    if condition.trim().is_empty() || observation.trim().is_empty() {
        return None;
    }
    Some((condition.trim(), observation.trim()))
}

pub(super) fn propose(reader: &SqliteReader, generation: i64, mut intent: Intent) -> Result<Value> {
    check(
        bounded(&intent.key, 32)
            && bounded(&intent.source, 80)
            && bounded(&intent.acceptance, 336)
            && intent.questions.len() <= 3
            && intent
                .questions
                .iter()
                .all(|s| bounded(s, 160) && !s.trim().is_empty()),
    )?;
    if !intent.acceptance.is_empty() {
        check(intent.when.is_empty() && intent.then.is_empty())?;
        if let Some((condition, observation)) = split(&intent.acceptance) {
            intent.when = condition.to_owned();
            intent.then = observation.to_owned();
            intent.acceptance.clear();
        }
    }
    let mut questions = std::mem::take(&mut intent.questions);
    for (value, prompt) in [
        (&intent.key, "Which short key identifies this requirement?"),
        (&intent.source, "Which source should the draft cite?"),
        (&intent.objective, "What outcome do you want?"),
        (&intent.constraint, "What constraint must the plan respect?"),
        (&intent.requirement, "What single change is required?"),
        (&intent.when, "Under what condition should we check it?"),
        (
            &intent.then,
            "What observable result would count as success?",
        ),
    ] {
        check(bounded(value, 160))?;
        if value.trim().is_empty() {
            questions.push(prompt.to_owned());
        }
    }
    if !questions.is_empty() {
        return Ok(json!({"state":"clarify","intent":intent,"questions":questions,"saved":false}));
    }
    let fields = json!({"key":intent.key,"objective":intent.objective,"constraint":intent.constraint,
        "requirement":intent.requirement,"when":intent.when,"then":intent.then});
    let draft: Draft = serde_json::from_value(fields)?;
    let document = Document {
        version: 1,
        source: intent.source,
        draft,
    };
    document.encode()?;
    let items = index(reader, generation)?.unwrap_or_default();
    let revision = items.get(&intent.key);
    check(revision.is_some() || items.len() < 32)?;
    Ok(
        json!({"state":"proposal","document":document,"generation":generation,
        "revision":revision,"questions":[],"saved":false}),
    )
}
