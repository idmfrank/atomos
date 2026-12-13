//! A report binding lives in the same transaction as its task and immutable request.
//! This is an attribution record, never a bearer token or a new login identity.
use super::{report_command, Scope};
use crate::{task, Error, Result, Task};
use atomos_tools::digest;
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::json;

const PREFIX: &str = "report:";
const POLICY: &str = "sample-read-v1";
pub(super) const DEADLINE_MS: i64 = 5000;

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
}

fn expected(c: &Connection, t: &Task, scope: &Scope, nonce: String) -> Result<Binding> {
    let owner: String = c.query_row(
        "SELECT owner FROM configuration WHERE singleton=1",
        [],
        |r| r.get(0),
    )?;
    let (decision, reason) = if report_command(&t.goal) {
        ("allow", "supported_command")
    } else {
        ("deny", "unsupported_command")
    };
    let identity = json!(["report-agent", owner, t.id, nonce]).to_string();
    let input = json!([t.submission_key, t.goal]).to_string();
    Ok(Binding {
        owner,
        scope: digest(scope.binding.as_bytes()),
        nonce,
        input: digest(input.as_bytes()),
        audit: ReportAudit {
            task_id: t.id,
            agent: digest(identity.as_bytes())[..32].to_owned(),
            proposer: "authenticated_owner".into(),
            policy: POLICY.into(),
            capability: "read".into(),
            resource: "sample_report".into(),
            max_dispatches: 1,
            deadline_ms: DEADLINE_MS,
            max_model_calls: 0,
            decision: decision.into(),
            reason: reason.into(),
        },
    })
}

pub(super) fn issue(c: &Connection, id: i64, scope: &Scope) -> Result<(String, bool)> {
    let nonce = c.query_row("SELECT lower(hex(randomblob(16)))", [], |r| r.get(0))?;
    let record = expected(c, &task(c, id)?, scope, nonce)?;
    let wire = serde_json::to_string(&record).map_err(|_| Error::Invalid)?;
    Ok((format!("{PREFIX}{wire}"), record.audit.decision == "allow"))
}

fn parse(binding: &str) -> Result<Binding> {
    let raw = binding.strip_prefix(PREFIX).ok_or(Error::Conflict)?;
    serde_json::from_str(raw).map_err(|_| Error::Conflict)
}

/// A retry may retrieve a refusal. Only an allowed proposal may reach the worker.
pub(super) fn validate(c: &Connection, t: &Task, scope: &Scope, binding: &str) -> Result<bool> {
    let stored = parse(binding)?;
    let current = expected(c, t, scope, stored.nonce.clone())?;
    if stored != current {
        return Err(Error::Conflict);
    }
    Ok(stored.audit.decision == "allow")
}

// Read the original decision even if the active scope has since changed.
// The enclosing task supplies the independently committed execution outcome.
pub(super) fn annotate(c: &Connection, mut t: Task) -> Result<Task> {
    let binding: Option<String> = c
        .query_row(
            "SELECT binding FROM local_plan WHERE task_id=?1 AND binding GLOB 'report:*'",
            [t.id],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(binding) = binding {
        let audit = parse(&binding)?.audit;
        if audit.task_id != t.id {
            return Err(Error::Conflict);
        }
        t.report = Some(audit);
    }
    Ok(t)
}
