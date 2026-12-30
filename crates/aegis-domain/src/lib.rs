use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const SCHEMA_VERSION_V1: &str = "1.0";

/// Canonical task lifecycle states owned exclusively by Aegis Core.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TaskStatus {
    Created,
    Understanding,
    Planned,
    AwaitingApproval,
    Queued,
    Running,
    Paused,
    Verifying,
    Completed,
    CompletedWithWarnings,
    VerificationRequired,
    Failed,
    Cancelled,
}

impl TaskStatus {
    /// Returns true if the task has reached a terminal state.
    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::Completed
                | Self::CompletedWithWarnings
                | Self::VerificationRequired
                | Self::Failed
                | Self::Cancelled
        )
    }

    /// Validates canonical state transitions per Rules.md (RULE-010, RULE-011).
    pub fn can_transition_to(self, next: Self) -> bool {
        use TaskStatus::*;
        matches!(
            (self, next),
            (Created, Understanding | Failed | Cancelled)
                | (Understanding, Planned | Failed | Cancelled)
                | (Planned, AwaitingApproval | Queued | Failed | Cancelled)
                | (AwaitingApproval, Queued | Failed | Cancelled)
                | (Queued, Running | Cancelled | Failed)
                | (
                    Running,
                    Paused | Verifying | VerificationRequired | Failed | Cancelled
                )
                | (Paused, Running | Cancelled | Failed)
                | (
                    Verifying,
                    Completed | CompletedWithWarnings | VerificationRequired | Failed | Cancelled
                )
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum StepStatus {
    Pending,
    Queued,
    Sent,
    Started,
    Running,
    Succeeded,
    Failed,
    CancelRequested,
    Cancelled,
    Skipped,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ApprovalStatus {
    Pending,
    Approved,
    Rejected,
    Expired,
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DeviceStatus {
    Pending,
    Online,
    Offline,
    Revoked,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CallStatus {
    CallNotRequested,
    CallPending,
    Calling,
    CallConnected,
    CallCompleted,
    CallFailed,
    CallCancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RiskLevel {
    Low,
    Medium,
    High,
}

/// Cross-process contract metadata required by TechSpec §5.2 and RULE-004.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContractMeta {
    pub schema_version: String,
    pub request_id: Uuid,
    pub correlation_id: Uuid,
    pub task_id: Option<Uuid>,
    pub device_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub deadline_at: Option<DateTime<Utc>>,
    pub idempotency_key: Option<String>,
}

/// Stable error codes defined in TechSpec §16.2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCode {
    AuthRequired,
    PermissionDenied,
    DeviceOffline,
    DeviceCapabilityUnavailable,
    ApprovalRequired,
    ApprovalExpired,
    ProviderRateLimited,
    ProviderUnavailable,
    AgentTimeout,
    ActionRejectedByPolicy,
    ActionExecutionFailed,
    VerificationFailed,
    TaskStateConflict,
    SchemaVersionUnsupported,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErrorEnvelope {
    pub schema_version: String,
    pub error: ErrorDetail,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErrorDetail {
    pub code: ErrorCode,
    pub message: String,
    pub request_id: String,
    pub retryable: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_task_transitions_enforce_lifecycle() {
        assert!(TaskStatus::Created.can_transition_to(TaskStatus::Understanding));
        assert!(TaskStatus::Running.can_transition_to(TaskStatus::Verifying));
        assert!(TaskStatus::Verifying.can_transition_to(TaskStatus::Completed));
        assert!(!TaskStatus::Created.can_transition_to(TaskStatus::Completed));
        assert!(!TaskStatus::Completed.can_transition_to(TaskStatus::Running));
        assert!(TaskStatus::Completed.is_terminal());
        assert!(!TaskStatus::Running.is_terminal());
    }
}
