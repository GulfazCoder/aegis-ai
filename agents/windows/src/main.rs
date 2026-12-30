use std::collections::HashSet;
use std::path::Path;

use aegis_device_protocol::{
    resolve_scoped_path, validate_action_envelope, DeviceActionEnvelope, DeviceCapability,
    DeviceWsMessage, DEVICE_PROTOCOL_VERSION,
};
use chrono::{DateTime, Utc};
use serde_json::json;
use uuid::Uuid;

pub fn advertised_capabilities() -> Vec<DeviceCapability> {
    vec![
        DeviceCapability {
            capability: "workspace.health".to_string(),
            schema_version: DEVICE_PROTOCOL_VERSION.to_string(),
            enabled: true,
        },
        DeviceCapability {
            capability: "workspace.list".to_string(),
            schema_version: DEVICE_PROTOCOL_VERSION.to_string(),
            enabled: true,
        },
    ]
}

pub fn execute_local_action(
    envelope: &DeviceActionEnvelope,
    advertised: &[DeviceCapability],
    seen: &mut HashSet<Uuid>,
    workspace_root: &Path,
    now: DateTime<Utc>,
) -> DeviceWsMessage {
    if let Err(err) = validate_action_envelope(envelope, advertised, seen, now) {
        return DeviceWsMessage::ActionResult {
            action_id: envelope.action_id,
            succeeded: false,
            evidence: None,
            error_code: Some(format!("VALIDATION_FAILED: {err}")),
        };
    }

    match envelope.action_type.as_str() {
        "workspace.health" => DeviceWsMessage::ActionResult {
            action_id: envelope.action_id,
            succeeded: true,
            evidence: Some(json!({
                "platform": "windows",
                "os": std::env::consts::OS,
                "arch": std::env::consts::ARCH,
            })),
            error_code: None,
        },
        "workspace.list" => {
            let rel = envelope
                .arguments
                .get("path")
                .and_then(|v| v.as_str())
                .unwrap_or(".");
            let target = match resolve_scoped_path(workspace_root, rel) {
                Ok(p) => p,
                Err(_) => {
                    return DeviceWsMessage::ActionResult {
                        action_id: envelope.action_id,
                        succeeded: false,
                        evidence: None,
                        error_code: Some("PATH_OUTSIDE_WORKSPACE".to_string()),
                    };
                }
            };

            let mut entries = Vec::new();
            if let Ok(read_dir) = std::fs::read_dir(&target) {
                for entry in read_dir.flatten().take(200) {
                    entries.push(entry.file_name().to_string_lossy().to_string());
                }
            }
            DeviceWsMessage::ActionResult {
                action_id: envelope.action_id,
                succeeded: true,
                evidence: Some(json!({ "entries": entries })),
                error_code: None,
            }
        }
        _ => DeviceWsMessage::ActionResult {
            action_id: envelope.action_id,
            succeeded: false,
            evidence: None,
            error_code: Some("UNSUPPORTED_CAPABILITY".to_string()),
        },
    }
}

fn main() {
    let caps = advertised_capabilities();
    println!("aegis-agent-windows ready ({} capabilities)", caps.len());
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;

    #[test]
    fn executes_workspace_health_and_blocks_traversal() {
        let now = Utc::now();
        let caps = advertised_capabilities();
        let mut seen = HashSet::new();
        let root = std::env::temp_dir();

        let health = DeviceActionEnvelope {
            schema_version: "1.0".to_string(),
            action_id: Uuid::now_v7(),
            task_id: Uuid::now_v7(),
            device_id: Uuid::now_v7(),
            action_type: "workspace.health".to_string(),
            arguments: json!({}),
            deadline_at: now + Duration::minutes(1),
            approval_id: None,
        };
        let res = execute_local_action(&health, &caps, &mut seen, &root, now);
        assert!(matches!(
            res,
            DeviceWsMessage::ActionResult {
                succeeded: true,
                ..
            }
        ));

        let traversal = DeviceActionEnvelope {
            schema_version: "1.0".to_string(),
            action_id: Uuid::now_v7(),
            task_id: Uuid::now_v7(),
            device_id: Uuid::now_v7(),
            action_type: "workspace.list".to_string(),
            arguments: json!({ "path": "../../Windows/System32" }),
            deadline_at: now + Duration::minutes(1),
            approval_id: None,
        };
        let res2 = execute_local_action(&traversal, &caps, &mut seen, &root, now);
        assert!(matches!(
            res2,
            DeviceWsMessage::ActionResult {
                succeeded: false,
                ..
            }
        ));
    }
}
