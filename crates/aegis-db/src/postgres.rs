use aegis_device_protocol::{DeviceCapability, DevicePlatform};
use aegis_domain::{ApprovalStatus, DeviceStatus, RiskLevel, TaskStatus};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::postgres::PgPoolOptions;
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::{
    AegisStore, AgentRunRecord, ApprovalRecord, AuditLogRecord, ClientType, CompletePairingInput,
    DbError, DeviceRecord, MessageRecord, NewTaskInput, SessionRecord, TaskEventRecord, TaskRecord,
    TaskTransitionInput, UserRecord,
};

pub struct PostgresStore {
    pool: PgPool,
}

impl PostgresStore {
    pub async fn connect(database_url: &str) -> Result<Self, DbError> {
        let pool = PgPoolOptions::new()
            .max_connections(10)
            .connect(database_url)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;
        Ok(Self { pool })
    }

    pub async fn migrate(&self) -> Result<(), DbError> {
        sqlx::migrate!("../../migrations")
            .run(&self.pool)
            .await
            .map_err(|e| DbError::Migration(e.to_string()))
    }

    pub fn pool(&self) -> &PgPool {
        &self.pool
    }
}

fn parse_client_type(raw: &str) -> ClientType {
    match raw {
        "android" => ClientType::Android,
        _ => ClientType::Desktop,
    }
}

fn client_type_str(ct: ClientType) -> &'static str {
    match ct {
        ClientType::Desktop => "desktop",
        ClientType::Android => "android",
    }
}

#[async_trait]
impl AegisStore for PostgresStore {
    async fn ensure_single_user(
        &self,
        username: &str,
        now: DateTime<Utc>,
    ) -> Result<UserRecord, DbError> {
        if let Some(row) =
            sqlx::query("SELECT id, username, created_at FROM users WHERE username = $1 LIMIT 1")
                .bind(username)
                .fetch_optional(&self.pool)
                .await
                .map_err(|e| DbError::Query(e.to_string()))?
        {
            return Ok(UserRecord {
                id: row.get("id"),
                username: row.get::<Option<String>, _>("username").unwrap_or_default(),
                created_at: row.get("created_at"),
            });
        }

        let row = sqlx::query(
            "INSERT INTO users (id, username, created_at, updated_at)
             VALUES ($1, $2, $3, $3)
             ON CONFLICT (username) DO UPDATE SET updated_at = EXCLUDED.updated_at
             RETURNING id, username, created_at",
        )
        .bind(Uuid::now_v7())
        .bind(username)
        .bind(now)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(UserRecord {
            id: row.get("id"),
            username: row.get::<Option<String>, _>("username").unwrap_or_default(),
            created_at: row.get("created_at"),
        })
    }

