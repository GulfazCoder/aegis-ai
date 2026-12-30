pub mod postgres;

use std::collections::HashMap;
use std::sync::RwLock;

use aegis_device_protocol::{DeviceCapability, DevicePlatform};
use aegis_domain::{DeviceStatus, RiskLevel, TaskStatus};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;
use uuid::Uuid;

pub use aegis_domain::ApprovalStatus;

#[derive(Debug, Error)]
pub enum DbError {
    #[error("database not configured")]
    NotConfigured,
    #[error("record not found")]
    NotFound,
    #[error("ownership or authorization check failed")]
    Forbidden,
    #[error("conflict: {0}")]
    Conflict(String),
    #[error("database query error: {0}")]
    Query(String),
    #[error("migration error: {0}")]
    Migration(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DbHealth {
    Unconfigured,
    Ready,
}

pub fn check_configured(database_url: Option<&str>) -> DbHealth {
    match database_url {
        Some(url) if !url.is_empty() => DbHealth::Ready,
        _ => DbHealth::Unconfigured,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ClientType {
    Desktop,
    Android,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserRecord {
    pub id: Uuid,
    pub username: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionRecord {
    pub id: Uuid,
    pub user_id: Uuid,
    pub client_type: ClientType,
    pub token_hash: String,
    pub created_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub revoked_at: Option<DateTime<Utc>>,
    pub last_seen_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MessageRecord {
    pub id: Uuid,
    pub session_id: Uuid,
    pub role: String,
    pub content: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditLogRecord {
    pub id: Uuid,
    pub user_id: Option<Uuid>,
    pub device_id: Option<Uuid>,
    pub action: String,
    pub target_ref: Option<String>,
    pub outcome: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskRecord {
    pub id: Uuid,
    pub user_id: Uuid,
    pub session_id: Option<Uuid>,
    pub device_id: Option<Uuid>,
    pub original_instruction: String,
    pub status: TaskStatus,
    pub plan_json: Option<Value>,
    pub plan_version: Option<String>,
    pub risk_level: Option<RiskLevel>,
    pub idempotency_key: Option<String>,
    pub progress_summary: Option<String>,
    pub failure_code: Option<String>,
    pub failure_message: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskEventRecord {
    pub id: Uuid,
    pub task_id: Uuid,
    pub event_type: String,
    pub payload_json: Value,
    pub sequence_no: i64,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApprovalRecord {
    pub id: Uuid,
    pub task_id: Uuid,
    pub action_id: String,
    pub user_id: Uuid,
    pub status: ApprovalStatus,
    pub action_summary: String,
    pub action_digest: String,
    pub expires_at: DateTime<Utc>,
    pub decided_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentRunRecord {
    pub id: Uuid,
    pub task_id: Uuid,
    pub runtime: String,
    pub external_run_id: Option<String>,
    pub status: String,
    pub error_code: Option<String>,
    pub started_at: Option<DateTime<Utc>>,
    pub ended_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceRecord {
    pub id: Uuid,
    pub user_id: Uuid,
    pub name: String,
    pub platform: DevicePlatform,
    pub os_version: Option<String>,
    pub agent_version: String,
    pub status: DeviceStatus,
    pub last_seen_at: Option<DateTime<Utc>>,
    pub revoked_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct PairingChallengeRecord {
    pub id: Uuid,
    pub device_id: Uuid,
    pub user_id: Uuid,
    pub challenge_hash: String,
    pub expires_at: DateTime<Utc>,
    pub used_at: Option<DateTime<Utc>>,
}

pub struct CompletePairingInput {
    pub device_id: Uuid,
    pub challenge_hash: String,
    pub agent_version: String,
    pub os_version: Option<String>,
    pub device_token_hash: String,
    pub capabilities: Vec<DeviceCapability>,
    pub now: DateTime<Utc>,
}

pub struct NewTaskInput {
    pub user_id: Uuid,
    pub session_id: Option<Uuid>,
    pub device_id: Option<Uuid>,
    pub original_instruction: String,
    pub plan_json: Option<Value>,
    pub plan_version: Option<String>,
    pub risk_level: Option<RiskLevel>,
    pub idempotency_key: Option<String>,
}

pub struct TaskTransitionInput {
    pub task_id: Uuid,
    pub user_id: Uuid,
    pub expected_from: TaskStatus,
    pub next_status: TaskStatus,
    pub event_type: String,
    pub payload_json: Value,
    pub progress_summary: Option<String>,
    pub now: DateTime<Utc>,
}

/// Repository abstraction for M1 identity/messages and M3 tasks/events/approvals.
#[async_trait]
pub trait AegisStore: Send + Sync {
    async fn ensure_single_user(
        &self,
        username: &str,
        now: DateTime<Utc>,
    ) -> Result<UserRecord, DbError>;
    async fn get_user(&self, user_id: Uuid) -> Result<UserRecord, DbError>;
    async fn create_session(
        &self,
        user_id: Uuid,
        client_type: ClientType,
        token_hash: String,
        expires_at: DateTime<Utc>,
        now: DateTime<Utc>,
    ) -> Result<SessionRecord, DbError>;
    async fn find_active_session_by_hash(
        &self,
        token_hash: &str,
        now: DateTime<Utc>,
    ) -> Result<SessionRecord, DbError>;
    async fn rotate_session(
        &self,
        old_session_id: Uuid,
        new_token_hash: String,
        new_expires_at: DateTime<Utc>,
        now: DateTime<Utc>,
    ) -> Result<SessionRecord, DbError>;
    async fn revoke_session(
        &self,
        session_id: Uuid,
        user_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<(), DbError>;
    async fn append_message(
        &self,
        user_id: Uuid,
        session_id: Uuid,
        role: &str,
        content: &str,
        now: DateTime<Utc>,
    ) -> Result<MessageRecord, DbError>;
    async fn list_messages(
        &self,
        user_id: Uuid,
        session_id: Uuid,
        limit: usize,
        offset: usize,
    ) -> Result<Vec<MessageRecord>, DbError>;
    async fn record_audit(&self, entry: AuditLogRecord) -> Result<(), DbError>;
    async fn list_audits(&self, user_id: Uuid) -> Result<Vec<AuditLogRecord>, DbError>;

    // --- M3 Task, Event & Approval operations ---
    async fn create_task_idempotent(
        &self,
        input: NewTaskInput,
        now: DateTime<Utc>,
    ) -> Result<(TaskRecord, bool), DbError>;
    async fn transition_task_with_event(
        &self,
        input: TaskTransitionInput,
    ) -> Result<TaskRecord, DbError>;
    async fn get_task(&self, task_id: Uuid, user_id: Uuid) -> Result<TaskRecord, DbError>;
    async fn list_tasks(
        &self,
        user_id: Uuid,
        limit: usize,
        offset: usize,
    ) -> Result<Vec<TaskRecord>, DbError>;
    async fn list_task_events(
        &self,
        task_id: Uuid,
        user_id: Uuid,
    ) -> Result<Vec<TaskEventRecord>, DbError>;
    async fn create_approval(&self, approval: ApprovalRecord) -> Result<ApprovalRecord, DbError>;
    async fn list_pending_approvals(
        &self,
        user_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<Vec<ApprovalRecord>, DbError>;
    async fn decide_approval(
        &self,
        approval_id: Uuid,
        user_id: Uuid,
        expected_digest: Option<&str>,
        approve: bool,
        now: DateTime<Utc>,
    ) -> Result<ApprovalRecord, DbError>;
    async fn reconcile_transient_tasks(&self, now: DateTime<Utc>) -> Result<usize, DbError>;

    // --- M4 Agent Run operations ---
    async fn record_agent_run(&self, run: AgentRunRecord) -> Result<AgentRunRecord, DbError>;
    async fn list_agent_runs(
        &self,
        task_id: Uuid,
        user_id: Uuid,
    ) -> Result<Vec<AgentRunRecord>, DbError>;

    // --- M5 Device Registry & Pairing operations ---
    async fn create_device_pairing(
        &self,
        user_id: Uuid,
        name: &str,
        platform: DevicePlatform,
        challenge_hash: String,
        expires_at: DateTime<Utc>,
        now: DateTime<Utc>,
    ) -> Result<DeviceRecord, DbError>;
    async fn complete_device_pairing(
        &self,
        input: CompletePairingInput,
    ) -> Result<DeviceRecord, DbError>;
    async fn authenticate_device(
        &self,
        device_id: Uuid,
        device_token_hash: &str,
        now: DateTime<Utc>,
    ) -> Result<DeviceRecord, DbError>;
    async fn record_device_heartbeat(
        &self,
        device_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<(), DbError>;
    async fn revoke_device(
        &self,
        device_id: Uuid,
        user_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<DeviceRecord, DbError>;
    async fn list_devices(&self, user_id: Uuid) -> Result<Vec<DeviceRecord>, DbError>;
    async fn get_device(&self, device_id: Uuid, user_id: Uuid) -> Result<DeviceRecord, DbError>;
    async fn list_device_capabilities(
        &self,
        device_id: Uuid,
        user_id: Uuid,
    ) -> Result<Vec<DeviceCapability>, DbError>;
}

/// Thread-safe in-memory store for deterministic unit/API tests.
#[derive(Default)]
pub struct InMemoryStore {
    inner: RwLock<StoreState>,
}

#[derive(Default)]
struct StoreState {
    users: HashMap<Uuid, UserRecord>,
    sessions: HashMap<Uuid, SessionRecord>,
    messages: HashMap<Uuid, Vec<MessageRecord>>,
    audits: Vec<AuditLogRecord>,
    tasks: HashMap<Uuid, TaskRecord>,
    task_events: HashMap<Uuid, Vec<TaskEventRecord>>,
    approvals: HashMap<Uuid, ApprovalRecord>,
    agent_runs: HashMap<Uuid, Vec<AgentRunRecord>>,
    devices: HashMap<Uuid, DeviceRecord>,
    device_tokens: HashMap<Uuid, String>,
    device_capabilities: HashMap<Uuid, Vec<DeviceCapability>>,
    pairing_challenges: HashMap<Uuid, PairingChallengeRecord>,
}

#[async_trait]
impl AegisStore for InMemoryStore {
    async fn ensure_single_user(
        &self,
        username: &str,
        now: DateTime<Utc>,
    ) -> Result<UserRecord, DbError> {
        let mut state = self.inner.write().expect("store lock poisoned");
        if let Some(existing) = state.users.values().find(|u| u.username == username) {
            return Ok(existing.clone());
        }
        let user = UserRecord {
            id: Uuid::now_v7(),
            username: username.to_string(),
            created_at: now,
        };
        state.users.insert(user.id, user.clone());
        Ok(user)
    }

    async fn get_user(&self, user_id: Uuid) -> Result<UserRecord, DbError> {
        let state = self.inner.read().expect("store lock poisoned");
        state.users.get(&user_id).cloned().ok_or(DbError::NotFound)
    }

    async fn create_session(
        &self,
        user_id: Uuid,
        client_type: ClientType,
        token_hash: String,
        expires_at: DateTime<Utc>,
        now: DateTime<Utc>,
    ) -> Result<SessionRecord, DbError> {
        let mut state = self.inner.write().expect("store lock poisoned");
        if !state.users.contains_key(&user_id) {
            return Err(DbError::NotFound);
        }
        let session = SessionRecord {
            id: Uuid::now_v7(),
            user_id,
            client_type,
            token_hash,
            created_at: now,
            expires_at,
            revoked_at: None,
            last_seen_at: Some(now),
        };
        state.sessions.insert(session.id, session.clone());
        Ok(session)
    }

    async fn find_active_session_by_hash(
        &self,
        token_hash: &str,
        now: DateTime<Utc>,
    ) -> Result<SessionRecord, DbError> {
        let mut state = self.inner.write().expect("store lock poisoned");
        let session = state
            .sessions
            .values_mut()
            .find(|s| s.token_hash == token_hash && s.revoked_at.is_none() && s.expires_at > now)
            .ok_or(DbError::NotFound)?;
        session.last_seen_at = Some(now);
        Ok(session.clone())
    }

    async fn rotate_session(
        &self,
        old_session_id: Uuid,
        new_token_hash: String,
        new_expires_at: DateTime<Utc>,
        now: DateTime<Utc>,
    ) -> Result<SessionRecord, DbError> {
        let mut state = self.inner.write().expect("store lock poisoned");
        let (user_id, client_type) = {
            let old = state
                .sessions
                .get_mut(&old_session_id)
                .ok_or(DbError::NotFound)?;
            if old.revoked_at.is_some() || old.expires_at <= now {
                return Err(DbError::Forbidden);
            }
            old.revoked_at = Some(now);
            (old.user_id, old.client_type)
        };
        let next = SessionRecord {
            id: Uuid::now_v7(),
            user_id,
            client_type,
            token_hash: new_token_hash,
            created_at: now,
            expires_at: new_expires_at,
            revoked_at: None,
            last_seen_at: Some(now),
        };
        state.sessions.insert(next.id, next.clone());
        Ok(next)
    }

    async fn revoke_session(
        &self,
        session_id: Uuid,
        user_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<(), DbError> {
        let mut state = self.inner.write().expect("store lock poisoned");
        let session = state
            .sessions
            .get_mut(&session_id)
            .ok_or(DbError::NotFound)?;
        if session.user_id != user_id {
            return Err(DbError::Forbidden);
        }
        session.revoked_at = Some(now);
        Ok(())
    }

    async fn append_message(
        &self,
        user_id: Uuid,
        session_id: Uuid,
        role: &str,
        content: &str,
        now: DateTime<Utc>,
    ) -> Result<MessageRecord, DbError> {
        let mut state = self.inner.write().expect("store lock poisoned");
        let session = state.sessions.get(&session_id).ok_or(DbError::NotFound)?;
        if session.user_id != user_id {
            return Err(DbError::Forbidden);
        }
        let msg = MessageRecord {
            id: Uuid::now_v7(),
            session_id,
            role: role.to_string(),
            content: content.to_string(),
            created_at: now,
        };
        state
            .messages
            .entry(session_id)
            .or_default()
            .push(msg.clone());
        Ok(msg)
    }

    async fn list_messages(
        &self,
        user_id: Uuid,
        session_id: Uuid,
        limit: usize,
        offset: usize,
    ) -> Result<Vec<MessageRecord>, DbError> {
        let state = self.inner.read().expect("store lock poisoned");
        let session = state.sessions.get(&session_id).ok_or(DbError::NotFound)?;
        if session.user_id != user_id {
            return Err(DbError::Forbidden);
        }
        let msgs = state
            .messages
            .get(&session_id)
            .map(|list| {
                list.iter()
                    .skip(offset)
                    .take(limit)
                    .cloned()
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        Ok(msgs)
    }

    async fn record_audit(&self, entry: AuditLogRecord) -> Result<(), DbError> {
        let mut state = self.inner.write().expect("store lock poisoned");
        state.audits.push(entry);
        Ok(())
    }

    async fn list_audits(&self, user_id: Uuid) -> Result<Vec<AuditLogRecord>, DbError> {
        let state = self.inner.read().expect("store lock poisoned");
        Ok(state
            .audits
            .iter()
            .filter(|a| a.user_id == Some(user_id))
            .cloned()
            .collect())
    }

    async fn create_task_idempotent(
        &self,
        input: NewTaskInput,
        now: DateTime<Utc>,
    ) -> Result<(TaskRecord, bool), DbError> {
        let mut state = self.inner.write().expect("store lock poisoned");
        if let Some(ref key) = input.idempotency_key {
            if let Some(existing) = state
                .tasks
                .values()
                .find(|t| t.user_id == input.user_id && t.idempotency_key.as_deref() == Some(key))
            {
                return Ok((existing.clone(), false));
            }
        }

        let task = TaskRecord {
            id: Uuid::now_v7(),
            user_id: input.user_id,
            session_id: input.session_id,
            device_id: input.device_id,
            original_instruction: input.original_instruction,
            status: TaskStatus::Created,
            plan_json: input.plan_json,
            plan_version: input.plan_version,
            risk_level: input.risk_level,
            idempotency_key: input.idempotency_key,
            progress_summary: Some("Task created".to_string()),
            failure_code: None,
            failure_message: None,
            created_at: now,
            updated_at: now,
            completed_at: None,
        };
        let ev = TaskEventRecord {
            id: Uuid::now_v7(),
            task_id: task.id,
            event_type: "task.created".to_string(),
            payload_json: serde_json::json!({ "status": "CREATED" }),
            sequence_no: 1,
            created_at: now,
        };
        state.tasks.insert(task.id, task.clone());
        state.task_events.entry(task.id).or_default().push(ev);
        Ok((task, true))
    }

    async fn transition_task_with_event(
        &self,
        input: TaskTransitionInput,
    ) -> Result<TaskRecord, DbError> {
        let mut state = self.inner.write().expect("store lock poisoned");
        let updated = {
            let task = state
                .tasks
                .get_mut(&input.task_id)
                .ok_or(DbError::NotFound)?;
            if task.user_id != input.user_id {
                return Err(DbError::Forbidden);
            }
            if task.status != input.expected_from
                || !task.status.can_transition_to(input.next_status)
            {
                return Err(DbError::Conflict(format!(
                    "cannot transition from {:?} to {:?}",
                    task.status, input.next_status
                )));
            }
            task.status = input.next_status;
            task.updated_at = input.now;
            if let Some(summary) = input.progress_summary {
                task.progress_summary = Some(summary);
            }
            if input.next_status.is_terminal() {
                task.completed_at = Some(input.now);
            }
            task.clone()
        };

        let events = state.task_events.entry(input.task_id).or_default();
        let seq = events.len() as i64 + 1;
        events.push(TaskEventRecord {
            id: Uuid::now_v7(),
            task_id: input.task_id,
            event_type: input.event_type,
            payload_json: input.payload_json,
            sequence_no: seq,
            created_at: input.now,
        });
        Ok(updated)
    }

    async fn get_task(&self, task_id: Uuid, user_id: Uuid) -> Result<TaskRecord, DbError> {
        let state = self.inner.read().expect("store lock poisoned");
        let task = state.tasks.get(&task_id).ok_or(DbError::NotFound)?;
        if task.user_id != user_id {
            return Err(DbError::Forbidden);
        }
        Ok(task.clone())
    }

    async fn list_tasks(
        &self,
        user_id: Uuid,
        limit: usize,
        offset: usize,
    ) -> Result<Vec<TaskRecord>, DbError> {
        let state = self.inner.read().expect("store lock poisoned");
        let mut list: Vec<TaskRecord> = state
            .tasks
            .values()
            .filter(|t| t.user_id == user_id)
            .cloned()
            .collect();
        list.sort_by_key(|a| std::cmp::Reverse(a.created_at));
        Ok(list.into_iter().skip(offset).take(limit).collect())
    }

    async fn list_task_events(
        &self,
        task_id: Uuid,
        user_id: Uuid,
    ) -> Result<Vec<TaskEventRecord>, DbError> {
        let state = self.inner.read().expect("store lock poisoned");
        let task = state.tasks.get(&task_id).ok_or(DbError::NotFound)?;
        if task.user_id != user_id {
            return Err(DbError::Forbidden);
        }
        Ok(state.task_events.get(&task_id).cloned().unwrap_or_default())
    }

    async fn create_approval(&self, approval: ApprovalRecord) -> Result<ApprovalRecord, DbError> {
        let mut state = self.inner.write().expect("store lock poisoned");
        state.approvals.insert(approval.id, approval.clone());
        Ok(approval)
    }

    async fn list_pending_approvals(
        &self,
        user_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<Vec<ApprovalRecord>, DbError> {
        let state = self.inner.read().expect("store lock poisoned");
        Ok(state
            .approvals
            .values()
            .filter(|a| {
                a.user_id == user_id && a.status == ApprovalStatus::Pending && a.expires_at > now
            })
            .cloned()
            .collect())
    }

    async fn decide_approval(
        &self,
        approval_id: Uuid,
        user_id: Uuid,
        expected_digest: Option<&str>,
        approve: bool,
        now: DateTime<Utc>,
    ) -> Result<ApprovalRecord, DbError> {
        let mut state = self.inner.write().expect("store lock poisoned");
        let approval = state
            .approvals
            .get_mut(&approval_id)
            .ok_or(DbError::NotFound)?;
        if approval.user_id != user_id {
            return Err(DbError::Forbidden);
        }
        if approval.status != ApprovalStatus::Pending {
            return Err(DbError::Conflict("approval already decided".to_string()));
        }
        if approval.expires_at <= now {
            approval.status = ApprovalStatus::Expired;
            approval.decided_at = Some(now);
            return Err(DbError::Conflict("approval expired".to_string()));
        }
        if let Some(digest) = expected_digest {
            if approval.action_digest != digest {
                return Err(DbError::Conflict(
                    "approval action_digest mismatch".to_string(),
                ));
            }
        }
        approval.status = if approve {
            ApprovalStatus::Approved
        } else {
            ApprovalStatus::Rejected
        };
        approval.decided_at = Some(now);
        Ok(approval.clone())
    }

    async fn reconcile_transient_tasks(&self, now: DateTime<Utc>) -> Result<usize, DbError> {
        let mut state = self.inner.write().expect("store lock poisoned");
        let mut count = 0;
        let ids: Vec<Uuid> = state
            .tasks
            .values()
            .filter(|t| matches!(t.status, TaskStatus::Queued | TaskStatus::Running))
            .map(|t| t.id)
            .collect();
        for id in ids {
            if let Some(task) = state.tasks.get_mut(&id) {
                task.status = TaskStatus::VerificationRequired;
                task.updated_at = now;
                task.progress_summary =
                    Some("Reconciliation required after backend restart".to_string());
                let events = state.task_events.entry(id).or_default();
                let seq = events.len() as i64 + 1;
                events.push(TaskEventRecord {
                    id: Uuid::now_v7(),
                    task_id: id,
                    event_type: "task.recovery_reconcile".to_string(),
                    payload_json: serde_json::json!({ "status": "VERIFICATION_REQUIRED" }),
                    sequence_no: seq,
                    created_at: now,
                });
                count += 1;
            }
        }
        Ok(count)
    }

    async fn record_agent_run(&self, run: AgentRunRecord) -> Result<AgentRunRecord, DbError> {
        let mut state = self.inner.write().expect("store lock poisoned");
        state
            .agent_runs
            .entry(run.task_id)
            .or_default()
            .push(run.clone());
        Ok(run)
    }

    async fn list_agent_runs(
        &self,
        task_id: Uuid,
        user_id: Uuid,
    ) -> Result<Vec<AgentRunRecord>, DbError> {
        let state = self.inner.read().expect("store lock poisoned");
        let task = state.tasks.get(&task_id).ok_or(DbError::NotFound)?;
        if task.user_id != user_id {
            return Err(DbError::Forbidden);
        }
        Ok(state.agent_runs.get(&task_id).cloned().unwrap_or_default())
    }

    async fn create_device_pairing(
        &self,
        user_id: Uuid,
        name: &str,
        platform: DevicePlatform,
        challenge_hash: String,
        expires_at: DateTime<Utc>,
        now: DateTime<Utc>,
    ) -> Result<DeviceRecord, DbError> {
        let mut state = self.inner.write().expect("store lock poisoned");
        let device = DeviceRecord {
            id: Uuid::now_v7(),
            user_id,
            name: name.to_string(),
            platform,
            os_version: None,
            agent_version: "0.0.0".to_string(),
            status: DeviceStatus::Pending,
            last_seen_at: None,
            revoked_at: None,
            created_at: now,
            updated_at: now,
        };
        let challenge = PairingChallengeRecord {
            id: Uuid::now_v7(),
            device_id: device.id,
            user_id,
            challenge_hash,
            expires_at,
            used_at: None,
        };
        state.devices.insert(device.id, device.clone());
        state.pairing_challenges.insert(challenge.id, challenge);
        Ok(device)
    }

    async fn complete_device_pairing(
        &self,
        input: CompletePairingInput,
    ) -> Result<DeviceRecord, DbError> {
        let mut state = self.inner.write().expect("store lock poisoned");
        let challenge_id = {
            let ch = state
                .pairing_challenges
                .values()
                .find(|c| {
                    c.device_id == input.device_id
                        && c.challenge_hash == input.challenge_hash
                        && c.used_at.is_none()
                        && c.expires_at > input.now
                })
                .ok_or(DbError::Forbidden)?;
            ch.id
        };
        if let Some(ch) = state.pairing_challenges.get_mut(&challenge_id) {
            ch.used_at = Some(input.now);
        }
        let dev = state
            .devices
            .get_mut(&input.device_id)
            .ok_or(DbError::NotFound)?;
        if dev.status == DeviceStatus::Revoked {
            return Err(DbError::Forbidden);
        }
        dev.agent_version = input.agent_version;
        dev.os_version = input.os_version;
        dev.status = DeviceStatus::Online;
        dev.last_seen_at = Some(input.now);
        dev.updated_at = input.now;
        let updated = dev.clone();
        state
            .device_tokens
            .insert(input.device_id, input.device_token_hash);
        state
            .device_capabilities
            .insert(input.device_id, input.capabilities);
        Ok(updated)
    }

    async fn authenticate_device(
        &self,
        device_id: Uuid,
        device_token_hash: &str,
        now: DateTime<Utc>,
    ) -> Result<DeviceRecord, DbError> {
        let mut state = self.inner.write().expect("store lock poisoned");
        let stored_hash = state
            .device_tokens
            .get(&device_id)
            .ok_or(DbError::Forbidden)?
            .clone();
        if stored_hash != device_token_hash {
            return Err(DbError::Forbidden);
        }
        let dev = state.devices.get_mut(&device_id).ok_or(DbError::NotFound)?;
        if dev.status == DeviceStatus::Revoked {
            return Err(DbError::Forbidden);
        }
        dev.status = DeviceStatus::Online;
        dev.last_seen_at = Some(now);
        dev.updated_at = now;
        Ok(dev.clone())
    }

    async fn record_device_heartbeat(
        &self,
        device_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<(), DbError> {
        let mut state = self.inner.write().expect("store lock poisoned");
        let dev = state.devices.get_mut(&device_id).ok_or(DbError::NotFound)?;
        if dev.status == DeviceStatus::Revoked {
            return Err(DbError::Forbidden);
        }
        dev.status = DeviceStatus::Online;
        dev.last_seen_at = Some(now);
        dev.updated_at = now;
        Ok(())
    }

    async fn revoke_device(
        &self,
        device_id: Uuid,
        user_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<DeviceRecord, DbError> {
        let mut state = self.inner.write().expect("store lock poisoned");
        let dev = state.devices.get_mut(&device_id).ok_or(DbError::NotFound)?;
        if dev.user_id != user_id {
            return Err(DbError::Forbidden);
        }
        dev.status = DeviceStatus::Revoked;
        dev.revoked_at = Some(now);
        dev.updated_at = now;
        let updated = dev.clone();
        state.device_tokens.remove(&device_id);
        Ok(updated)
    }

    async fn list_devices(&self, user_id: Uuid) -> Result<Vec<DeviceRecord>, DbError> {
        let state = self.inner.read().expect("store lock poisoned");
        Ok(state
            .devices
            .values()
            .filter(|d| d.user_id == user_id)
            .cloned()
            .collect())
    }

    async fn get_device(&self, device_id: Uuid, user_id: Uuid) -> Result<DeviceRecord, DbError> {
        let state = self.inner.read().expect("store lock poisoned");
        let dev = state.devices.get(&device_id).ok_or(DbError::NotFound)?;
        if dev.user_id != user_id {
            return Err(DbError::Forbidden);
        }
        Ok(dev.clone())
    }

    async fn list_device_capabilities(
        &self,
        device_id: Uuid,
        user_id: Uuid,
    ) -> Result<Vec<DeviceCapability>, DbError> {
        let state = self.inner.read().expect("store lock poisoned");
        let dev = state.devices.get(&device_id).ok_or(DbError::NotFound)?;
        if dev.user_id != user_id {
            return Err(DbError::Forbidden);
        }
        Ok(state
            .device_capabilities
            .get(&device_id)
            .cloned()
            .unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;

    #[test]
    fn migration_file_defines_all_p0_tables() {
        let sql = include_str!("../../../migrations/0001_initial_schema.sql");
        for table in [
            "CREATE TABLE users",
            "CREATE TABLE devices",
            "CREATE TABLE device_capabilities",
            "CREATE TABLE sessions",
            "CREATE TABLE messages",
            "CREATE TABLE tasks",
            "CREATE TABLE task_steps",
            "CREATE TABLE task_events",
            "CREATE TABLE approvals",
            "CREATE TABLE agent_runs",
            "CREATE TABLE device_actions",
            "CREATE TABLE audit_logs",
        ] {
            assert!(sql.contains(table), "missing table in migration: {table}");
        }
    }

    #[tokio::test]
    async fn ownership_prevents_cross_user_session_and_message_access() {
        let store = InMemoryStore::default();
        let now = Utc::now();
        let owner = store.ensure_single_user("owner", now).await.unwrap();
        let other = store.ensure_single_user("other", now).await.unwrap();

        let session = store
            .create_session(
                owner.id,
                ClientType::Desktop,
                "hash_1".to_string(),
                now + Duration::hours(1),
                now,
            )
            .await
            .unwrap();

        let err = store
            .append_message(other.id, session.id, "user", "hi", now)
            .await
            .unwrap_err();
        assert!(matches!(err, DbError::Forbidden));

        let err_revoke = store
            .revoke_session(session.id, other.id, now)
            .await
            .unwrap_err();
        assert!(matches!(err_revoke, DbError::Forbidden));
    }
}
