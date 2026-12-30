use std::sync::Arc;

use aegis_db::{
    AegisStore, AgentRunRecord, AuditLogRecord, DbError, TaskRecord, TaskTransitionInput,
};
use aegis_domain::TaskStatus;
use aegis_hermes::{
    HermesDelegationRequest, HermesError, HermesRunSnapshot, HermesRunStatus, HermesRuntime,
    DEFAULT_MAX_OUTPUT_BYTES, HERMES_CONTRACT_VERSION_V1,
};
use chrono::{DateTime, Utc};
use serde::Serialize;
use serde_json::json;
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum DelegationError {
    #[error("forbidden")]
    Forbidden,
    #[error("not found")]
    NotFound,
    #[error("task cannot be delegated in current state: {0}")]
    InvalidState(String),
    #[error("hermes runtime error: {0}")]
    Hermes(#[from] HermesError),
    #[error("storage error: {0}")]
    Storage(DbError),
}

impl From<DbError> for DelegationError {
    fn from(err: DbError) -> Self {
        match err {
            DbError::Forbidden => Self::Forbidden,
            DbError::NotFound => Self::NotFound,
            DbError::Conflict(msg) => Self::InvalidState(msg),
            other => Self::Storage(other),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct DelegationOutcome {
    pub task: TaskRecord,
    pub agent_run: AgentRunRecord,
    pub snapshot: Option<HermesRunSnapshot>,
}

pub struct DelegationService {
    store: Arc<dyn AegisStore>,
    hermes: Arc<dyn HermesRuntime>,
}

impl DelegationService {
    pub fn new(store: Arc<dyn AegisStore>, hermes: Arc<dyn HermesRuntime>) -> Self {
        Self { store, hermes }
    }

    pub async fn delegate_queued_task(
        &self,
        user_id: Uuid,
        task_id: Uuid,
        allowed_capabilities: Vec<String>,
        workspace_scope: Option<String>,
        now: DateTime<Utc>,
    ) -> Result<DelegationOutcome, DelegationError> {
        let task = self.store.get_task(task_id, user_id).await?;
        if task.status != TaskStatus::Queued {
            return Err(DelegationError::InvalidState(format!(
                "task must be QUEUED before delegation (got {:?})",
                task.status
            )));
        }

        // Persist RUNNING state before external delegation (RULE-012).
        let running_task = self
            .store
            .transition_task_with_event(TaskTransitionInput {
                task_id,
                user_id,
                expected_from: TaskStatus::Queued,
                next_status: TaskStatus::Running,
                event_type: "task.delegating_hermes".to_string(),
                payload_json: json!({ "runtime": "hermes" }),
                progress_summary: Some("Delegating bounded work to Hermes".to_string()),
                now,
            })
            .await?;

        let req = HermesDelegationRequest {
            schema_version: HERMES_CONTRACT_VERSION_V1.to_string(),
            task_id: running_task.id,
            instruction: running_task.original_instruction.clone(),
            allowed_capabilities,
            workspace_scope,
            timeout_secs: 60,
            max_output_bytes: DEFAULT_MAX_OUTPUT_BYTES,
        };

        match self.hermes.start_run(req).await {
            Ok(snapshot) => {
                let run = self
                    .store
                    .record_agent_run(AgentRunRecord {
                        id: Uuid::now_v7(),
                        task_id,
                        runtime: "hermes".to_string(),
                        external_run_id: Some(snapshot.external_run_id.clone()),
                        status: format!("{:?}", snapshot.status).to_uppercase(),
                        error_code: snapshot.error_code.clone(),
                        started_at: Some(now),
                        ended_at: Some(Utc::now()),
                        created_at: now,
                    })
                    .await?;

                // Hermes output is untrusted evidence, never proof of completion (RULE-031).
                let (next_status, event_type, summary) = match snapshot.status {
                    HermesRunStatus::Completed => (
                        TaskStatus::Verifying,
                        "task.hermes_completed_awaiting_verification",
                        "Hermes finished; independent verification required",
                    ),
                    HermesRunStatus::Accepted | HermesRunStatus::Running => (
                        TaskStatus::Running,
                        "task.hermes_running",
                        "Hermes run in progress",
                    ),
                    HermesRunStatus::Cancelled => (
                        TaskStatus::Cancelled,
                        "task.hermes_cancelled",
                        "Hermes run cancelled",
                    ),
                    HermesRunStatus::Failed | HermesRunStatus::TimedOut => (
                        TaskStatus::VerificationRequired,
                        "task.hermes_failed",
                        "Hermes run did not succeed; reconciliation required",
                    ),
                };

                let final_task = if next_status == TaskStatus::Running {
                    running_task
                } else {
                    self.store
                        .transition_task_with_event(TaskTransitionInput {
                            task_id,
                            user_id,
                            expected_from: TaskStatus::Running,
                            next_status,
                            event_type: event_type.to_string(),
                            payload_json: json!({
                                "external_run_id": snapshot.external_run_id,
                                "hermes_status": snapshot.status,
                            }),
                            progress_summary: Some(summary.to_string()),
                            now: Utc::now(),
                        })
                        .await?
                };

                Ok(DelegationOutcome {
                    task: final_task,
                    agent_run: run,
                    snapshot: Some(snapshot),
                })
            }
            Err(err) => {
                let code = match &err {
                    HermesError::NotConfigured => "HERMES_NOT_CONFIGURED",
                    HermesError::Unavailable => "HERMES_UNAVAILABLE",
                    HermesError::Timeout => "HERMES_TIMEOUT",
                    HermesError::MalformedOutput(_) => "HERMES_MALFORMED_OUTPUT",
                    HermesError::Rejected(_) => "HERMES_REJECTED",
                };
                let run = self
                    .store
                    .record_agent_run(AgentRunRecord {
                        id: Uuid::now_v7(),
                        task_id,
                        runtime: "hermes".to_string(),
                        external_run_id: None,
                        status: "FAILED".to_string(),
                        error_code: Some(code.to_string()),
                        started_at: Some(now),
                        ended_at: Some(Utc::now()),
                        created_at: now,
                    })
                    .await?;

                let reconciled = self
                    .store
                    .transition_task_with_event(TaskTransitionInput {
                        task_id,
                        user_id,
                        expected_from: TaskStatus::Running,
                        next_status: TaskStatus::VerificationRequired,
                        event_type: "task.hermes_error".to_string(),
                        payload_json: json!({ "error_code": code }),
                        progress_summary: Some("Hermes delegation failed cleanly".to_string()),
                        now: Utc::now(),
                    })
                    .await?;

                let _ = self
                    .store
                    .record_audit(AuditLogRecord {
                        id: Uuid::now_v7(),
                        user_id: Some(user_id),
                        device_id: reconciled.device_id,
                        action: "hermes.delegate".to_string(),
                        target_ref: Some(run.id.to_string()),
                        outcome: code.to_string(),
                        created_at: Utc::now(),
                    })
                    .await;

                Ok(DelegationOutcome {
                    task: reconciled,
                    agent_run: run,
                    snapshot: None,
                })
            }
        }
    }

    pub async fn list_runs(
        &self,
        user_id: Uuid,
        task_id: Uuid,
    ) -> Result<Vec<AgentRunRecord>, DelegationError> {
        Ok(self.store.list_agent_runs(task_id, user_id).await?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tasks::{CreateTaskParams, TaskService};
    use aegis_db::InMemoryStore;
    use aegis_domain::RiskLevel;
    use aegis_gemini::{PlannedStep, StructuredTaskPlan};
    use async_trait::async_trait;

    struct FakeHermes {
        succeed: bool,
    }

    #[async_trait]
    impl HermesRuntime for FakeHermes {
        async fn health_check(&self) -> Result<(), HermesError> {
            Ok(())
        }
        async fn start_run(
            &self,
            _req: HermesDelegationRequest,
        ) -> Result<HermesRunSnapshot, HermesError> {
            if self.succeed {
                Ok(HermesRunSnapshot {
                    external_run_id: "hermes_run_42".to_string(),
                    status: HermesRunStatus::Completed,
                    summary: Some("Tests ran".to_string()),
                    evidence: Some(json!({"exit_code": 0})),
                    error_code: None,
                })
            } else {
                Err(HermesError::Timeout)
            }
        }
        async fn get_run_status(&self, id: &str) -> Result<HermesRunSnapshot, HermesError> {
            Ok(HermesRunSnapshot {
                external_run_id: id.to_string(),
                status: HermesRunStatus::Running,
                summary: None,
                evidence: None,
                error_code: None,
            })
        }
        async fn cancel_run(&self, id: &str) -> Result<HermesRunSnapshot, HermesError> {
            Ok(HermesRunSnapshot {
                external_run_id: id.to_string(),
                status: HermesRunStatus::Cancelled,
                summary: None,
                evidence: None,
                error_code: None,
            })
        }
    }

    fn low_plan() -> StructuredTaskPlan {
        StructuredTaskPlan {
            schema_version: "1.0".to_string(),
            intent_summary: "Run tests".to_string(),
            target_device_hint: None,
            required_capabilities: vec!["tests.run".to_string()],
            verification_strategy: "Exit code 0".to_string(),
            steps: vec![PlannedStep {
                sequence: 0,
                name: "Run tests".to_string(),
                action_type: "tests.run".to_string(),
                arguments: json!({"workspace": "aegis-ai"}),
                expected_outcome: "Pass".to_string(),
                risk_hint: RiskLevel::Low,
            }],
        }
    }

    #[tokio::test]
    async fn hermes_completion_moves_to_verifying_never_completed() {
        let store = Arc::new(InMemoryStore::default());
        let now = Utc::now();
        let user = store.ensure_single_user("owner", now).await.unwrap();
        let task_svc = TaskService::new(store.clone());
        let created = task_svc
            .create_and_plan_task(CreateTaskParams {
                user_id: user.id,
                session_id: None,
                device_id: None,
                instruction: "Run tests".to_string(),
                plan: low_plan(),
                idempotency_key: None,
                now,
            })
            .await
            .unwrap();
        assert_eq!(created.task.status, TaskStatus::Queued);

        let del = DelegationService::new(store.clone(), Arc::new(FakeHermes { succeed: true }));
        let out = del
            .delegate_queued_task(
                user.id,
                created.task.id,
                vec!["tests.run".into()],
                None,
                now,
            )
            .await
            .unwrap();

        assert_eq!(out.task.status, TaskStatus::Verifying);
        assert_eq!(
            out.agent_run.external_run_id.as_deref(),
            Some("hermes_run_42")
        );
    }

    #[tokio::test]
    async fn hermes_timeout_preserves_task_in_verification_required() {
        let store = Arc::new(InMemoryStore::default());
        let now = Utc::now();
        let user = store.ensure_single_user("owner", now).await.unwrap();
        let task_svc = TaskService::new(store.clone());
        let created = task_svc
            .create_and_plan_task(CreateTaskParams {
                user_id: user.id,
                session_id: None,
                device_id: None,
                instruction: "Run tests".to_string(),
                plan: low_plan(),
                idempotency_key: None,
                now,
            })
            .await
            .unwrap();

        let del = DelegationService::new(store, Arc::new(FakeHermes { succeed: false }));
        let out = del
            .delegate_queued_task(
                user.id,
                created.task.id,
                vec!["tests.run".into()],
                None,
                now,
            )
            .await
            .unwrap();
        assert_eq!(out.task.status, TaskStatus::VerificationRequired);
        assert_eq!(out.agent_run.error_code.as_deref(), Some("HERMES_TIMEOUT"));
    }
}
