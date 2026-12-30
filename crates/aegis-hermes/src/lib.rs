use std::time::Duration;

use async_trait::async_trait;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use thiserror::Error;
use uuid::Uuid;

pub const HERMES_CONTRACT_VERSION_V1: &str = "1.0";
pub const DEFAULT_MAX_OUTPUT_BYTES: usize = 64 * 1024;

#[derive(Debug, Error)]
pub enum HermesError {
    #[error("hermes runtime is not configured")]
    NotConfigured,
    #[error("hermes runtime unavailable")]
    Unavailable,
    #[error("hermes request timed out")]
    Timeout,
    #[error("malformed hermes response: {0}")]
    MalformedOutput(String),
    #[error("hermes rejected delegation: {0}")]
    Rejected(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum HermesRunStatus {
    Accepted,
    Running,
    Completed,
    Failed,
    Cancelled,
    TimedOut,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HermesDelegationRequest {
    pub schema_version: String,
    pub task_id: Uuid,
    pub instruction: String,
    pub allowed_capabilities: Vec<String>,
    pub workspace_scope: Option<String>,
    pub timeout_secs: u64,
    pub max_output_bytes: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HermesRunSnapshot {
    pub external_run_id: String,
    pub status: HermesRunStatus,
    pub summary: Option<String>,
    pub evidence: Option<Value>,
    pub error_code: Option<String>,
}

#[async_trait]
pub trait HermesRuntime: Send + Sync {
    async fn health_check(&self) -> Result<(), HermesError>;
    async fn start_run(
        &self,
        req: HermesDelegationRequest,
    ) -> Result<HermesRunSnapshot, HermesError>;
    async fn get_run_status(&self, external_run_id: &str)
        -> Result<HermesRunSnapshot, HermesError>;
    async fn cancel_run(&self, external_run_id: &str) -> Result<HermesRunSnapshot, HermesError>;
}

pub struct UnconfiguredHermesRuntime;

#[async_trait]
impl HermesRuntime for UnconfiguredHermesRuntime {
    async fn health_check(&self) -> Result<(), HermesError> {
        Err(HermesError::NotConfigured)
    }

    async fn start_run(
        &self,
        _req: HermesDelegationRequest,
    ) -> Result<HermesRunSnapshot, HermesError> {
        Err(HermesError::NotConfigured)
    }

    async fn get_run_status(
        &self,
        _external_run_id: &str,
    ) -> Result<HermesRunSnapshot, HermesError> {
        Err(HermesError::NotConfigured)
    }

    async fn cancel_run(&self, _external_run_id: &str) -> Result<HermesRunSnapshot, HermesError> {
        Err(HermesError::NotConfigured)
    }
}

pub struct HttpHermesAdapter {
    client: Client,
    base_url: String,
    auth_token: Option<String>,
}

impl HttpHermesAdapter {
    pub fn new(
        base_url: String,
        auth_token: Option<String>,
        timeout_secs: u64,
    ) -> Result<Self, HermesError> {
        let trimmed = base_url.trim().trim_end_matches('/').to_string();
        if trimmed.is_empty() {
            return Err(HermesError::NotConfigured);
        }
        let client = Client::builder()
            .timeout(Duration::from_secs(timeout_secs))
            .build()
            .map_err(|_| HermesError::Unavailable)?;
        Ok(Self {
            client,
            base_url: trimmed,
            auth_token: auth_token.filter(|t| !t.trim().is_empty()),
        })
    }

    fn apply_auth(&self, req: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        if let Some(ref token) = self.auth_token {
            req.bearer_auth(token)
        } else {
            req
        }
    }
}

pub fn enforce_output_limit(snapshot: &mut HermesRunSnapshot, max_bytes: usize) {
    if let Some(ref mut summary) = snapshot.summary {
        if summary.len() > max_bytes {
            summary.truncate(max_bytes);
        }
    }
}

#[async_trait]
impl HermesRuntime for HttpHermesAdapter {
    async fn health_check(&self) -> Result<(), HermesError> {
        let url = format!("{}/health", self.base_url);
        let resp = self
            .apply_auth(self.client.get(&url))
            .send()
            .await
            .map_err(|e| {
                if e.is_timeout() {
                    HermesError::Timeout
                } else {
                    HermesError::Unavailable
                }
            })?;
        if resp.status().is_success() {
            Ok(())
        } else {
            Err(HermesError::Unavailable)
        }
    }

    async fn start_run(
        &self,
        req: HermesDelegationRequest,
    ) -> Result<HermesRunSnapshot, HermesError> {
        if req.allowed_capabilities.is_empty() {
            return Err(HermesError::Rejected(
                "at least one allowed capability is required".to_string(),
            ));
        }
        let max_bytes = req.max_output_bytes.min(DEFAULT_MAX_OUTPUT_BYTES);
        let url = format!("{}/v1/runs", self.base_url);
        let payload = json!({
            "schema_version": req.schema_version,
            "task_id": req.task_id,
            "instruction": req.instruction,
            "allowed_capabilities": req.allowed_capabilities,
            "workspace_scope": req.workspace_scope,
            "timeout_secs": req.timeout_secs,
            "max_output_bytes": max_bytes,
        });

        let resp = self
            .apply_auth(self.client.post(&url).json(&payload))
            .send()
            .await
            .map_err(|e| {
                if e.is_timeout() {
                    HermesError::Timeout
                } else {
                    HermesError::Unavailable
                }
            })?;

        if resp.status().as_u16() == 400 || resp.status().as_u16() == 403 {
            return Err(HermesError::Rejected(format!(
                "hermes returned {}",
                resp.status()
            )));
        }
        if !resp.status().is_success() {
            return Err(HermesError::Unavailable);
        }

        let mut snapshot: HermesRunSnapshot = resp
            .json()
            .await
            .map_err(|e| HermesError::MalformedOutput(e.to_string()))?;
        enforce_output_limit(&mut snapshot, max_bytes);
        Ok(snapshot)
    }

    async fn get_run_status(
        &self,
        external_run_id: &str,
    ) -> Result<HermesRunSnapshot, HermesError> {
        let url = format!("{}/v1/runs/{}", self.base_url, external_run_id);
        let resp = self
            .apply_auth(self.client.get(&url))
            .send()
            .await
            .map_err(|e| {
                if e.is_timeout() {
                    HermesError::Timeout
                } else {
                    HermesError::Unavailable
                }
            })?;

        if !resp.status().is_success() {
            return Err(HermesError::Unavailable);
        }

        let mut snapshot: HermesRunSnapshot = resp
            .json()
            .await
            .map_err(|e| HermesError::MalformedOutput(e.to_string()))?;
        enforce_output_limit(&mut snapshot, DEFAULT_MAX_OUTPUT_BYTES);
        Ok(snapshot)
    }

    async fn cancel_run(&self, external_run_id: &str) -> Result<HermesRunSnapshot, HermesError> {
        let url = format!("{}/v1/runs/{}/cancel", self.base_url, external_run_id);
        let resp = self
            .apply_auth(self.client.post(&url))
            .send()
            .await
            .map_err(|e| {
                if e.is_timeout() {
                    HermesError::Timeout
                } else {
                    HermesError::Unavailable
                }
            })?;

        if !resp.status().is_success() {
            return Err(HermesError::Unavailable);
        }

        let mut snapshot: HermesRunSnapshot = resp
            .json()
            .await
            .map_err(|e| HermesError::MalformedOutput(e.to_string()))?;
        enforce_output_limit(&mut snapshot, DEFAULT_MAX_OUTPUT_BYTES);
        Ok(snapshot)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn unconfigured_runtime_returns_not_configured() {
        let rt = UnconfiguredHermesRuntime;
        assert!(matches!(
            rt.health_check().await.unwrap_err(),
            HermesError::NotConfigured
        ));
    }

    #[tokio::test]
    async fn rejects_delegation_without_allowed_capabilities() {
        let adapter = HttpHermesAdapter::new("http://127.0.0.1:9999".to_string(), None, 5).unwrap();
        let err = adapter
            .start_run(HermesDelegationRequest {
                schema_version: HERMES_CONTRACT_VERSION_V1.to_string(),
                task_id: Uuid::now_v7(),
                instruction: "Do something".to_string(),
                allowed_capabilities: vec![],
                workspace_scope: None,
                timeout_secs: 30,
                max_output_bytes: 1024,
            })
            .await
            .unwrap_err();
        assert!(matches!(err, HermesError::Rejected(_)));
    }

    #[test]
    fn enforces_output_truncation_limit() {
        let mut snap = HermesRunSnapshot {
            external_run_id: "run_1".to_string(),
            status: HermesRunStatus::Completed,
            summary: Some("a".repeat(200)),
            evidence: None,
            error_code: None,
        };
        enforce_output_limit(&mut snap, 64);
        assert_eq!(snap.summary.unwrap().len(), 64);
    }
}
