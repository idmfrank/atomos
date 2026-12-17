//! Bounded draft and attribution contracts. No store, transport or execution interface.
#![forbid(unsafe_code)]

pub mod interaction;
pub mod interchange;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const MAX_INPUT: usize = 4096;
pub const MAX_RECORD: usize = 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Size,
    Format,
    Field,
}

/// One deliberately narrow, non-executable interchange format.
/// No scope, instructions for tools, decisions or evidence come from this input.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Fields {
    key: String,
    objective: String,
    constraint: String,
    requirement: String,
    when: String,
    then: String,
}

#[derive(Serialize)]
#[serde(transparent)]
pub struct Draft(Fields);

// Require a named object even when embedded inside a larger project request.
// Deserialize directly into Fields so duplicate keys cannot be silently merged.
impl<'de> Deserialize<'de> for Draft {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Object;
        impl<'de> serde::de::Visitor<'de> for Object {
            type Value = Draft;

            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("draft object")
            }

            fn visit_map<M: serde::de::MapAccess<'de>>(self, map: M) -> Result<Draft, M::Error> {
                let fields =
                    Fields::deserialize(serde::de::value::MapAccessDeserializer::new(map))?;
                Draft::validate(fields).map_err(|_| serde::de::Error::custom("invalid draft"))
            }
        }
        deserializer.deserialize_map(Object)
    }
}

/// Trusted caller's snapshot. None means insertion into a missing key.
/// The project generation also covers deletion followed by recreation.
#[derive(Clone, Copy)]
pub struct Snapshot {
    pub scope: [u8; 32],
    pub generation: u64,
    pub revision: Option<std::num::NonZeroU64>,
}

/// Equality identifies the exact review target. This is neither a signature nor a grant.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ReviewTarget([u8; 32]);

fn prose(s: &str) -> bool {
    (1..=160).contains(&s.len())
        && s.trim() == s
        && s.as_bytes()[0].is_ascii_alphanumeric()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b" ,.'-".contains(&b))
        && !s
            .as_bytes()
            .windows(4)
            .any(|w| w.eq_ignore_ascii_case(b"www."))
}

impl Draft {
    pub fn parse(input: &[u8]) -> Result<Self, Refusal> {
        if input.len() > MAX_INPUT {
            return Err(Refusal::Size);
        }
        // A derived struct also accepts a positional array. Require a named object.
        if input.iter().find(|b| !b.is_ascii_whitespace()) != Some(&b'{') {
            return Err(Refusal::Format);
        }
        let fields: Fields = serde_json::from_slice(input).map_err(|_| Refusal::Format)?;
        Self::validate(fields)
    }

    pub fn key(&self) -> &str {
        &self.0.key
    }

    /// Compact projection for a selected owner briefing.
    pub fn requirement(&self) -> &str {
        &self.0.requirement
    }

    /// The single acceptance criterion in a version-one draft.
    pub fn criterion(&self) -> (&str, &str) {
        (&self.0.when, &self.0.then)
    }

    fn validate(fields: Fields) -> Result<Self, Refusal> {
        let k = fields.key.as_bytes();
        if !(1..=32).contains(&k.len())
            || !k[0].is_ascii_lowercase()
            || !k
                .iter()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-')
            || fields.key.ends_with('-')
            || fields.key.contains("--")
            || ![
                &fields.objective,
                &fields.constraint,
                &fields.requirement,
                &fields.when,
                &fields.then,
            ]
            .iter()
            .all(|s| prose(s))
        {
            return Err(Refusal::Field);
        }
        let draft = Self(fields);
        if draft.canonical().len() > MAX_RECORD {
            return Err(Refusal::Size);
        }
        Ok(draft)
    }

    pub fn canonical(&self) -> Vec<u8> {
        // Fixed fields in declaration order, all validated strings.
        serde_json::to_vec(&self.0).expect("serializing string fields")
    }

    pub fn target(&self, snapshot: Snapshot) -> ReviewTarget {
        let mut digest = Sha256::new();
        digest.update(b"atomos-spec-review-v1\0");
        digest.update(snapshot.scope);
        digest.update(snapshot.generation.to_be_bytes());
        digest.update(snapshot.revision.map_or(0, |r| r.get()).to_be_bytes());
        digest.update(self.canonical());
        ReviewTarget(digest.finalize().into())
    }

    /// A proposed main-spec snapshot. Only use in an isolated review directory.
    pub fn preview(&self) -> String {
        let Fields {
            key,
            objective,
            constraint,
            requirement,
            when,
            then,
        } = &self.0;
        format!(
            "# {key} Specification\n\n## Purpose\n\n{objective}\n\nConstraint: {constraint}\n\n\
                 ## Requirements\n\n### Requirement: {key}\n\nThe plan SHALL {requirement}\n\n\
                 #### Scenario: Check {key}\n\n- **WHEN** {when}\n- **THEN** {then}\n"
        )
    }
}
