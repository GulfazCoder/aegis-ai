use std::env;
use std::fmt;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("missing required environment variable: {0}")]
    MissingVar(&'static str),
    #[error("invalid value for {0}: {1}")]
    InvalidVar(&'static str, String),
}

#[derive(Clone, PartialEq, Eq)]
pub struct AegisConfig {
    pub env: String,
    pub bind_address: String,
    pub port: u16,
    pub log_level: String,
    pub database_url: Option<String>,
    pub redis_url: Option<String>,
    pub gemini_api_key: Option<String>,
    pub gemini_model_id: String,
    pub hermes_base_url: Option<String>,
    pub hermes_auth_token: Option<String>,
    pub token_signing_key: String,
    pub encryption_key: String,
}

impl fmt::Debug for AegisConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AegisConfig")
            .field("env", &self.env)
            .field("bind_address", &self.bind_address)
            .field("port", &self.port)
            .field("log_level", &self.log_level)
            .field(
                "database_url",
                &self.database_url.as_ref().map(|_| "[REDACTED]"),
            )
            .field("redis_url", &self.redis_url.as_ref().map(|_| "[REDACTED]"))
            .field(
                "gemini_api_key",
                &self.gemini_api_key.as_ref().map(|_| "[REDACTED]"),
            )
            .field("gemini_model_id", &self.gemini_model_id)
            .field("hermes_base_url", &self.hermes_base_url)
            .field(
                "hermes_auth_token",
                &self.hermes_auth_token.as_ref().map(|_| "[REDACTED]"),
            )
            .field("token_signing_key", &"[REDACTED]")
            .field("encryption_key", &"[REDACTED]")
            .finish()
    }
}

impl AegisConfig {
    /// Loads configuration from environment variables with safe defaults for M0 development.
    /// Fails if required security keys are missing in non-development environments.
    pub fn from_env() -> Result<Self, ConfigError> {
        let _ = dotenvy::dotenv();
        Self::from_lookup(|key| env::var(key).ok())
    }

    pub fn from_lookup<F>(lookup: F) -> Result<Self, ConfigError>
    where
        F: Fn(&str) -> Option<String>,
    {
        let env_mode = lookup("AEGIS_ENV").unwrap_or_else(|| "development".to_string());
        let bind_address = lookup("AEGIS_BIND_ADDRESS").unwrap_or_else(|| "127.0.0.1".to_string());
        let port_raw = lookup("AEGIS_PORT").unwrap_or_else(|| "8080".to_string());
        let port = port_raw
            .parse::<u16>()
            .map_err(|_| ConfigError::InvalidVar("AEGIS_PORT", port_raw))?;
        let log_level = lookup("AEGIS_LOG_LEVEL").unwrap_or_else(|| "info".to_string());

        let token_signing_key = lookup("AEGIS_TOKEN_SIGNING_KEY").filter(|s| !s.is_empty());
        let encryption_key = lookup("AEGIS_ENCRYPTION_KEY").filter(|s| !s.is_empty());

        let (token_signing_key, encryption_key) = if env_mode == "development" {
            (
                token_signing_key
                    .unwrap_or_else(|| "dev-only-signing-key-replace-in-prod".to_string()),
                encryption_key
                    .unwrap_or_else(|| "dev-only-encryption-key-replace-in-prod".to_string()),
            )
        } else {
            (
                token_signing_key.ok_or(ConfigError::MissingVar("AEGIS_TOKEN_SIGNING_KEY"))?,
                encryption_key.ok_or(ConfigError::MissingVar("AEGIS_ENCRYPTION_KEY"))?,
            )
        };

        Ok(Self {
            env: env_mode,
            bind_address,
            port,
            log_level,
            database_url: lookup("DATABASE_URL").filter(|s| !s.is_empty()),
            redis_url: lookup("REDIS_URL").filter(|s| !s.is_empty()),
            gemini_api_key: lookup("GEMINI_API_KEY").filter(|s| !s.is_empty()),
            gemini_model_id: lookup("GEMINI_MODEL_ID")
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "gemini-2.5-flash".to_string()),
            hermes_base_url: lookup("HERMES_BASE_URL").filter(|s| !s.is_empty()),
            hermes_auth_token: lookup("HERMES_AUTH_TOKEN").filter(|s| !s.is_empty()),
            token_signing_key,
            encryption_key,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn debug_redacts_secrets() {
        let mut map = HashMap::new();
        map.insert("GEMINI_API_KEY", "AIzaSuperSecretKey");
        map.insert("AEGIS_TOKEN_SIGNING_KEY", "super-secret-signing");
        map.insert("AEGIS_ENCRYPTION_KEY", "super-secret-encryption");
        map.insert("DATABASE_URL", "postgres://user:pass@localhost/db");

        let cfg = AegisConfig::from_lookup(|k| map.get(k).map(|v| (*v).to_string())).unwrap();
        let dbg = format!("{cfg:?}");

        assert!(!dbg.contains("AIzaSuperSecretKey"));
        assert!(!dbg.contains("super-secret-signing"));
        assert!(!dbg.contains("super-secret-encryption"));
        assert!(!dbg.contains("postgres://user:pass"));
        assert!(dbg.contains("[REDACTED]"));
    }

    #[test]
    fn production_requires_signing_and_encryption_keys() {
        let mut map = HashMap::new();
        map.insert("AEGIS_ENV", "production");

        let err = AegisConfig::from_lookup(|k| map.get(k).map(|v| (*v).to_string())).unwrap_err();
        assert!(matches!(
            err,
            ConfigError::MissingVar("AEGIS_TOKEN_SIGNING_KEY")
        ));
    }
}
