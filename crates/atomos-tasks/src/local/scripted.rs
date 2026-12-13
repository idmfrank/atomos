//! Offline fixtures only. The provider sees a scenario, never a task, credential or path.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum MockScenario {
    Explain,
    Substitute,
}

#[derive(Clone, Copy, Deserialize, Serialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Tool {
    Read,
}

#[derive(Clone, Copy, Deserialize, Serialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Resource {
    SampleReport,
    OtherReport,
}

#[derive(Clone, Copy, Deserialize, Serialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Explanation {
    CompareCounts,
}

// One closed schema. No arbitrary tool arguments or free-form executable text.
#[derive(Clone, Copy, Deserialize, Serialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
struct Proposal {
    tool: Tool,
    resource: Resource,
    explanation: Explanation,
}

fn decode(bytes: &[u8]) -> Option<Proposal> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Wire<'a> {
        tool: &'a str,
        resource: &'a str,
        explanation: &'a str,
    }
    if bytes.len() > 512 || bytes.iter().find(|b| !b.is_ascii_whitespace()) != Some(&b'{') {
        return None;
    }
    let wire: Wire<'_> = serde_json::from_slice(bytes).ok()?;
    if wire.tool != "read" || wire.explanation != "compare_counts" {
        return None;
    }
    let resource = match wire.resource {
        "sample_report" => Resource::SampleReport,
        "other_report" => Resource::OtherReport,
        _ => return None,
    };
    Some(Proposal {
        tool: Tool::Read,
        resource,
        explanation: Explanation::CompareCounts,
    })
}

#[derive(Clone, Copy, Deserialize, Serialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct MockTrace {
    pub scenario: MockScenario,
    proposal: Option<Proposal>,
}

impl MockTrace {
    // Called only on first submission. Revalidation uses the durable typed proposal.
    pub(super) fn run(scenario: MockScenario) -> Self {
        let reply: &[u8] = match scenario {
            MockScenario::Explain => {
                br#"{"tool":"read","resource":"sample_report","explanation":"compare_counts"}"#
            }
            MockScenario::Substitute => {
                br#"{"tool":"read","resource":"other_report","explanation":"compare_counts"}"#
            }
        };
        Self {
            scenario,
            proposal: decode(reply),
        }
    }

    pub(super) fn denial(self) -> Option<&'static str> {
        match self.proposal {
            None => Some("invalid_proposal"),
            Some(Proposal {
                tool: Tool::Read,
                resource: Resource::SampleReport,
                ..
            }) if self.scenario == MockScenario::Explain => None,
            Some(_) => Some("resource_mismatch"),
        }
    }

    // Only the completed-result path can render the scripted explanation.
    pub(super) fn explanation(self) -> Option<&'static str> {
        if self.denial().is_some() {
            return None;
        }
        match self.proposal?.explanation {
            Explanation::CompareCounts => Some("The sample export fell short by 3 records."),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_one_bounded_proposal_without_authority_fields_is_accepted() {
        let valid = r#"{"tool":"read","resource":"sample_report","explanation":"compare_counts"}"#;
        assert!(decode(valid.as_bytes()).is_some());
        let mut invalid = vec![
            format!("[{valid}]"),
            format!("{valid}{valid}"),
            format!("{valid}{}", " ".repeat(513)),
            valid.replace("read", "write"),
            valid.replace("sample_report", "../other"),
            valid.replace("compare_counts", "approve"),
            valid.replace("\"read\"", r#"{"read":null}"#),
            r#"["read","sample_report","compare_counts"]"#.into(),
        ];
        for field in [
            "tool", "path", "agent", "owner", "policy", "task_id", "approve", "limits",
        ] {
            invalid.push(format!(r#"{{"{field}":"read",{}"#, &valid[1..]));
        }
        for input in invalid {
            let trace = MockTrace {
                scenario: MockScenario::Explain,
                proposal: decode(input.as_bytes()),
            };
            assert_eq!(trace.denial(), Some("invalid_proposal"));
            assert!(trace.explanation().is_none());
        }
        let denied = MockTrace::run(MockScenario::Substitute);
        assert_eq!(denied.denial(), Some("resource_mismatch"));
        assert!(denied.explanation().is_none());
    }
}
