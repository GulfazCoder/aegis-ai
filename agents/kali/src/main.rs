use std::collections::HashSet;
use std::path::Path;

use aegis_device_protocol::{
    resolve_scoped_path, validate_action_envelope, DeviceActionEnvelope, DeviceCapability,
    DeviceWsMessage, DEVICE_PROTOCOL_VERSION,
};
use chrono::{DateTime, Utc};
use serde_json::json;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayServer {
    Wayland,
    X11,
    Headless,
}

/// Detects active Linux display server explicitly instead of assuming X11 (RULE-044).
pub fn detect_display_server(
    wayland_display: Option<&str>,
    x11_display: Option<&str>,
    xdg_session_type: Option<&str>,
) -> DisplayServer {
    if wayland_display.is_some_and(|v| !v.is_empty()) || xdg_session_type == Some("wayland") {
        DisplayServer::Wayland
    } else if x11_display.is_some_and(|v| !v.is_empty()) || xdg_session_type == Some("x11") {
        DisplayServer::X11
    } else {
        DisplayServer::Headless
    }
}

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
        "workspace.health" => {
            let ds = detect_display_server(
                std::env::var("WAYLAND_DISPLAY").ok().as_deref(),
                std::env::var("DISPLAY").ok().as_deref(),
                std::env::var("XDG_SESSION_TYPE").ok().as_deref(),
            );
            DeviceWsMessage::ActionResult {
                action_id: envelope.action_id,
                succeeded: true,
                evidence: Some(json!({
                    "platform": "kali_linux",
                    "display_server": format!("{ds:?}").to_lowercase(),
                })),
                error_code: None,
            }
        }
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
    println!("aegis-agent-linux ready ({} capabilities)", caps.len());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_x11_wayland_and_headless_explicitly() {
        assert_eq!(
            detect_display_server(Some("wayland-0"), Some(":0"), Some("wayland")),
            DisplayServer::Wayland
        );
        assert_eq!(
            detect_display_server(None, Some(":0"), Some("x11")),
            DisplayServer::X11
        );
        assert_eq!(
            detect_display_server(None, None, None),
            DisplayServer::Headless
        );
    }
}
