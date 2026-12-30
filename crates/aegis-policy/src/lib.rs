use aegis_domain::RiskLevel;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PolicyDecision {
    Allow,
    RequireApproval,
    Deny,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicyEvaluation {
    pub risk_level: RiskLevel,
    pub decision: PolicyDecision,
    pub reason: String,
}

/// Conservative risk-based policy evaluation per Rules.md (RULE-052).
pub fn evaluate_default_policy(risk: RiskLevel) -> PolicyDecision {
    match risk {
        RiskLevel::Low => PolicyDecision::Allow,
        RiskLevel::Medium | RiskLevel::High => PolicyDecision::RequireApproval,
    }
}

/// Evaluates an action type independently of model-supplied risk hints (RULE-020, RULE-052).
/// Unknown action types fail closed (Deny).
pub fn evaluate_action(action_type: &str, model_risk_hint: RiskLevel) -> PolicyEvaluation {
    let base_risk = match action_type {
        "workspace.health" | "workspace.list" | "tests.run" => RiskLevel::Low,
        "application.launch" | "browser.workflow" => RiskLevel::Medium,
        _ => {
            return PolicyEvaluation {
                risk_level: RiskLevel::High,
                decision: PolicyDecision::Deny,
                reason: format!("unknown or disallowed action_type: {action_type}"),
            };
        }
    };

    // Model hints may only escalate risk, never downgrade it (RULE-020).
    let effective_risk = match (base_risk, model_risk_hint) {
        (RiskLevel::High, _) | (_, RiskLevel::High) => RiskLevel::High,
        (RiskLevel::Medium, _) | (_, RiskLevel::Medium) => RiskLevel::Medium,
        (RiskLevel::Low, RiskLevel::Low) => RiskLevel::Low,
    };

    let decision = evaluate_default_policy(effective_risk);
    PolicyEvaluation {
        risk_level: effective_risk,
        decision,
        reason: format!("policy evaluated {action_type} as {effective_risk:?}"),
    }
}

/// Computes an immutable SHA-256 digest binding an approval to the exact action,
/// device, task, and arguments (RULE-051).
pub fn compute_action_digest(
    task_id: Uuid,
    device_id: Option<Uuid>,
    action_type: &str,
    arguments: &Value,
) -> String {
    let canonical = serde_json::json!({
        "task_id": task_id,
        "device_id": device_id,
        "action_type": action_type,
        "arguments": arguments,
    });
    let mut hasher = Sha256::new();
    hasher.update(canonical.to_string().as_bytes());
    let digest = hasher.finalize();
    let mut out = String::with_capacity(digest.len() * 2);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(out, "{b:02x}");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn conservative_defaults_require_approval_for_medium_and_high() {
        assert_eq!(
            evaluate_default_policy(RiskLevel::Low),
            PolicyDecision::Allow
        );
        assert_eq!(
            evaluate_default_policy(RiskLevel::Medium),
            PolicyDecision::RequireApproval
        );
        assert_eq!(
            evaluate_default_policy(RiskLevel::High),
            PolicyDecision::RequireApproval
        );
    }

    #[test]
    fn model_hint_cannot_downgrade_medium_action_and_unknown_fails_closed() {
        let eval = evaluate_action("application.launch", RiskLevel::Low);
        assert_eq!(eval.risk_level, RiskLevel::Medium);
        assert_eq!(eval.decision, PolicyDecision::RequireApproval);

        let unknown = evaluate_action("shell.exec", RiskLevel::Low);
        assert_eq!(unknown.decision, PolicyDecision::Deny);
    }

    #[test]
    fn action_digest_changes_when_arguments_change() {
        let task_id = Uuid::now_v7();
        let d1 = compute_action_digest(task_id, None, "tests.run", &json!({"target": "a"}));
        let d2 = compute_action_digest(task_id, None, "tests.run", &json!({"target": "b"}));
        assert_ne!(d1, d2);
    }
}
