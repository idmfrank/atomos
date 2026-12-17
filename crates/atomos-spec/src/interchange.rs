//! Exact one-requirement main specifications. No filesystem or CLI access.
use super::{Draft, Fields, Refusal};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Profile {
    Restricted,
    Full,
}

const OMITTED: &str = "Withheld by owner.";

pub struct Comparison {
    pub local: Vec<&'static str>,
    pub incoming: Vec<&'static str>,
    pub conflicts: Vec<&'static str>,
    pub merged: Option<Draft>,
}

impl Draft {
    pub fn export(&self, profile: Profile) -> String {
        let mut fields = self.0.clone();
        if profile == Profile::Restricted {
            fields.objective = OMITTED.into();
            fields.constraint = OMITTED.into();
        }
        Draft(fields).preview()
    }

    // Extract only the slots in our renderer, then require byte-for-byte
    // reproduction. Extra clauses, duplicate sections and renamed keys fail.
    fn incoming(&self, profile: Profile, markdown: &str) -> Result<Fields, Refusal> {
        if markdown.len() > 2048 {
            return Err(Refusal::Size);
        }
        let mut lines = markdown.split('\n');
        let mut slot = |skip, prefix: &str| {
            lines
                .nth(skip)
                .and_then(|l| l.strip_prefix(prefix))
                .map(str::to_owned)
                .ok_or(Refusal::Format)
        };
        let draft = Draft::validate(Fields {
            key: self.0.key.clone(),
            objective: slot(4, "")?,
            constraint: slot(1, "Constraint: ")?,
            requirement: slot(5, "The plan SHALL ")?,
            when: slot(3, "- **WHEN** ")?,
            then: slot(0, "- **THEN** ")?,
        })?;
        if draft.export(profile) != markdown {
            return Err(Refusal::Format);
        }
        Ok(draft.0)
    }

    /// Compare the retained base (self), current native document and external
    /// snapshot. A condition and its observation are one acceptance criterion.
    pub fn reconcile(
        &self,
        current: &Draft,
        profile: Profile,
        markdown: &str,
    ) -> Result<Comparison, Refusal> {
        if self.key() != current.key() {
            return Err(Refusal::Field);
        }
        let other = self.incoming(profile, markdown)?;
        let mut result = Comparison {
            local: vec![],
            incoming: vec![],
            conflicts: vec![],
            merged: None,
        };
        let mut merged = current.0.clone();
        let mut compare = |field, base: &[&str], here: &[&str], there: &[&str]| {
            if here != base {
                result.local.push(field);
            }
            if there != base {
                result.incoming.push(field);
            }
            if there == base || here == there {
                false
            } else if here != base {
                result.conflicts.push(field);
                false
            } else {
                true
            }
        };
        let base = &self.0;
        let here = &current.0;
        if profile == Profile::Full {
            if compare(
                "objective",
                &[&base.objective],
                &[&here.objective],
                &[&other.objective],
            ) {
                merged.objective = other.objective;
            }
            if compare(
                "constraint",
                &[&base.constraint],
                &[&here.constraint],
                &[&other.constraint],
            ) {
                merged.constraint = other.constraint;
            }
        }
        if compare(
            "requirement",
            &[&base.requirement],
            &[&here.requirement],
            &[&other.requirement],
        ) {
            merged.requirement = other.requirement;
        }
        if compare(
            "criterion",
            &[&base.when, &base.then],
            &[&here.when, &here.then],
            &[&other.when, &other.then],
        ) {
            merged.when = other.when;
            merged.then = other.then;
        }
        if result.conflicts.is_empty() {
            result.merged = Some(Draft::validate(merged)?);
        }
        Ok(result)
    }
}
