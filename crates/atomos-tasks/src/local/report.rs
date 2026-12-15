//! A report binding lives in the same transaction as its task and immutable request.
//! This is an attribution record, never a bearer token or a new login identity.
use super::{registry::SAMPLE_REPORT, MockScenario, MockTrace, Scope};
use crate::{task, Error, Result, Task};
use atomos_tools::digest;
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::json;

const PREFIX: &str = "report:";

#[derive(Serialize, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
struct Binding {
    owner: String,
    scope: String,
    nonce: String,
    input: String,
    audit: ReportAudit,
}

/// The only part of a binding exposed to an authenticated owner.
#[derive(Clone, Serialize, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ReportAudit {
    pub task_id: i64,
    pub agent: String,
    pub proposer: String,
    pub policy: String,
    pub capability: String,
    pub resource: String,
    pub max_dispatches: u8,
    pub deadline_ms: i64,
    pub max_model_calls: u8,
    pub decision: String,
    pub reason: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mock: Option<MockTrace>,
}

fn expected(
    c: &Connection,
    t: &Task,
    scope: &Scope,
    nonce: String,
    mock: Option<MockTrace>,
) -> Result<Binding> {
    let owner: String = c.query_row(
        "SELECT owner FROM configuration WHERE singleton=1",
        [],
        |r| r.get(0),
    )?;
    let result = SAMPLE_REPORT.evaluate(&t.goal, mock);
    let identity = json!(["report-agent", owner, t.id, nonce]).to_string();
    let input = match mock {
        Some(trace) => json!([t.submission_key, t.goal, trace]),
        None => json!([t.submission_key, t.goal]),
    }
    .to_string();
    Ok(Binding {
        owner,
        scope: digest(scope.binding.as_bytes()),
        nonce,
        input: digest(input.as_bytes()),
        audit: ReportAudit {
            task_id: t.id,
            agent: digest(identity.as_bytes())[..32].to_owned(),
            proposer: result.proposer.into(),
            mock,
            policy: SAMPLE_REPORT.policy.into(),
            capability: SAMPLE_REPORT.capability.into(),
            resource: SAMPLE_REPORT.resource.into(),
            max_dispatches: SAMPLE_REPORT.max_dispatches,
            deadline_ms: SAMPLE_REPORT.deadline_ms,
            max_model_calls: SAMPLE_REPORT.max_model_calls,
            decision: result.decision.into(),
            reason: result.reason.into(),
        },
    })
}

pub(super) fn issue(
    c: &Connection,
    id: i64,
    scope: &Scope,
    scenario: Option<MockScenario>,
) -> Result<(String, bool)> {
    let nonce = c.query_row("SELECT lower(hex(randomblob(16)))", [], |r| r.get(0))?;
    let record = expected(c, &task(c, id)?, scope, nonce, scenario.map(MockTrace::run))?;
    let wire = serde_json::to_string(&record).map_err(|_| Error::Invalid)?;
    Ok((format!("{PREFIX}{wire}"), record.audit.decision == "allow"))
}

fn parse(binding: &str) -> Result<Binding> {
    let raw = binding.strip_prefix(PREFIX).ok_or(Error::Conflict)?;
    serde_json::from_str(raw).map_err(|_| Error::Conflict)
}

/// A retry may retrieve a refusal. Only an allowed proposal may reach the worker.
pub(super) fn validate(
    c: &Connection,
    t: &Task,
    scope: &Scope,
    binding: &str,
) -> Result<ReportAudit> {
    let stored = parse(binding)?;
    let current = expected(c, t, scope, stored.nonce.clone(), stored.audit.mock)?;
    if stored != current {
        return Err(Error::Conflict);
    }
    Ok(stored.audit)
}

// Read the original decision even if the active scope has since changed.
// The enclosing task supplies the independently committed execution outcome.
pub(super) fn saved(c: &Connection, id: i64) -> Result<Option<ReportAudit>> {
    let binding: Option<String> = c
        .query_row(
            "SELECT binding FROM local_plan WHERE task_id=?1 AND binding GLOB 'report:*'",
            [id],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(binding) = binding {
        let audit = parse(&binding)?.audit;
        if audit.task_id != id {
            return Err(Error::Conflict);
        }
        return Ok(Some(audit));
    }
    Ok(None)
}

pub(super) fn annotate(c: &Connection, mut t: Task) -> Result<Task> {
    t.report = saved(c, t.id)?;
    Ok(t)
}
