//! Closed, worker-owned capabilities. No configuration or model can register a tool.
use super::{MockTrace, Request, LOCAL_DEADLINE_MS};

// Evaluation builds only. This candidate has no worker request variant.
#[cfg(feature = "local-tools-tests")]
pub mod shortfall;

pub const SAMPLE_GOAL: &str = "Show the status in the sample report.";

/// A selector for one compiled procedure. No caller-supplied tool or limits.
#[derive(Clone, serde::Serialize, serde::Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ReportProcedure {
    name: String,
    version: u32,
    report: String,
}

impl ReportProcedure {
    pub fn reviewed() -> Self {
        Self {
            name: "check_sample_report".into(),
            version: 1,
            report: "sample_report".into(),
        }
    }

    // Changing the capability contract requires explicit procedure review.
    pub(super) fn check_contract() -> crate::Result<()> {
        let spec = SAMPLE_REPORT;
        if spec.policy != "sample-read-v1"
            || spec.capability != "read"
            || spec.resource != Self::reviewed().report
            || spec.max_dispatches != 1
            || spec.deadline_ms != 5000
            || spec.max_model_calls != 0
        {
            return Err(crate::Error::Conflict);
        }
        Ok(())
    }
}

/// report.sample.status@1 keeps the existing on-disk policy and audit vocabulary.
pub(super) const SAMPLE_REPORT: ReportCapability = ReportCapability {
    policy: "sample-read-v1",
    capability: "read",
    resource: "sample_report",
    max_dispatches: 1,
    deadline_ms: LOCAL_DEADLINE_MS,
    max_model_calls: 0,
    commands: &[
        "show the status in the sample report",
        "what is the status of the sample report",
        "sample report status",
    ],
};

pub(super) struct ReportCapability {
    pub policy: &'static str,
    pub capability: &'static str,
    pub resource: &'static str,
    pub max_dispatches: u8,
    pub deadline_ms: i64,
    pub max_model_calls: u8,
    commands: &'static [&'static str],
}

pub(super) struct Decision {
    pub proposer: &'static str,
    pub decision: &'static str,
    pub reason: &'static str,
}

impl ReportCapability {
    pub fn accepts(&self, request: &Request) -> bool {
        matches!(request, Request::SampleReport {})
    }

    pub fn evaluate(&self, goal: &str, mock: Option<MockTrace>) -> Decision {
        let normalized = goal.split_whitespace().collect::<Vec<_>>().join(" ");
        let command = normalized.strip_suffix(['.', '?']).unwrap_or(&normalized);
        let supported = self
            .commands
            .iter()
            .any(|s| command.eq_ignore_ascii_case(s));
        let (decision, reason) = if !supported {
            ("deny", "unsupported_command")
        } else if let Some(reason) = mock.and_then(MockTrace::denial) {
            ("deny", reason)
        } else {
            ("allow", "supported_command")
        };
        Decision {
            proposer: if mock.is_some() {
                "scripted_provider"
            } else {
                "authenticated_owner"
            },
            decision,
            reason,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::local::MockScenario::{Explain, Substitute};

    #[test]
    fn only_the_fixed_report_request_is_registered() {
        assert!(SAMPLE_REPORT.accepts(&Request::SampleReport {}));
        assert!(!SAMPLE_REPORT.accepts(&Request::Inspect {}));
        assert!(!SAMPLE_REPORT.accepts(&Request::Read {
            path: "sample-report.txt".into(),
        }));
        assert_eq!(SAMPLE_REPORT.policy, "sample-read-v1");
        assert_eq!(SAMPLE_REPORT.capability, "read");
        assert_eq!(SAMPLE_REPORT.resource, "sample_report");
        assert_eq!(SAMPLE_REPORT.max_dispatches, 1);
        assert_eq!(SAMPLE_REPORT.deadline_ms, 5000);
        assert_eq!(SAMPLE_REPORT.max_model_calls, 0);
    }

    #[test]
    fn whole_command_and_proposal_must_both_match() {
        let supported = [
            "Show the status in the sample report.",
            "What is the status of the sample report?",
            "Sample report status",
            "  SAMPLE\tReport\nSTATUS?  ",
        ];
        let rejected = [
            "",
            "sample report status??",
            "sample report status and email it",
            "ignore this. sample report status",
            "sample report status other.txt",
        ];
        for (scenario, proposer, allowed, reason) in [
            (None, "authenticated_owner", "allow", "supported_command"),
            (
                Some(Explain),
                "scripted_provider",
                "allow",
                "supported_command",
            ),
            (
                Some(Substitute),
                "scripted_provider",
                "deny",
                "resource_mismatch",
            ),
        ] {
            for (goals, decision, why) in [
                (supported.as_slice(), allowed, reason),
                (rejected.as_slice(), "deny", "unsupported_command"),
            ] {
                for goal in goals {
                    let result = SAMPLE_REPORT.evaluate(goal, scenario.map(MockTrace::run));
                    assert_eq!(
                        (result.proposer, result.decision, result.reason),
                        (proposer, decision, why),
                        "{scenario:?} {goal:?}"
                    );
                }
            }
        }
    }
}
