//! Reference policy for synthetic observations, not a session authenticator.
//! Only a future trusted adapter may supply bindings, freshness or checked evidence.
//! Never deserialize these types from a user, profile, specification or model.
use serde::Serialize;

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Binding {
    pub instance: [u8; 32],
    pub owner: [u8; 32],
    pub session: [u8; 32],
    pub project: [u8; 32],
    pub request: [u8; 32],
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Evidence {
    pub binding: Binding,
    pub receipt_digest: [u8; 32],
}

#[derive(Clone, Copy)]
pub enum Source<'a> {
    Assistant,
    Proposal,
    Saved,
    Disconnected,
    Memory(&'a Binding),
    // Result and independently checked receipt must refer to this same request.
    Receipt {
        result: &'a Evidence,
        checked: Option<&'a Evidence>,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub enum Label {
    Assistant,
    Proposal,
    Saved,
    Unavailable,
    ReviewRequired,
    ProjectMemory,
    VerifiedResult,
}

impl Binding {
    fn complete(&self) -> bool {
        [
            &self.instance,
            &self.owner,
            &self.session,
            &self.project,
            &self.request,
        ]
        .iter()
        .all(|value| **value != [0; 32])
    }
}

/// Classify one interaction only. A previous call never makes the next one live.
pub fn classify(expected: Option<&Binding>, source: Source<'_>) -> Label {
    let expected = expected.filter(|binding| binding.complete());
    match source {
        Source::Assistant => Label::Assistant,
        Source::Proposal => Label::Proposal,
        Source::Saved => Label::Saved,
        Source::Disconnected => Label::Unavailable,
        Source::Memory(actual) if Some(actual) == expected => Label::ProjectMemory,
        Source::Receipt {
            result,
            checked: Some(proof),
        } if result.receipt_digest != [0; 32]
            && result == proof
            && Some(&result.binding) == expected =>
        {
            Label::VerifiedResult
        }
        Source::Memory(_) | Source::Receipt { .. } => Label::ReviewRequired,
    }
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Tone {
    Direct,
    Friendly,
    Formal,
}

/// Optional presentation hint. A tone is an explicit preference, never inferred
/// from portrait metadata or unrestricted personality text.
pub fn presentation(name: &str, tone: Tone) -> Option<String> {
    if name.is_empty()
        || name.len() > 32
        || name.trim() != name
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b" -".contains(&b))
    {
        return None;
    }
    #[derive(Serialize)]
    struct Hint<'a> {
        display: &'a str,
        tone: Tone,
    }
    serde_json::to_string(&Hint {
        display: name,
        tone,
    })
    .ok()
}
