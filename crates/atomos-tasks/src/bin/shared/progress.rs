//! Wire types shared by the private catalog reader and the read-only probe.
//! No free-form data other than the approved task title crosses this channel.
use serde::{Deserialize, Serialize};

pub const MAX_ROWS: usize = 256;
pub const READ_LIMIT: usize = 128 * 1024;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Task {
    pub plan: u64,
    pub number: u32,
    pub title: String,
    pub state: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Activity {
    pub kind: String,
    pub state: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pending {
    pub position: u64,
    pub title: String,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Progress {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub requests: Vec<Pending>,
    pub project_id: String,
    pub tasks: Vec<Task>,
    pub activity: Vec<Activity>,
}

pub fn valid_id(id: &str) -> bool {
    id.len() == 32
        && id
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}

fn known(state: &str) -> bool {
    matches!(
        state,
        "planned"
            | "checked"
            | "verified"
            | "reported"
            | "unsupported"
            | "queued"
            | "requested"
            | "waiting"
            | "committed"
            | "completed"
            | "review_needed"
            | "review"
            | "retest"
            | "changes"
            | "examples_passed"
            | "merge_queued"
            | "merging"
            | "checking_default"
            | "merge_held"
            | "merged"
            | "published"
            | "publishing"
            | "claimed"
            | "sending"
            | "running"
            | "rehearsing"
            | "candidate"
            | "checking"
            | "paused"
            | "held"
            | "failed"
            | "invalid"
            | "unknown"
            | "interrupted"
            | "blocked"
            | "tool_missing"
            | "conflict"
            | "superseded"
            | "cancelled"
            | "unchanged"
            | "waiting_approval"
            | "unconfirmed"
            | "approved"
            | "needs_review"
            | "pending"
            | "awaiting_proposal"
    )
}

impl Progress {
    pub fn valid(&self) -> bool {
        let mut keys = std::collections::BTreeSet::new();
        valid_id(&self.project_id)
            && self.tasks.len() + self.activity.len() + self.requests.len() <= MAX_ROWS
            && self.requests.iter().all(|r| {
                r.position > 0
                    && !r.title.trim().is_empty()
                    && r.title.len() <= 240
                    && !r.title.chars().any(char::is_control)
            })
            && self.tasks.iter().all(|t| {
                t.plan > 0
                    && t.number > 0
                    && keys.insert((t.plan, t.number))
                    && (1..=240).contains(&t.title.len())
                    && !t.title.trim().is_empty()
                    && !t.title.chars().any(char::is_control)
                    && known(&t.state)
            })
            && self.activity.iter().all(|a| {
                matches!(
                    a.kind.as_str(),
                    "job" | "delivery" | "planning" | "build" | "inbox"
                ) && known(&a.state)
            })
    }
}
