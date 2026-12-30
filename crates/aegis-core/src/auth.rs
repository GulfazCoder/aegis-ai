use std::sync::Arc;

use aegis_db::{
    AegisStore, AuditLogRecord, ClientType, DbError, MessageRecord, SessionRecord, UserRecord,
};
use chrono::{DateTime, Duration, Utc};
use sha2::{Digest, Sha256};
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum AuthError {
    #[error("invalid credentials")]
    InvalidCredentials,
    #[error("session expired or revoked")]
    InvalidSession,
    #[error("forbidden")]
    Forbidden,
    #[error("storage error: {0}")]
    Storage(#[from] DbError),
}

pub struct IssuedSession {
    pub user: UserRecord,
    pub session: SessionRecord,
    pub access_token: String,
}

/// Hashes a raw bearer token with SHA-256 so raw tokens are never stored.
pub fn hash_token(raw_token: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(raw_token.as_bytes());
    let digest = hasher.finalize();
    let mut out = String::with_capacity(digest.len() * 2);
    for byte in digest {
        use std::fmt::Write;
        let _ = write!(out, "{byte:02x}");
    }
    out
}

/// Generates a 256-bit random session token using two v4 UUIDs.
pub fn generate_session_token() -> String {
    format!("ags_{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}

pub struct AuthService {
    store: Arc<dyn AegisStore>,
    bootstrap_secret: String,
    session_ttl: Duration,
}

impl AuthService {
    pub fn new(store: Arc<dyn AegisStore>, bootstrap_secret: String) -> Self {
        Self {
            store,
            bootstrap_secret,
            session_ttl: Duration::hours(12),
        }
    }

    pub async fn login(
        &self,
        provided_secret: &str,
        client_type: ClientType,
        now: DateTime<Utc>,
    ) -> Result<IssuedSession, AuthError> {
        if provided_secret.is_empty() || provided_secret != self.bootstrap_secret {
            let _ = self
                .store
                .record_audit(AuditLogRecord {
                    id: Uuid::now_v7(),
                    user_id: None,
                    device_id: None,
                    action: "auth.login".to_string(),
                    target_ref: None,
                    outcome: "denied".to_string(),
                    created_at: now,
                })
                .await;
            return Err(AuthError::InvalidCredentials);
        }

        let user = self.store.ensure_single_user("aegis-owner", now).await?;
        let access_token = generate_session_token();
        let token_hash = hash_token(&access_token);
        let session = self
            .store
            .create_session(
                user.id,
                client_type,
                token_hash,
                now + self.session_ttl,
                now,
            )
            .await?;

        self.store
            .record_audit(AuditLogRecord {
                id: Uuid::now_v7(),
                user_id: Some(user.id),
                device_id: None,
                action: "auth.login".to_string(),
                target_ref: Some(session.id.to_string()),
                outcome: "succeeded".to_string(),
                created_at: now,
            })
            .await?;

        Ok(IssuedSession {
            user,
            session,
            access_token,
        })
    }

    pub async fn authenticate(
        &self,
        raw_token: &str,
        now: DateTime<Utc>,
    ) -> Result<(UserRecord, SessionRecord), AuthError> {
        let token_hash = hash_token(raw_token);
        let session = self
            .store
            .find_active_session_by_hash(&token_hash, now)
            .await
            .map_err(|_| AuthError::InvalidSession)?;
        let user = self
            .store
            .get_user(session.user_id)
            .await
            .map_err(|_| AuthError::InvalidSession)?;
        Ok((user, session))
    }

    pub async fn refresh(
        &self,
        raw_token: &str,
        now: DateTime<Utc>,
    ) -> Result<IssuedSession, AuthError> {
        let (user, old_session) = self.authenticate(raw_token, now).await?;
        let new_token = generate_session_token();
        let new_hash = hash_token(&new_token);
        let next = self
            .store
            .rotate_session(old_session.id, new_hash, now + self.session_ttl, now)
            .await
            .map_err(|_| AuthError::InvalidSession)?;

        self.store
            .record_audit(AuditLogRecord {
                id: Uuid::now_v7(),
                user_id: Some(user.id),
                device_id: None,
                action: "auth.refresh".to_string(),
                target_ref: Some(next.id.to_string()),
                outcome: "succeeded".to_string(),
                created_at: now,
            })
            .await?;

        Ok(IssuedSession {
            user,
            session: next,
            access_token: new_token,
        })
    }

    pub async fn logout(&self, raw_token: &str, now: DateTime<Utc>) -> Result<(), AuthError> {
        let (user, session) = self.authenticate(raw_token, now).await?;
        self.store.revoke_session(session.id, user.id, now).await?;
        self.store
            .record_audit(AuditLogRecord {
                id: Uuid::now_v7(),
                user_id: Some(user.id),
                device_id: None,
                action: "auth.logout".to_string(),
                target_ref: Some(session.id.to_string()),
                outcome: "succeeded".to_string(),
                created_at: now,
            })
            .await?;
        Ok(())
    }

    pub async fn append_message(
        &self,
        user_id: Uuid,
        session_id: Uuid,
        role: &str,
        content: &str,
        now: DateTime<Utc>,
    ) -> Result<MessageRecord, AuthError> {
        self.store
            .append_message(user_id, session_id, role, content, now)
            .await
            .map_err(|e| match e {
                DbError::Forbidden => AuthError::Forbidden,
                other => AuthError::Storage(other),
            })
    }

    pub async fn list_messages(
        &self,
        user_id: Uuid,
        session_id: Uuid,
        limit: usize,
        offset: usize,
    ) -> Result<Vec<MessageRecord>, AuthError> {
        self.store
            .list_messages(user_id, session_id, limit, offset)
            .await
            .map_err(|e| match e {
                DbError::Forbidden => AuthError::Forbidden,
                other => AuthError::Storage(other),
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aegis_db::InMemoryStore;

    #[tokio::test]
    async fn login_refresh_and_logout_lifecycle() {
        let store = Arc::new(InMemoryStore::default());
        let auth = AuthService::new(store.clone(), "bootstrap-secret".to_string());
        let now = Utc::now();

        let issued = auth
            .login("bootstrap-secret", ClientType::Desktop, now)
            .await
            .unwrap();
        assert!(auth.authenticate(&issued.access_token, now).await.is_ok());

        let rotated = auth.refresh(&issued.access_token, now).await.unwrap();
        assert!(auth.authenticate(&issued.access_token, now).await.is_err());
        assert!(auth.authenticate(&rotated.access_token, now).await.is_ok());

        auth.logout(&rotated.access_token, now).await.unwrap();
        assert!(auth.authenticate(&rotated.access_token, now).await.is_err());
    }

    #[tokio::test]
    async fn rejects_invalid_bootstrap_secret() {
        let store = Arc::new(InMemoryStore::default());
        let auth = AuthService::new(store, "bootstrap-secret".to_string());
        let err = auth
            .login("wrong-secret", ClientType::Android, Utc::now())
            .await
            .err()
            .unwrap();
        assert!(matches!(err, AuthError::InvalidCredentials));
    }
}
