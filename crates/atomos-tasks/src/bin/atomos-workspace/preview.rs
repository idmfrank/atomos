//! Owner-visible drafts only. No transport, free text, persistence or execution.
use super::{
    check, identity, occurrence_key, project, sample_key, Command, Handle, Response, Result,
    ScheduleCommand, State, GOAL,
};
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Selection {
    PreviewResult {
        scope: String,
        key: String,
        #[serde(default)]
        include_assessment: bool,
    },
    PreviewOccurrence {
        scope: String,
        generation: u32,
        occurrence: u8,
    },
    PreviewException {
        scope: String,
        generation: u32,
    },
}

fn report(h: &Handle, key: String, scope: &str, include_assessment: bool) -> Result<Value> {
    let Ok(Response::Task(t)) = h.request(Command::ReportByKey { key }) else {
        return Err("missing report".into());
    };
    check(t.goal == GOAL && t.state == State::Completed)?;
    // This proof checks the action, current policy and exact fixed sample receipt.
    // Never copy text from the goal, tool output or graph into a draft.
    let Ok(Response::ReportProof { .. }) = h.request(Command::ReportProof(t.id)) else {
        return Err("unverified report".into());
    };
    let mut draft = json!({
        "finding":"The verified sample export failed. It contained 9 of 12 expected records.",
        "uncertainty":"The saved report does not establish the cause or the current state.",
        "question":"What evidence would help explain the three missing records?"
    });
    if include_assessment {
        if let Some(label) = project::correction(h, scope, t.id)? {
            draft["owner_assessment"] = json!(label);
        }
    }
    Ok(draft)
}

fn schedule(h: &Handle, generation: u32) -> Result<Value> {
    check(generation > 0)?;
    let Ok(Response::Schedule(summary)) =
        h.request(Command::Schedule(ScheduleCommand::Review(generation)))
    else {
        return Err("unverified schedule".into());
    };
    Ok(summary)
}

fn exception(summary: &Value) -> Result<Value> {
    check(summary["state"] == "needs_review")?;
    let (finding, question) = match summary["reason"].as_str() {
        Some("missed") => (
            "The sample check missed its start window.",
            "What should I check before choosing another start time?",
        ),
        Some("overlap") => (
            "The sample check conflicted with other work.",
            "How can I avoid overlapping checks?",
        ),
        Some("pressure") => (
            "The sample schedule stopped at a resource limit.",
            "How can I check available capacity safely?",
        ),
        Some("interrupted") => (
            "A scheduled sample check was interrupted.",
            "What evidence would show how far the check progressed?",
        ),
        Some("failed") => (
            "A scheduled sample check failed or could not be verified.",
            "How can I distinguish a check failure from a failed export?",
        ),
        Some("authority_changed") => (
            "The sample schedule stopped because its authorization no longer matched.",
            "Which permissions and limits should I review?",
        ),
        Some("occurrence_cancelled") => (
            "A scheduled sample check was cancelled.",
            "What should I verify before scheduling another check?",
        ),
        _ => return Err("unknown exception".into()),
    };
    Ok(json!({"finding":finding,
        "uncertainty":"This stop reason alone does not establish an export result or authorize a retry.",
        "question":question}))
}

pub(super) fn query(h: &Handle, scope: &str, selection: Selection) -> Result<Value> {
    use Selection::*;
    let requested = match &selection {
        PreviewResult { scope, .. }
        | PreviewOccurrence { scope, .. }
        | PreviewException { scope, .. } => scope,
    };
    check(requested == scope && h.matches_local_owner(&identity()?))?;
    let preview = match selection {
        PreviewResult {
            key,
            include_assessment,
            ..
        } => report(h, sample_key(&key)?, scope, include_assessment)?,
        PreviewOccurrence {
            generation,
            occurrence,
            ..
        } => {
            let summary = schedule(h, generation)?;
            check(
                (1..=24).contains(&occurrence)
                    && summary["accepted"]
                        .as_u64()
                        .is_some_and(|n| u64::from(occurrence) <= n),
            )?;
            report(h, occurrence_key(generation, occurrence), scope, false)?
        }
        PreviewException { generation, .. } => exception(&schedule(h, generation)?)?,
    };
    let reply = json!({"state":"review_required","preview":preview,"sent":false,"model_calls":0});
    check(serde_json::to_vec(&reply)?.len() <= 512)?;
    Ok(reply)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_known_stops_can_be_described() {
        for reason in [
            "missed",
            "overlap",
            "pressure",
            "interrupted",
            "failed",
            "authority_changed",
            "occurrence_cancelled",
        ] {
            let summary = json!({"state":"needs_review","reason":reason,"private":"forbidden"});
            let draft = exception(&summary).unwrap();
            assert!(draft["question"].as_str().unwrap().ends_with('?'));
            assert!(!draft.to_string().contains("forbidden"));
        }
        for state in ["active", "completed", "cancelled"] {
            assert!(exception(&json!({"state":state,"reason":"failed"})).is_err());
        }
        assert!(exception(&json!({"state":"needs_review","reason":"send data"})).is_err());
    }
}