    async fn get_user(&self, user_id: Uuid) -> Result<UserRecord, DbError> {
        let row = sqlx::query("SELECT id, username, created_at FROM users WHERE id = $1")
            .bind(user_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?
            .ok_or(DbError::NotFound)?;

        Ok(UserRecord {
            id: row.get("id"),
            username: row.get::<Option<String>, _>("username").unwrap_or_default(),
            created_at: row.get("created_at"),
        })
    }

    async fn create_session(
        &self,
        user_id: Uuid,
        client_type: ClientType,
        token_hash: String,
        expires_at: DateTime<Utc>,
        now: DateTime<Utc>,
    ) -> Result<SessionRecord, DbError> {
        let row = sqlx::query(
            "INSERT INTO sessions (id, user_id, client_type, token_hash, created_at, expires_at, last_seen_at)
             VALUES ($1, $2, $3, $4, $5, $6, $5)
             RETURNING id, user_id, client_type, token_hash, created_at, expires_at, revoked_at, last_seen_at",
        )
        .bind(Uuid::now_v7())
        .bind(user_id)
        .bind(client_type_str(client_type))
        .bind(token_hash)
        .bind(now)
        .bind(expires_at)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(SessionRecord {
            id: row.get("id"),
            user_id: row.get("user_id"),
            client_type: parse_client_type(row.get("client_type")),
            token_hash: row.get("token_hash"),
            created_at: row.get("created_at"),
            expires_at: row.get("expires_at"),
            revoked_at: row.get("revoked_at"),
            last_seen_at: row.get("last_seen_at"),
        })
    }

    async fn find_active_session_by_hash(
        &self,
        token_hash: &str,
        now: DateTime<Utc>,
    ) -> Result<SessionRecord, DbError> {
        let row = sqlx::query(
            "UPDATE sessions
             SET last_seen_at = $2
             WHERE token_hash = $1 AND revoked_at IS NULL AND expires_at > $2
             RETURNING id, user_id, client_type, token_hash, created_at, expires_at, revoked_at, last_seen_at",
        )
        .bind(token_hash)
        .bind(now)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?
        .ok_or(DbError::NotFound)?;

        Ok(SessionRecord {
            id: row.get("id"),
            user_id: row.get("user_id"),
            client_type: parse_client_type(row.get("client_type")),
            token_hash: row.get("token_hash"),
            created_at: row.get("created_at"),
            expires_at: row.get("expires_at"),
            revoked_at: row.get("revoked_at"),
            last_seen_at: row.get("last_seen_at"),
        })
    }

    async fn rotate_session(
        &self,
        old_session_id: Uuid,
        new_token_hash: String,
        new_expires_at: DateTime<Utc>,
        now: DateTime<Utc>,
    ) -> Result<SessionRecord, DbError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        let old = sqlx::query(
            "UPDATE sessions
             SET revoked_at = $2
             WHERE id = $1 AND revoked_at IS NULL AND expires_at > $2
             RETURNING user_id, client_type",
        )
        .bind(old_session_id)
        .bind(now)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?
        .ok_or(DbError::Forbidden)?;

        let user_id: Uuid = old.get("user_id");
        let client_type_raw: String = old.get("client_type");

        let next = sqlx::query(
            "INSERT INTO sessions (id, user_id, client_type, token_hash, created_at, expires_at, last_seen_at)
             VALUES ($1, $2, $3, $4, $5, $6, $5)
             RETURNING id, user_id, client_type, token_hash, created_at, expires_at, revoked_at, last_seen_at",
        )
        .bind(Uuid::now_v7())
        .bind(user_id)
        .bind(&client_type_raw)
        .bind(new_token_hash)
        .bind(now)
        .bind(new_expires_at)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        tx.commit()
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(SessionRecord {
            id: next.get("id"),
            user_id: next.get("user_id"),
            client_type: parse_client_type(next.get("client_type")),
            token_hash: next.get("token_hash"),
            created_at: next.get("created_at"),
            expires_at: next.get("expires_at"),
            revoked_at: next.get("revoked_at"),
            last_seen_at: next.get("last_seen_at"),
        })
    }

