use std::sync::Arc;

use aegis_db::{AegisStore, AuditLogRecord, CompletePairingInput, DbError, DeviceRecord};
use aegis_device_protocol::{DeviceCapability, DevicePlatform};
use chrono::{DateTime, Duration, Utc};
use serde::Serialize;
use thiserror::Error;
use uuid::Uuid;

use crate::auth::{generate_session_token, hash_token};

#[derive(Debug, Error)]
pub enum DeviceError {
    #[error("forbidden")]
    Forbidden,
    #[error("device not found")]
    NotFound,
    #[error("storage error: {0}")]
    Storage(DbError),
}

impl From<DbError> for DeviceError {
    fn from(err: DbError) -> Self {
        match err {
            DbError::Forbidden => Self::Forbidden,
            DbError::NotFound => Self::NotFound,
            other => Self::Storage(other),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct PairingStartOutcome {
    pub device: DeviceRecord,
    pub pairing_challenge: String,
    pub expires_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PairingCompleteOutcome {
    pub device: DeviceRecord,
    pub device_token: String,
}

pub struct DeviceService {
    store: Arc<dyn AegisStore>,
    challenge_ttl: Duration,
}

impl DeviceService {
    pub fn new(store: Arc<dyn AegisStore>) -> Self {
        Self {
            store,
            challenge_ttl: Duration::minutes(5),
        }
    }

    pub async fn start_pairing(
        &self,
        user_id: Uuid,
        name: &str,
        platform: DevicePlatform,
        now: DateTime<Utc>,
    ) -> Result<PairingStartOutcome, DeviceError> {
        let challenge = format!("pair_{}", Uuid::new_v4().simple());
        let challenge_hash = hash_token(&challenge);
        let expires_at = now + self.challenge_ttl;

        let device = self
            .store
            .create_device_pairing(user_id, name, platform, challenge_hash, expires_at, now)
            .await?;

        self.store
            .record_audit(AuditLogRecord {
                id: Uuid::now_v7(),
                user_id: Some(user_id),
                device_id: Some(device.id),
                action: "device.pairing_started".to_string(),
                target_ref: Some(device.id.to_string()),
                outcome: "pending".to_string(),
                created_at: now,
            })
            .await?;

        Ok(PairingStartOutcome {
            device,
            pairing_challenge: challenge,
            expires_at,
        })
    }

    pub async fn complete_pairing(
        &self,
        device_id: Uuid,
        pairing_challenge: &str,
        agent_version: String,
        os_version: Option<String>,
        capabilities: Vec<DeviceCapability>,
        now: DateTime<Utc>,
    ) -> Result<PairingCompleteOutcome, DeviceError> {
        let challenge_hash = hash_token(pairing_challenge);
        let device_token = generate_session_token();
        let token_hash = hash_token(&device_token);

        let device = self
            .store
            .complete_device_pairing(CompletePairingInput {
                device_id,
                challenge_hash,
                agent_version,
                os_version,
                device_token_hash: token_hash,
                capabilities,
                now,
            })
            .await?;

        self.store
            .record_audit(AuditLogRecord {
                id: Uuid::now_v7(),
                user_id: Some(device.user_id),
                device_id: Some(device.id),
                action: "device.paired".to_string(),
                target_ref: Some(device.id.to_string()),
                outcome: "succeeded".to_string(),
                created_at: now,
            })
            .await?;

        Ok(PairingCompleteOutcome {
            device,
            device_token,
        })
    }

    pub async fn authenticate_device(
        &self,
        device_id: Uuid,
        raw_device_token: &str,
        now: DateTime<Utc>,
    ) -> Result<DeviceRecord, DeviceError> {
        let token_hash = hash_token(raw_device_token);
        Ok(self
            .store
            .authenticate_device(device_id, &token_hash, now)
            .await?)
    }

    pub async fn heartbeat(&self, device_id: Uuid, now: DateTime<Utc>) -> Result<(), DeviceError> {
        Ok(self.store.record_device_heartbeat(device_id, now).await?)
    }

    pub async fn revoke_device(
        &self,
        device_id: Uuid,
        user_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<DeviceRecord, DeviceError> {
        let dev = self.store.revoke_device(device_id, user_id, now).await?;
        self.store
            .record_audit(AuditLogRecord {
                id: Uuid::now_v7(),
                user_id: Some(user_id),
                device_id: Some(device_id),
                action: "device.revoked".to_string(),
                target_ref: Some(device_id.to_string()),
                outcome: "succeeded".to_string(),
                created_at: now,
            })
            .await?;
        Ok(dev)
    }

    pub async fn list_devices(&self, user_id: Uuid) -> Result<Vec<DeviceRecord>, DeviceError> {
        Ok(self.store.list_devices(user_id).await?)
    }

    pub async fn get_device(
        &self,
        device_id: Uuid,
        user_id: Uuid,
    ) -> Result<DeviceRecord, DeviceError> {
        Ok(self.store.get_device(device_id, user_id).await?)
    }

    pub async fn list_capabilities(
        &self,
        device_id: Uuid,
        user_id: Uuid,
    ) -> Result<Vec<DeviceCapability>, DeviceError> {
        Ok(self
            .store
            .list_device_capabilities(device_id, user_id)
            .await?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aegis_db::InMemoryStore;
    use aegis_domain::DeviceStatus;

    #[tokio::test]
    async fn pairing_single_use_and_revocation_flow() {
        let store = Arc::new(InMemoryStore::default());
        let svc = DeviceService::new(store.clone());
        let now = Utc::now();
        let user = store.ensure_single_user("owner", now).await.unwrap();

        let started = svc
            .start_pairing(user.id, "kali-box", DevicePlatform::KaliLinux, now)
            .await
            .unwrap();
        assert_eq!(started.device.status, DeviceStatus::Pending);

        let completed = svc
            .complete_pairing(
                started.device.id,
                &started.pairing_challenge,
                "0.1.0".to_string(),
                Some("Kali 2026".to_string()),
                vec![DeviceCapability {
                    capability: "workspace.health".to_string(),
                    schema_version: "1.0".to_string(),
                    enabled: true,
                }],
                now,
            )
            .await
            .unwrap();
        assert_eq!(completed.device.status, DeviceStatus::Online);

        // Single-use challenge cannot be replayed
        let replay = svc
            .complete_pairing(
                started.device.id,
                &started.pairing_challenge,
                "0.1.0".to_string(),
                None,
                vec![],
                now,
            )
            .await
            .unwrap_err();
        assert!(matches!(replay, DeviceError::Forbidden));

        // Authenticated device succeeds
        assert!(svc
            .authenticate_device(started.device.id, &completed.device_token, now)
            .await
            .is_ok());

        // Revoked device is rejected
        svc.revoke_device(started.device.id, user.id, now)
            .await
            .unwrap();
        assert!(svc
            .authenticate_device(started.device.id, &completed.device_token, now)
            .await
            .is_err());
    }
}
