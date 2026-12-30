use std::sync::Arc;

use crate::verifier::{verify_evidence, VerificationReport};
use aegis_db::{
    AegisStore, ApprovalRecord, AuditLogRecord, DbError, NewTaskInput, TaskEventRecord, TaskRecord,
    TaskTransitionInput,
};
use aegis_domain::{ApprovalStatus, RiskLevel, TaskStatus};
use aegis_gemini::{validate_plan, GeminiError, StructuredTaskPlan};
use aegis_policy::{compute_action_digest, evaluate_action, PolicyDecision};
use chrono::{DateTime, Duration, Utc};
use serde::Serialize;
use serde_json::json;
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum TaskError {
    #[error("invalid plan: {0}")]
    InvalidPlan(#[from] GeminiError),
    #[error("action rejected by policy: {0}")]
    PolicyDenied(String),
    #[error("forbidden")]
    Forbidden,
    #[error("not found")]
    NotFound,
    #[error("conflict: {0}")]
    Conflict(String),
    #[error("storage error: {0}")]
    Storage(DbError),
}

impl From<DbError> for TaskError {
    fn from(err: DbError) -> Self {
        match err {
            DbError::Forbidden => Self::Forbidden,
            DbError::NotFound => Self::NotFound,
            DbError::Conflict(msg) => Self::Conflict(msg),
            other => Self::Storage(other),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct TaskCreationOutcome {
    pub task: TaskRecord,
    pub created_new: bool,
    pub approval: Option<ApprovalRecord>,
}

pub struct CreateTaskParams {
    pub user_id: Uuid,
    pub session_id: Option<Uuid>,
    pub device_id: Option<Uuid>,
    pub instruction: String,
    pub plan: StructuredTaskPlan,
    pub idempotency_key: Option<String>,
    pub now: DateTime<Utc>,
}

pub struct VerifyTaskParams<'a> {
    pub user_id: Uuid,
    pub task_id: Uuid,
    pub action_type: &'a str,
    pub reported_success: bool,
    pub evidence: Option<&'a serde_json::Value>,
    pub warnings: Vec<String>,
    pub now: DateTime<Utc>,
}

pub struct TaskService {
    store: Arc<dyn AegisStore>,
    approval_ttl: Duration,
}

impl TaskService {
    pub fn new(store: Arc<dyn AegisStore>) -> Self {
        Self {
            store,
            approval_ttl: Duration::minutes(10),
        }
    }

    pub async fn create_and_plan_task(
        &self,
        params: CreateTaskParams,
    ) -> Result<TaskCreationOutcome, TaskError> {
        let CreateTaskParams {
            user_id,
            session_id,
            device_id,
            instruction,
            plan,
            idempotency_key,
            now,
        } = params;
        validate_plan(&plan)?;

        let mut highest_risk = RiskLevel::Low;
        let mut approval_step: Option<(String, serde_json::Value, String)> = None;

        for step in &plan.steps {
            let eval = evaluate_action(&step.action_type, step.risk_hint);
            match eval.decision {
                PolicyDecision::Deny => return Err(TaskError::PolicyDenied(eval.reason)),
                PolicyDecision::RequireApproval => {
                    if approval_step.is_none() {
                        approval_step = Some((
                            step.action_type.clone(),
                            step.arguments.clone(),
                            step.name.clone(),
                        ));
                    }
                }
                PolicyDecision::Allow => {}
            }
            highest_risk = match (highest_risk, eval.risk_level) {
                (RiskLevel::High, _) | (_, RiskLevel::High) => RiskLevel::High,
                (RiskLevel::Medium, _) | (_, RiskLevel::Medium) => RiskLevel::Medium,
                _ => RiskLevel::Low,
            };
        }

        let plan_json = serde_json::to_value(&plan).ok();
        let (task, created_new) = self
            .store
            .create_task_idempotent(
                NewTaskInput {
                    user_id,
                    session_id,
                    device_id,
                    original_instruction: instruction,
                    plan_json,
                    plan_version: Some(plan.schema_version.clone()),
                    risk_level: Some(highest_risk),
                    idempotency_key,
                },
                now,
            )
            .await?;

        if !created_new {
            return Ok(TaskCreationOutcome {
                task,
                created_new: false,
                approval: None,
            });
        }

        let task = self
            .store
            .transition_task_with_event(TaskTransitionInput {
                task_id: task.id,
                user_id,
                expected_from: TaskStatus::Created,
                next_status: TaskStatus::Understanding,
                event_type: "task.understanding".to_string(),
                payload_json: json!({ "status": "UNDERSTANDING" }),
                progress_summary: Some("Interpreting task".to_string()),
                now,
            })
            .await?;

        let task = self
            .store
            .transition_task_with_event(TaskTransitionInput {
                task_id: task.id,
                user_id,
                expected_from: TaskStatus::Understanding,
                next_status: TaskStatus::Planned,
                event_type: "task.planned".to_string(),
                payload_json: json!({ "status": "PLANNED", "risk_level": highest_risk }),
                progress_summary: Some(plan.intent_summary.clone()),
                now,
            })
            .await?;

        if let Some((action_type, arguments, step_name)) = approval_step {
            let digest = compute_action_digest(task.id, device_id, &action_type, &arguments);
            let approval = ApprovalRecord {
                id: Uuid::now_v7(),
                task_id: task.id,
                action_id: format!("act_{}", Uuid::now_v7().simple()),
                user_id,
                status: ApprovalStatus::Pending,
                action_summary: format!("{step_name} ({action_type})"),
                action_digest: digest,
                expires_at: now + self.approval_ttl,
                decided_at: None,
                created_at: now,
            };
            let approval = self.store.create_approval(approval).await?;
            let task = self
                .store
                .transition_task_with_event(TaskTransitionInput {
                    task_id: task.id,
                    user_id,
                    expected_from: TaskStatus::Planned,
                    next_status: TaskStatus::AwaitingApproval,
                    event_type: "task.awaiting_approval".to_string(),
                    payload_json: json!({
                        "approval_id": approval.id,
                        "action_id": approval.action_id
                    }),
                    progress_summary: Some("Awaiting explicit user approval".to_string()),
                    now,
                })
                .await?;

            self.store
                .record_audit(AuditLogRecord {
                    id: Uuid::now_v7(),
                    user_id: Some(user_id),
                    device_id,
                    action: "task.approval_requested".to_string(),
                    target_ref: Some(approval.id.to_string()),
                    outcome: "pending".to_string(),
                    created_at: now,
                })
                .await?;

            return Ok(TaskCreationOutcome {
                task,
                created_new: true,
                approval: Some(approval),
            });
        }

        let task = self
            .store
            .transition_task_with_event(TaskTransitionInput {
                task_id: task.id,
                user_id,
                expected_from: TaskStatus::Planned,
                next_status: TaskStatus::Queued,
                event_type: "task.queued".to_string(),
                payload_json: json!({ "status": "QUEUED" }),
                progress_summary: Some("Queued for execution".to_string()),
                now,
            })
            .await?;

        Ok(TaskCreationOutcome {
            task,
            created_new: true,
            approval: None,
        })
    }

    pub async fn decide_approval(
        &self,
        user_id: Uuid,
        approval_id: Uuid,
        expected_digest: Option<&str>,
        approve: bool,
        now: DateTime<Utc>,
    ) -> Result<(ApprovalRecord, TaskRecord), TaskError> {
        let approval = self
            .store
            .decide_approval(approval_id, user_id, expected_digest, approve, now)
            .await?;

        let (next_status, event_type, summary) = if approve {
            (
                TaskStatus::Queued,
                "task.approved_and_queued",
                "Approved and queued",
            )
        } else {
            (
                TaskStatus::Cancelled,
                "task.approval_rejected",
                "Cancelled after approval rejection",
            )
        };

        let task = self
            .store
            .transition_task_with_event(TaskTransitionInput {
                task_id: approval.task_id,
                user_id,
                expected_from: TaskStatus::AwaitingApproval,
                next_status,
                event_type: event_type.to_string(),
                payload_json: json!({ "approval_id": approval.id, "approved": approve }),
                progress_summary: Some(summary.to_string()),
                now,
            })
            .await?;

        self.store
            .record_audit(AuditLogRecord {
                id: Uuid::now_v7(),
                user_id: Some(user_id),
                device_id: task.device_id,
                action: "approval.decided".to_string(),
                target_ref: Some(approval.id.to_string()),
                outcome: if approve { "approved" } else { "rejected" }.to_string(),
                created_at: now,
            })
            .await?;

        Ok((approval, task))
    }

    pub async fn cancel_task(
        &self,
        user_id: Uuid,
        task_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<TaskRecord, TaskError> {
        let current = self.store.get_task(task_id, user_id).await?;
        if current.status.is_terminal() {
            return Err(TaskError::Conflict(
                "cannot cancel a terminal task".to_string(),
            ));
        }

        let updated = self
            .store
            .transition_task_with_event(TaskTransitionInput {
                task_id,
                user_id,
                expected_from: current.status,
                next_status: TaskStatus::Cancelled,
                event_type: "task.cancelled".to_string(),
                payload_json: json!({ "previous_status": current.status }),
                progress_summary: Some("Cancelled by user".to_string()),
                now,
            })
            .await?;

        self.store
            .record_audit(AuditLogRecord {
                id: Uuid::now_v7(),
                user_id: Some(user_id),
                device_id: updated.device_id,
                action: "task.cancelled".to_string(),
                target_ref: Some(task_id.to_string()),
                outcome: "succeeded".to_string(),
                created_at: now,
            })
            .await?;

        Ok(updated)
    }

    pub async fn get_task(&self, user_id: Uuid, task_id: Uuid) -> Result<TaskRecord, TaskError> {
        Ok(self.store.get_task(task_id, user_id).await?)
    }

    pub async fn list_tasks(
        &self,
        user_id: Uuid,
        limit: usize,
        offset: usize,
    ) -> Result<Vec<TaskRecord>, TaskError> {
        Ok(self.store.list_tasks(user_id, limit, offset).await?)
    }

    pub async fn list_task_events(
        &self,
        user_id: Uuid,
        task_id: Uuid,
    ) -> Result<Vec<TaskEventRecord>, TaskError> {
        Ok(self.store.list_task_events(task_id, user_id).await?)
    }

    pub async fn list_pending_approvals(
        &self,
        user_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<Vec<ApprovalRecord>, TaskError> {
        Ok(self.store.list_pending_approvals(user_id, now).await?)
    }

    pub async fn reconcile_on_startup(&self, now: DateTime<Utc>) -> Result<usize, TaskError> {
        Ok(self.store.reconcile_transient_tasks(now).await?)
    }

    pub async fn verify_task(
        &self,
        params: VerifyTaskParams<'_>,
    ) -> Result<(TaskRecord, VerificationReport), TaskError> {
        let VerifyTaskParams {
            user_id,
            task_id,
            action_type,
            reported_success,
            evidence,
            warnings,
            now,
        } = params;
        let mut task = self.store.get_task(task_id, user_id).await?;
        if task.status == TaskStatus::Queued {
            task = self
                .store
                .transition_task_with_event(TaskTransitionInput {
                    task_id,
                    user_id,
                    expected_from: TaskStatus::Queued,
                    next_status: TaskStatus::Running,
                    event_type: "task.running".to_string(),
                    payload_json: json!({ "status": "RUNNING" }),
                    progress_summary: Some("Executing task".to_string()),
                    now,
                })
                .await?;
        }
        if task.status == TaskStatus::Running {
            task = self
                .store
                .transition_task_with_event(TaskTransitionInput {
                    task_id,
                    user_id,
                    expected_from: TaskStatus::Running,
                    next_status: TaskStatus::Verifying,
                    event_type: "task.verifying".to_string(),
                    payload_json: json!({ "status": "VERIFYING" }),
                    progress_summary: Some("Verifying execution evidence".to_string()),
                    now,
                })
                .await?;
        }
        if task.status != TaskStatus::Verifying {
            return Err(TaskError::Conflict(format!(
                "task must be VERIFYING to verify (got {:?})",
                task.status
            )));
        }

        let report = verify_evidence(action_type, reported_success, evidence, warnings);
        let next_status = report.outcome.to_task_status();
        let updated = self
            .store
            .transition_task_with_event(TaskTransitionInput {
                task_id,
                user_id,
                expected_from: TaskStatus::Verifying,
                next_status,
                event_type: "task.verified".to_string(),
                payload_json: json!({
                    "outcome": report.outcome,
                    "summary": report.summary,
                    "warnings": report.warnings,
                }),
                progress_summary: Some(report.summary.clone()),
                now,
            })
            .await?;

        self.store
            .record_audit(AuditLogRecord {
                id: Uuid::now_v7(),
                user_id: Some(user_id),
                device_id: updated.device_id,
                action: "task.verified".to_string(),
                target_ref: Some(task_id.to_string()),
                outcome: format!("{:?}", report.outcome).to_lowercase(),
                created_at: now,
            })
            .await?;

        Ok((updated, report))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aegis_db::InMemoryStore;
    use aegis_gemini::PlannedStep;

    fn plan_for(action_type: &str) -> StructuredTaskPlan {
        StructuredTaskPlan {
            schema_version: "1.0".to_string(),
            intent_summary: format!("Execute {action_type}"),
            target_device_hint: None,
            required_capabilities: vec![action_type.to_string()],
            verification_strategy: "Verify exit status".to_string(),
            steps: vec![PlannedStep {
                sequence: 0,
                name: "Step 1".to_string(),
                action_type: action_type.to_string(),
                arguments: json!({ "target": "demo" }),
                expected_outcome: "Success".to_string(),
                risk_hint: RiskLevel::Low,
            }],
        }
    }

    #[tokio::test]
    async fn idempotent_task_creation_and_approval_binding() {
        let store = Arc::new(InMemoryStore::default());
        let svc = TaskService::new(store.clone());
        let now = Utc::now();
        let user = store.ensure_single_user("owner", now).await.unwrap();

        let out1 = svc
            .create_and_plan_task(CreateTaskParams {
                user_id: user.id,
                session_id: None,
                device_id: None,
                instruction: "Launch app".to_string(),
                plan: plan_for("application.launch"),
                idempotency_key: Some("req-123".to_string()),
                now,
            })
            .await
            .unwrap();
        assert!(out1.created_new);
        assert_eq!(out1.task.status, TaskStatus::AwaitingApproval);
        let approval = out1.approval.unwrap();

        let out2 = svc
            .create_and_plan_task(CreateTaskParams {
                user_id: user.id,
                session_id: None,
                device_id: None,
                instruction: "Launch app".to_string(),
                plan: plan_for("application.launch"),
                idempotency_key: Some("req-123".to_string()),
                now,
            })
            .await
            .unwrap();
        assert!(!out2.created_new);
        assert_eq!(out2.task.id, out1.task.id);

        let mismatch = svc
            .decide_approval(user.id, approval.id, Some("tampered-digest"), true, now)
            .await
            .unwrap_err();
        assert!(matches!(mismatch, TaskError::Conflict(_)));

        let (_, queued_task) = svc
            .decide_approval(
                user.id,
                approval.id,
                Some(&approval.action_digest),
                true,
                now,
            )
            .await
            .unwrap();
        assert_eq!(queued_task.status, TaskStatus::Queued);

        let recovered = svc.reconcile_on_startup(now).await.unwrap();
        assert_eq!(recovered, 1);
        let after = svc.get_task(user.id, queued_task.id).await.unwrap();
        assert_eq!(after.status, TaskStatus::VerificationRequired);
    }

    #[tokio::test]
    async fn m10_security_negative_paths_enforced() {
        let store = Arc::new(InMemoryStore::default());
        let svc = TaskService::new(store.clone());
        let now = Utc::now();
        let owner = store.ensure_single_user("owner", now).await.unwrap();
        let attacker = store.ensure_single_user("attacker", now).await.unwrap();

        let created = svc
            .create_and_plan_task(CreateTaskParams {
                user_id: owner.id,
                session_id: None,
                device_id: None,
                instruction: "Launch app".to_string(),
                plan: plan_for("application.launch"),
                idempotency_key: None,
                now,
            })
            .await
            .unwrap();
        let approval = created.approval.unwrap();

        // 1. Cross-user access denied on task and approval
        assert!(matches!(
            svc.get_task(attacker.id, created.task.id)
                .await
                .unwrap_err(),
            TaskError::Forbidden
        ));
        assert!(matches!(
            svc.decide_approval(
                attacker.id,
                approval.id,
                Some(&approval.action_digest),
                true,
                now
            )
            .await
            .unwrap_err(),
            TaskError::Forbidden
        ));

        // 2. Expired approval is rejected and cannot queue the task
        let expired_time = now + Duration::minutes(15);
        assert!(matches!(
            svc.decide_approval(
                owner.id,
                approval.id,
                Some(&approval.action_digest),
                true,
                expired_time
            )
            .await
            .unwrap_err(),
            TaskError::Conflict(_)
        ));
        let still_waiting = svc.get_task(owner.id, created.task.id).await.unwrap();
        assert_eq!(still_waiting.status, TaskStatus::AwaitingApproval);

        // 3. Disallowed action_type fails closed at policy boundary
        let denied = svc
            .create_and_plan_task(CreateTaskParams {
                user_id: owner.id,
                session_id: None,
                device_id: None,
                instruction: "Run shell".to_string(),
                plan: plan_for("shell.exec"),
                idempotency_key: None,
                now,
            })
            .await
            .unwrap_err();
        assert!(matches!(denied, TaskError::InvalidPlan(_)));
    }
}