    async fn revoke_session(
        &self,
        session_id: Uuid,
        user_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<(), DbError> {
        let res = sqlx::query("UPDATE sessions SET revoked_at = $3 WHERE id = $1 AND user_id = $2")
            .bind(session_id)
            .bind(user_id)
            .bind(now)
            .execute(&self.pool)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        if res.rows_affected() == 0 {
            return Err(DbError::Forbidden);
        }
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
        let owner = sqlx::query("SELECT user_id FROM sessions WHERE id = $1")
            .bind(session_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?
            .ok_or(DbError::NotFound)?;

        let session_owner: Uuid = owner.get("user_id");
        if session_owner != user_id {
            return Err(DbError::Forbidden);
        }

        let row = sqlx::query(
            "INSERT INTO messages (id, session_id, role, content, created_at)
             VALUES ($1, $2, $3, $4, $5)
             RETURNING id, session_id, role, content, created_at",
        )
        .bind(Uuid::now_v7())
        .bind(session_id)
        .bind(role)
        .bind(content)
        .bind(now)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(MessageRecord {
            id: row.get("id"),
            session_id: row.get("session_id"),
            role: row.get("role"),
            content: row.get::<Option<String>, _>("content").unwrap_or_default(),
            created_at: row.get("created_at"),
        })
    }

    async fn list_messages(
        &self,
        user_id: Uuid,
        session_id: Uuid,
        limit: usize,
        offset: usize,
    ) -> Result<Vec<MessageRecord>, DbError> {
        let owner = sqlx::query("SELECT user_id FROM sessions WHERE id = $1")
            .bind(session_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?
            .ok_or(DbError::NotFound)?;

        let session_owner: Uuid = owner.get("user_id");
        if session_owner != user_id {
            return Err(DbError::Forbidden);
        }

        let rows = sqlx::query(
            "SELECT id, session_id, role, content, created_at
             FROM messages
             WHERE session_id = $1
             ORDER BY created_at ASC
             LIMIT $2 OFFSET $3",
        )
        .bind(session_id)
        .bind(limit as i64)
        .bind(offset as i64)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(rows
            .into_iter()
            .map(|row| MessageRecord {
                id: row.get("id"),
                session_id: row.get("session_id"),
                role: row.get("role"),
                content: row.get::<Option<String>, _>("content").unwrap_or_default(),
                created_at: row.get("created_at"),
            })
            .collect())
    }

    async fn record_audit(&self, entry: AuditLogRecord) -> Result<(), DbError> {
        sqlx::query(
            "INSERT INTO audit_logs (id, user_id, device_id, action, target_ref, outcome, created_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
        )
        .bind(entry.id)
        .bind(entry.user_id)
        .bind(entry.device_id)
        .bind(entry.action)
        .bind(entry.target_ref)
        .bind(entry.outcome)
        .bind(entry.created_at)
        .execute(&self.pool)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
        Ok(())
    }

    async fn list_audits(&self, user_id: Uuid) -> Result<Vec<AuditLogRecord>, DbError> {
        let rows = sqlx::query(
            "SELECT id, user_id, device_id, action, target_ref, outcome, created_at
             FROM audit_logs
             WHERE user_id = $1
             ORDER BY created_at DESC",
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(rows
            .into_iter()
            .map(|row| AuditLogRecord {
                id: row.get("id"),
                user_id: row.get("user_id"),
                device_id: row.get("device_id"),
                action: row.get("action"),
                target_ref: row.get("target_ref"),
                outcome: row.get("outcome"),
                created_at: row.get("created_at"),
            })
            .collect())
    }

    async fn create_task_idempotent(
        &self,
        input: NewTaskInput,
        now: DateTime<Utc>,
    ) -> Result<(TaskRecord, bool), DbError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        if let Some(ref key) = input.idempotency_key {
            if let Some(existing) = sqlx::query(
                "SELECT id, user_id, session_id, device_id, original_instruction, status, plan_json, plan_version, risk_level, idempotency_key, progress_summary, failure_code, failure_message, created_at, updated_at, completed_at
                 FROM tasks WHERE user_id = $1 AND idempotency_key = $2 LIMIT 1",
            )
            .bind(input.user_id)
            .bind(key)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?
            {
                tx.commit().await.map_err(|e| DbError::Query(e.to_string()))?;
                return Ok((row_to_task(&existing), false));
            }
        }

        let task_id = Uuid::now_v7();
        let risk_str = input.risk_level.map(|r| match r {
            RiskLevel::Low => "LOW",
            RiskLevel::Medium => "MEDIUM",
            RiskLevel::High => "HIGH",
        });

        let row = sqlx::query(
            "INSERT INTO tasks (id, user_id, session_id, device_id, original_instruction, status, plan_json, plan_version, risk_level, idempotency_key, progress_summary, created_at, updated_at)
             VALUES ($1, $2, $3, $4, $5, 'CREATED', $6, $7, $8, $9, 'Task created', $10, $10)
             RETURNING id, user_id, session_id, device_id, original_instruction, status, plan_json, plan_version, risk_level, idempotency_key, progress_summary, failure_code, failure_message, created_at, updated_at, completed_at",
        )
        .bind(task_id)
        .bind(input.user_id)
        .bind(input.session_id)
        .bind(input.device_id)
        .bind(input.original_instruction)
        .bind(input.plan_json)
        .bind(input.plan_version)
        .bind(risk_str)
        .bind(input.idempotency_key)
        .bind(now)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        sqlx::query(
            "INSERT INTO task_events (id, task_id, event_type, payload_json, sequence_no, created_at)
             VALUES ($1, $2, 'task.created', $3, 1, $4)",
        )
        .bind(Uuid::now_v7())
        .bind(task_id)
        .bind(serde_json::json!({ "status": "CREATED" }))
        .bind(now)
        .execute(&mut *tx)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        tx.commit()
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;
        Ok((row_to_task(&row), true))
    }

    async fn transition_task_with_event(
        &self,
        input: TaskTransitionInput,
    ) -> Result<TaskRecord, DbError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        let existing = sqlx::query("SELECT user_id, status FROM tasks WHERE id = $1 FOR UPDATE")
            .bind(input.task_id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?
            .ok_or(DbError::NotFound)?;

        let owner_id: Uuid = existing.get("user_id");
        if owner_id != input.user_id {
            return Err(DbError::Forbidden);
        }
        let current = parse_task_status(existing.get("status"));
        if current != input.expected_from || !current.can_transition_to(input.next_status) {
            return Err(DbError::Conflict(format!(
                "cannot transition from {current:?} to {:?}",
                input.next_status
            )));
        }

        let completed_at = if input.next_status.is_terminal() {
            Some(input.now)
        } else {
            None
        };

        let row = sqlx::query(
            "UPDATE tasks
             SET status = $2,
                 updated_at = $3,
                 progress_summary = COALESCE($4, progress_summary),
                 completed_at = COALESCE($5, completed_at)
             WHERE id = $1
             RETURNING id, user_id, session_id, device_id, original_instruction, status, plan_json, plan_version, risk_level, idempotency_key, progress_summary, failure_code, failure_message, created_at, updated_at, completed_at",
        )
        .bind(input.task_id)
        .bind(task_status_str(input.next_status))
        .bind(input.now)
        .bind(input.progress_summary)
        .bind(completed_at)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        let seq_row = sqlx::query(
            "SELECT COALESCE(MAX(sequence_no), 0) + 1 AS next_seq FROM task_events WHERE task_id = $1",
        )
        .bind(input.task_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
        let next_seq: i64 = seq_row.get("next_seq");

        sqlx::query(
            "INSERT INTO task_events (id, task_id, event_type, payload_json, sequence_no, created_at)
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(Uuid::now_v7())
        .bind(input.task_id)
        .bind(input.event_type)
        .bind(input.payload_json)
        .bind(next_seq)
        .bind(input.now)
        .execute(&mut *tx)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        tx.commit()
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;
        Ok(row_to_task(&row))
    }

    async fn get_task(&self, task_id: Uuid, user_id: Uuid) -> Result<TaskRecord, DbError> {
        let row = sqlx::query(
            "SELECT id, user_id, session_id, device_id, original_instruction, status, plan_json, plan_version, risk_level, idempotency_key, progress_summary, failure_code, failure_message, created_at, updated_at, completed_at
             FROM tasks WHERE id = $1",
        )
        .bind(task_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?
        .ok_or(DbError::NotFound)?;

        let task = row_to_task(&row);
        if task.user_id != user_id {
            return Err(DbError::Forbidden);
        }
        Ok(task)
    }

    async fn list_tasks(
        &self,
        user_id: Uuid,
        limit: usize,
        offset: usize,
    ) -> Result<Vec<TaskRecord>, DbError> {
        let rows = sqlx::query(
            "SELECT id, user_id, session_id, device_id, original_instruction, status, plan_json, plan_version, risk_level, idempotency_key, progress_summary, failure_code, failure_message, created_at, updated_at, completed_at
             FROM tasks WHERE user_id = $1 ORDER BY created_at DESC LIMIT $2 OFFSET $3",
        )
        .bind(user_id)
        .bind(limit as i64)
        .bind(offset as i64)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(rows.iter().map(row_to_task).collect())
    }

    async fn list_task_events(
        &self,
        task_id: Uuid,
        user_id: Uuid,
    ) -> Result<Vec<TaskEventRecord>, DbError> {
        let _ = self.get_task(task_id, user_id).await?;
        let rows = sqlx::query(
            "SELECT id, task_id, event_type, payload_json, sequence_no, created_at
             FROM task_events WHERE task_id = $1 ORDER BY created_at ASC, sequence_no ASC",
        )
        .bind(task_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(rows
            .into_iter()
            .map(|r| TaskEventRecord {
                id: r.get("id"),
                task_id: r.get("task_id"),
                event_type: r.get("event_type"),
                payload_json: r.get("payload_json"),
                sequence_no: r.get::<Option<i64>, _>("sequence_no").unwrap_or(0),
                created_at: r.get("created_at"),
            })
            .collect())
    }

    async fn create_approval(&self, approval: ApprovalRecord) -> Result<ApprovalRecord, DbError> {
        sqlx::query(
            "INSERT INTO approvals (id, task_id, action_id, user_id, status, action_summary, action_digest, expires_at, decided_at, created_at)
             VALUES ($1, $2, $3, $4, 'PENDING', $5, $6, $7, $8, $9)",
        )
        .bind(approval.id)
        .bind(approval.task_id)
        .bind(&approval.action_id)
        .bind(approval.user_id)
        .bind(&approval.action_summary)
        .bind(&approval.action_digest)
        .bind(approval.expires_at)
        .bind(approval.decided_at)
        .bind(approval.created_at)
        .execute(&self.pool)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(approval)
    }

    async fn list_pending_approvals(
        &self,
        user_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<Vec<ApprovalRecord>, DbError> {
        let rows = sqlx::query(
            "SELECT id, task_id, action_id, user_id, status, action_summary, action_digest, expires_at, decided_at, created_at
             FROM approvals WHERE user_id = $1 AND status = 'PENDING' AND expires_at > $2
             ORDER BY created_at DESC",
        )
        .bind(user_id)
        .bind(now)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(rows.iter().map(row_to_approval).collect())
    }

    async fn decide_approval(
        &self,
        approval_id: Uuid,
        user_id: Uuid,
        expected_digest: Option<&str>,
        approve: bool,
        now: DateTime<Utc>,
    ) -> Result<ApprovalRecord, DbError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        let existing = sqlx::query(
            "SELECT id, task_id, action_id, user_id, status, action_summary, action_digest, expires_at, decided_at, created_at
             FROM approvals WHERE id = $1 FOR UPDATE",
        )
        .bind(approval_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?
        .ok_or(DbError::NotFound)?;

        let rec = row_to_approval(&existing);
        if rec.user_id != user_id {
            return Err(DbError::Forbidden);
        }
        if rec.status != ApprovalStatus::Pending {
            return Err(DbError::Conflict("approval already decided".to_string()));
        }
        if rec.expires_at <= now {
            sqlx::query("UPDATE approvals SET status = 'EXPIRED', decided_at = $2 WHERE id = $1")
                .bind(approval_id)
                .bind(now)
                .execute(&mut *tx)
                .await
                .map_err(|e| DbError::Query(e.to_string()))?;
            tx.commit()
                .await
                .map_err(|e| DbError::Query(e.to_string()))?;
            return Err(DbError::Conflict("approval expired".to_string()));
        }
        if let Some(digest) = expected_digest {
            if rec.action_digest != digest {
                return Err(DbError::Conflict(
                    "approval action_digest mismatch".to_string(),
                ));
            }
        }

        let next_status = if approve { "APPROVED" } else { "REJECTED" };
        let updated = sqlx::query(
            "UPDATE approvals SET status = $2, decided_at = $3 WHERE id = $1
             RETURNING id, task_id, action_id, user_id, status, action_summary, action_digest, expires_at, decided_at, created_at",
        )
        .bind(approval_id)
        .bind(next_status)
        .bind(now)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        tx.commit()
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;
        Ok(row_to_approval(&updated))
    }

    async fn reconcile_transient_tasks(&self, now: DateTime<Utc>) -> Result<usize, DbError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        let rows = sqlx::query(
            "UPDATE tasks
             SET status = 'VERIFICATION_REQUIRED',
                 updated_at = $1,
                 progress_summary = 'Reconciliation required after backend restart'
             WHERE status IN ('QUEUED', 'RUNNING')
             RETURNING id",
        )
        .bind(now)
        .fetch_all(&mut *tx)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        let count = rows.len();
        for r in rows {
            let task_id: Uuid = r.get("id");
            sqlx::query(
                "INSERT INTO task_events (id, task_id, event_type, payload_json, created_at)
                 VALUES ($1, $2, 'task.recovery_reconcile', $3, $4)",
            )
            .bind(Uuid::now_v7())
            .bind(task_id)
            .bind(serde_json::json!({ "status": "VERIFICATION_REQUIRED" }))
            .bind(now)
            .execute(&mut *tx)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;
        }

        tx.commit()
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;
        Ok(count)
    }

    async fn record_agent_run(&self, run: AgentRunRecord) -> Result<AgentRunRecord, DbError> {
        sqlx::query(
            "INSERT INTO agent_runs (id, task_id, runtime, external_run_id, status, error_code, started_at, ended_at, created_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
        )
        .bind(run.id)
        .bind(run.task_id)
        .bind(&run.runtime)
        .bind(&run.external_run_id)
        .bind(&run.status)
        .bind(&run.error_code)
        .bind(run.started_at)
        .bind(run.ended_at)
        .bind(run.created_at)
        .execute(&self.pool)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
        Ok(run)
    }

    async fn list_agent_runs(
        &self,
        task_id: Uuid,
        user_id: Uuid,
    ) -> Result<Vec<AgentRunRecord>, DbError> {
        let _ = self.get_task(task_id, user_id).await?;
        let rows = sqlx::query(
            "SELECT id, task_id, runtime, external_run_id, status, error_code, started_at, ended_at, created_at
             FROM agent_runs WHERE task_id = $1 ORDER BY created_at ASC",
        )
        .bind(task_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        Ok(rows
            .into_iter()
            .map(|r| AgentRunRecord {
                id: r.get("id"),
                task_id: r.get("task_id"),
                runtime: r.get("runtime"),
                external_run_id: r.get("external_run_id"),
                status: r.get("status"),
                error_code: r.get("error_code"),
                started_at: r.get("started_at"),
                ended_at: r.get("ended_at"),
                created_at: r.get("created_at"),
            })
            .collect())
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
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        let device_id = Uuid::now_v7();
        let row = sqlx::query(
            "INSERT INTO devices (id, user_id, name, platform, agent_version, status, created_at, updated_at)
             VALUES ($1, $2, $3, $4, '0.0.0', 'PENDING', $5, $5)
             RETURNING id, user_id, name, platform, os_version, agent_version, status, last_seen_at, revoked_at, created_at, updated_at",
        )
        .bind(device_id)
        .bind(user_id)
        .bind(name)
        .bind(platform.as_str())
        .bind(now)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        sqlx::query(
            "INSERT INTO device_pairing_challenges (id, device_id, user_id, challenge_hash, expires_at, created_at)
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(Uuid::now_v7())
        .bind(device_id)
        .bind(user_id)
        .bind(challenge_hash)
        .bind(expires_at)
        .bind(now)
        .execute(&mut *tx)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        tx.commit()
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;
        Ok(row_to_device(&row))
    }

    async fn complete_device_pairing(
        &self,
        input: CompletePairingInput,
    ) -> Result<DeviceRecord, DbError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;

        let ch = sqlx::query(
            "UPDATE device_pairing_challenges
             SET used_at = $3
             WHERE device_id = $1 AND challenge_hash = $2 AND used_at IS NULL AND expires_at > $3
             RETURNING id",
        )
        .bind(input.device_id)
        .bind(&input.challenge_hash)
        .bind(input.now)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;

        if ch.is_none() {
            return Err(DbError::Forbidden);
        }

        let dev_row = sqlx::query(
            "UPDATE devices
             SET agent_version = $2,
                 os_version = $3,
                 token_hash = $4,
                 status = 'ONLINE',
                 last_seen_at = $5,
                 updated_at = $5
             WHERE id = $1 AND status <> 'REVOKED'
             RETURNING id, user_id, name, platform, os_version, agent_version, status, last_seen_at, revoked_at, created_at, updated_at",
        )
        .bind(input.device_id)
        .bind(&input.agent_version)
        .bind(&input.os_version)
        .bind(&input.device_token_hash)
        .bind(input.now)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?
        .ok_or(DbError::Forbidden)?;

        for cap in &input.capabilities {
            sqlx::query(
                "INSERT INTO device_capabilities (id, device_id, capability, schema_version, enabled, updated_at)
                 VALUES ($1, $2, $3, $4, $5, $6)
                 ON CONFLICT (device_id, capability, schema_version)
                 DO UPDATE SET enabled = EXCLUDED.enabled, updated_at = EXCLUDED.updated_at",
            )
            .bind(Uuid::now_v7())
            .bind(input.device_id)
            .bind(&cap.capability)
            .bind(&cap.schema_version)
            .bind(cap.enabled)
            .bind(input.now)
            .execute(&mut *tx)
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;
        }

        tx.commit()
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;
        Ok(row_to_device(&dev_row))
    }

    async fn authenticate_device(
        &self,
        device_id: Uuid,
        device_token_hash: &str,
        now: DateTime<Utc>,
    ) -> Result<DeviceRecord, DbError> {
        let row = sqlx::query(
            "UPDATE devices
             SET status = 'ONLINE', last_seen_at = $3, updated_at = $3
             WHERE id = $1 AND token_hash = $2 AND status <> 'REVOKED'
             RETURNING id, user_id, name, platform, os_version, agent_version, status, last_seen_at, revoked_at, created_at, updated_at",
        )
        .bind(device_id)
        .bind(device_token_hash)
        .bind(now)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?
        .ok_or(DbError::Forbidden)?;
        Ok(row_to_device(&row))
    }

    async fn record_device_heartbeat(
        &self,
        device_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<(), DbError> {
        let res = sqlx::query(
            "UPDATE devices SET status = 'ONLINE', last_seen_at = $2, updated_at = $2
             WHERE id = $1 AND status <> 'REVOKED'",
        )
        .bind(device_id)
        .bind(now)
        .execute(&self.pool)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
        if res.rows_affected() == 0 {
            return Err(DbError::Forbidden);
        }
        Ok(())
    }

    async fn revoke_device(
        &self,
        device_id: Uuid,
        user_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<DeviceRecord, DbError> {
        let row = sqlx::query(
            "UPDATE devices
             SET status = 'REVOKED', revoked_at = $3, token_hash = NULL, updated_at = $3
             WHERE id = $1 AND user_id = $2
             RETURNING id, user_id, name, platform, os_version, agent_version, status, last_seen_at, revoked_at, created_at, updated_at",
        )
        .bind(device_id)
        .bind(user_id)
        .bind(now)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?
        .ok_or(DbError::Forbidden)?;
        Ok(row_to_device(&row))
    }

    async fn list_devices(&self, user_id: Uuid) -> Result<Vec<DeviceRecord>, DbError> {
        let rows = sqlx::query(
            "SELECT id, user_id, name, platform, os_version, agent_version, status, last_seen_at, revoked_at, created_at, updated_at
             FROM devices WHERE user_id = $1 ORDER BY created_at DESC",
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
        Ok(rows.iter().map(row_to_device).collect())
    }

    async fn get_device(&self, device_id: Uuid, user_id: Uuid) -> Result<DeviceRecord, DbError> {
        let row = sqlx::query(
            "SELECT id, user_id, name, platform, os_version, agent_version, status, last_seen_at, revoked_at, created_at, updated_at
             FROM devices WHERE id = $1",
        )
        .bind(device_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?
        .ok_or(DbError::NotFound)?;
        let dev = row_to_device(&row);
        if dev.user_id != user_id {
            return Err(DbError::Forbidden);
        }
        Ok(dev)
    }

    async fn list_device_capabilities(
        &self,
        device_id: Uuid,
        user_id: Uuid,
    ) -> Result<Vec<DeviceCapability>, DbError> {
        let _ = self.get_device(device_id, user_id).await?;
        let rows = sqlx::query(
            "SELECT capability, schema_version, enabled FROM device_capabilities WHERE device_id = $1",
        )
        .bind(device_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| DbError::Query(e.to_string()))?;
        Ok(rows
            .into_iter()
            .map(|r| DeviceCapability {
                capability: r.get("capability"),
                schema_version: r.get("schema_version"),
                enabled: r.get("enabled"),
            })
            .collect())
    }
}

fn row_to_device(row: &sqlx::postgres::PgRow) -> DeviceRecord {
    let status = match row.get::<String, _>("status").as_str() {
        "ONLINE" => DeviceStatus::Online,
        "OFFLINE" => DeviceStatus::Offline,
        "REVOKED" => DeviceStatus::Revoked,
        "ERROR" => DeviceStatus::Error,
        _ => DeviceStatus::Pending,
    };
    DeviceRecord {
        id: row.get("id"),
        user_id: row.get("user_id"),
        name: row.get("name"),
        platform: DevicePlatform::from_str_lossy(row.get("platform")),
        os_version: row.get("os_version"),
        agent_version: row.get("agent_version"),
        status,
        last_seen_at: row.get("last_seen_at"),
        revoked_at: row.get("revoked_at"),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
    }
}

fn task_status_str(status: TaskStatus) -> &'static str {
    match status {
        TaskStatus::Created => "CREATED",
        TaskStatus::Understanding => "UNDERSTANDING",
        TaskStatus::Planned => "PLANNED",
        TaskStatus::AwaitingApproval => "AWAITING_APPROVAL",
        TaskStatus::Queued => "QUEUED",
        TaskStatus::Running => "RUNNING",
        TaskStatus::Paused => "PAUSED",
        TaskStatus::Verifying => "VERIFYING",
        TaskStatus::Completed => "COMPLETED",
        TaskStatus::CompletedWithWarnings => "COMPLETED_WITH_WARNINGS",
        TaskStatus::VerificationRequired => "VERIFICATION_REQUIRED",
        TaskStatus::Failed => "FAILED",
        TaskStatus::Cancelled => "CANCELLED",
    }
}

fn parse_task_status(raw: &str) -> TaskStatus {
    match raw {
        "CREATED" => TaskStatus::Created,
        "UNDERSTANDING" => TaskStatus::Understanding,
        "PLANNED" => TaskStatus::Planned,
        "AWAITING_APPROVAL" => TaskStatus::AwaitingApproval,
        "QUEUED" => TaskStatus::Queued,
        "RUNNING" => TaskStatus::Running,
        "PAUSED" => TaskStatus::Paused,
        "VERIFYING" => TaskStatus::Verifying,
        "COMPLETED" => TaskStatus::Completed,
        "COMPLETED_WITH_WARNINGS" => TaskStatus::CompletedWithWarnings,
        "VERIFICATION_REQUIRED" => TaskStatus::VerificationRequired,
        "FAILED" => TaskStatus::Failed,
        "CANCELLED" => TaskStatus::Cancelled,
        _ => TaskStatus::Failed,
    }
}

fn parse_risk_level(raw: Option<String>) -> Option<RiskLevel> {
    match raw.as_deref() {
        Some("LOW") => Some(RiskLevel::Low),
        Some("MEDIUM") => Some(RiskLevel::Medium),
        Some("HIGH") => Some(RiskLevel::High),
        _ => None,
    }
}

fn row_to_task(row: &sqlx::postgres::PgRow) -> TaskRecord {
    TaskRecord {
        id: row.get("id"),
        user_id: row.get("user_id"),
        session_id: row.get("session_id"),
        device_id: row.get("device_id"),
        original_instruction: row.get("original_instruction"),
        status: parse_task_status(row.get("status")),
        plan_json: row.get("plan_json"),
        plan_version: row.get("plan_version"),
        risk_level: parse_risk_level(row.get("risk_level")),
        idempotency_key: row.get("idempotency_key"),
        progress_summary: row.get("progress_summary"),
        failure_code: row.get("failure_code"),
        failure_message: row.get("failure_message"),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
        completed_at: row.get("completed_at"),
    }
}

fn row_to_approval(row: &sqlx::postgres::PgRow) -> ApprovalRecord {
    let status = match row.get::<String, _>("status").as_str() {
        "APPROVED" => ApprovalStatus::Approved,
        "REJECTED" => ApprovalStatus::Rejected,
        "EXPIRED" => ApprovalStatus::Expired,
        "CANCELLED" => ApprovalStatus::Cancelled,
        _ => ApprovalStatus::Pending,
    };
    ApprovalRecord {
        id: row.get("id"),
        task_id: row.get("task_id"),
        action_id: row.get("action_id"),
        user_id: row.get("user_id"),
        status,
        action_summary: row.get("action_summary"),
        action_digest: row.get("action_digest"),
        expires_at: row.get("expires_at"),
        decided_at: row.get("decided_at"),
        created_at: row.get("created_at"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;

    #[tokio::test]
    async fn live_postgres_migrations_and_auth_roundtrip() {
        let Ok(url) = std::env::var("AEGIS_TEST_DATABASE_URL") else {
            return;
        };

        let store = PostgresStore::connect(&url).await.unwrap();
        store.migrate().await.unwrap();

        let now = Utc::now();
        let user = store.ensure_single_user("aegis-owner", now).await.unwrap();
        let token_hash = format!("hash_{}", Uuid::now_v7());
        let session = store
            .create_session(
                user.id,
                ClientType::Desktop,
                token_hash.clone(),
                now + Duration::hours(1),
                now,
            )
            .await
            .unwrap();

        let found = store
            .find_active_session_by_hash(&token_hash, now)
            .await
            .unwrap();
        assert_eq!(found.id, session.id);

        let rotated = store
            .rotate_session(
                session.id,
                format!("hash_rot_{}", Uuid::now_v7()),
                now + Duration::hours(2),
                now,
            )
            .await
            .unwrap();
        assert_ne!(rotated.id, session.id);

        let msg = store
            .append_message(user.id, rotated.id, "user", "live pg check", now)
            .await
            .unwrap();
        let list = store
            .list_messages(user.id, rotated.id, 10, 0)
            .await
            .unwrap();
        assert!(list.iter().any(|m| m.id == msg.id));

        let (task, created_new) = store
            .create_task_idempotent(
                NewTaskInput {
                    user_id: user.id,
                    session_id: Some(rotated.id),
                    device_id: None,
                    original_instruction: "Live PG task test".to_string(),
                    plan_json: Some(serde_json::json!({"schema_version": "1.0"})),
                    plan_version: Some("1.0".to_string()),
                    risk_level: Some(RiskLevel::Low),
                    idempotency_key: Some(format!("pg-idem-{}", Uuid::now_v7())),
                },
                now,
            )
            .await
            .unwrap();
        assert!(created_new);
        let events = store.list_task_events(task.id, user.id).await.unwrap();
        assert_eq!(events.len(), 1);

        store
            .revoke_session(rotated.id, user.id, now)
            .await
            .unwrap();
    }
}
