use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;
use uuid::Uuid;

pub const DEVICE_PROTOCOL_VERSION: &str = "1.0";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DevicePlatform {
    Windows,
    KaliLinux,
}

impl DevicePlatform {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Windows => "windows",
            Self::KaliLinux => "kali_linux",
        }
    }

    pub fn from_str_lossy(raw: &str) -> Self {
        match raw {
            "kali_linux" | "kali" | "linux" => Self::KaliLinux,
            _ => Self::Windows,
        }
    }
}

/// Shared versioned action envelope sent from Aegis Core to authenticated device agents.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceActionEnvelope {
    pub schema_version: String,
    pub action_id: Uuid,
    pub task_id: Uuid,
    pub device_id: Uuid,
    pub action_type: String,
    pub arguments: Value,
    pub deadline_at: DateTime<Utc>,
    pub approval_id: Option<Uuid>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceCapability {
    pub capability: String,
    pub schema_version: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum DeviceWsMessage {
    Heartbeat {
        device_id: Uuid,
        timestamp: DateTime<Utc>,
    },
    ActionDispatch {
        envelope: DeviceActionEnvelope,
    },
    ActionAck {
        action_id: Uuid,
        accepted: bool,
        reason: Option<String>,
    },
    ActionResult {
        action_id: Uuid,
        succeeded: bool,
        evidence: Option<Value>,
        error_code: Option<String>,
    },
    ActionCancel {
        action_id: Uuid,
    },
    Revoked {
        device_id: Uuid,
    },
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ValidationError {
    #[error("unsupported schema_version: {0}")]
    UnsupportedSchema(String),
    #[error("action expired")]
    Expired,
    #[error("duplicate action_id")]
    DuplicateAction,
    #[error("unsupported or disabled capability: {0}")]
    UnsupportedCapability(String),
    #[error("arguments must be a JSON object")]
    MalformedArguments,
    #[error("path escapes configured workspace boundary")]
    PathTraversal,
}

/// Local second-boundary validation enforced by every device agent (RULE-040, RULE-050).
pub fn validate_action_envelope(
    envelope: &DeviceActionEnvelope,
    advertised: &[DeviceCapability],
    seen_actions: &mut HashSet<Uuid>,
    now: DateTime<Utc>,
) -> Result<(), ValidationError> {
    if envelope.schema_version != DEVICE_PROTOCOL_VERSION {
        return Err(ValidationError::UnsupportedSchema(
            envelope.schema_version.clone(),
        ));
    }
    if envelope.deadline_at <= now {
        return Err(ValidationError::Expired);
    }
    if !envelope.arguments.is_object() {
        return Err(ValidationError::MalformedArguments);
    }
    let supported = advertised.iter().any(|c| {
        c.enabled
            && c.capability == envelope.action_type
            && c.schema_version == envelope.schema_version
    });
    if !supported {
        return Err(ValidationError::UnsupportedCapability(
            envelope.action_type.clone(),
        ));
    }
    if !seen_actions.insert(envelope.action_id) {
        return Err(ValidationError::DuplicateAction);
    }
    Ok(())
}

/// Resolves a relative path inside `workspace_root`, rejecting traversal (RULE-042).
pub fn resolve_scoped_path(
    workspace_root: &Path,
    relative: &str,
) -> Result<PathBuf, ValidationError> {
    let rel = Path::new(relative);
    if rel.is_absolute() {
        return Err(ValidationError::PathTraversal);
    }
    let mut cleaned = PathBuf::new();
    for comp in rel.components() {
        match comp {
            Component::CurDir => {}
            Component::Normal(part) => cleaned.push(part),
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(ValidationError::PathTraversal);
            }
        }
    }
    Ok(workspace_root.join(cleaned))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;
    use serde_json::json;

    fn caps() -> Vec<DeviceCapability> {
        vec![DeviceCapability {
            capability: "workspace.health".to_string(),
            schema_version: "1.0".to_string(),
            enabled: true,
        }]
    }

    #[test]
    fn rejects_expired_unsupported_and_replayed_actions() {
        let now = Utc::now();
        let mut seen = HashSet::new();
        let valid = DeviceActionEnvelope {
            schema_version: "1.0".to_string(),
            action_id: Uuid::now_v7(),
            task_id: Uuid::now_v7(),
            device_id: Uuid::now_v7(),
            action_type: "workspace.health".to_string(),
            arguments: json!({}),
            deadline_at: now + Duration::minutes(1),
            approval_id: None,
        };

        assert!(validate_action_envelope(&valid, &caps(), &mut seen, now).is_ok());
        // Replay rejected
        assert_eq!(
            validate_action_envelope(&valid, &caps(), &mut seen, now).unwrap_err(),
            ValidationError::DuplicateAction
        );

        let mut expired = valid.clone();
        expired.action_id = Uuid::now_v7();
        expired.deadline_at = now - Duration::seconds(1);
        assert_eq!(
            validate_action_envelope(&expired, &caps(), &mut seen, now).unwrap_err(),
            ValidationError::Expired
        );

        let mut unsupported = valid.clone();
        unsupported.action_id = Uuid::now_v7();
        unsupported.action_type = "shell.exec".to_string();
        assert_eq!(
            validate_action_envelope(&unsupported, &caps(), &mut seen, now).unwrap_err(),
            ValidationError::UnsupportedCapability("shell.exec".to_string())
        );
    }

    #[test]
    fn blocks_workspace_path_traversal() {
        let root = Path::new("C:/workspace");
        assert!(resolve_scoped_path(root, "src/main.rs").is_ok());
        assert_eq!(
            resolve_scoped_path(root, "../secrets.txt").unwrap_err(),
            ValidationError::PathTraversal
        );
        assert_eq!(
            resolve_scoped_path(root, "/etc/passwd").unwrap_err(),
            ValidationError::PathTraversal
        );
    }
}
