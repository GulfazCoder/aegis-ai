use aegis_domain::TaskStatus;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum VerificationOutcome {
    Passed,
    PassedWithWarnings,
    InsufficientEvidence,
    Failed,
}

impl VerificationOutcome {
    pub fn to_task_status(self) -> TaskStatus {
        match self {
            Self::Passed => TaskStatus::Completed,
            Self::PassedWithWarnings => TaskStatus::CompletedWithWarnings,
            Self::InsufficientEvidence => TaskStatus::VerificationRequired,
            Self::Failed => TaskStatus::Failed,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerificationReport {
    pub outcome: VerificationOutcome,
    pub summary: String,
    pub warnings: Vec<String>,
}

/// Independent evidence-based verifier (RULE-014).
/// An agent's "succeeded = true" claim is never sufficient without matching evidence.
pub fn verify_evidence(
    action_type: &str,
    reported_success: bool,
    evidence: Option<&Value>,
    warnings: Vec<String>,
) -> VerificationReport {
    if !reported_success {
        return VerificationReport {
            outcome: VerificationOutcome::Failed,
            summary: format!("Action {action_type} reported failure."),
            warnings,
        };
    }

    let Some(ev) = evidence else {
        return VerificationReport {
            outcome: VerificationOutcome::InsufficientEvidence,
            summary: format!(
                "Action {action_type} claimed success without structured evidence; verification required."
            ),
            warnings,
        };
    };

    let evidence_valid = match action_type {
        "workspace.health" => ev.get("platform").and_then(|v| v.as_str()).is_some(),
        "workspace.list" => ev.get("entries").and_then(|v| v.as_array()).is_some(),
        "tests.run" => ev.get("exit_code").and_then(|v| v.as_i64()) == Some(0),
        _ => ev.is_object() && !ev.as_object().is_none_or(|m| m.is_empty()),
    };

    if !evidence_valid {
        return VerificationReport {
            outcome: VerificationOutcome::InsufficientEvidence,
            summary: format!("Evidence for {action_type} did not satisfy verification criteria."),
            warnings,
        };
    }

    if warnings.is_empty() {
        VerificationReport {
            outcome: VerificationOutcome::Passed,
            summary: format!("Verified {action_type} with structured evidence."),
            warnings,
        }
    } else {
        VerificationReport {
            outcome: VerificationOutcome::PassedWithWarnings,
            summary: format!("Verified {action_type} with non-blocking warnings."),
            warnings,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn rejects_false_completion_without_evidence() {
        let report = verify_evidence("workspace.health", true, None, vec![]);
        assert_eq!(report.outcome, VerificationOutcome::InsufficientEvidence);
        assert_eq!(
            report.outcome.to_task_status(),
            TaskStatus::VerificationRequired
        );
    }

    #[test]
    fn passes_when_structured_evidence_matches_capability() {
        let ev = json!({ "platform": "windows", "arch": "x86_64" });
        let report = verify_evidence("workspace.health", true, Some(&ev), vec![]);
        assert_eq!(report.outcome, VerificationOutcome::Passed);
        assert_eq!(report.outcome.to_task_status(), TaskStatus::Completed);
    }
}
