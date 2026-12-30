use tracing_subscriber::{fmt, EnvFilter};
use uuid::Uuid;

/// Initializes structured tracing with environment-appropriate formatting.
pub fn init_tracing(env_mode: &str, log_level: &str) {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(log_level));
    if env_mode == "production" {
        let _ = fmt()
            .with_env_filter(filter)
            .json()
            .with_current_span(true)
            .try_init();
    } else {
        let _ = fmt().with_env_filter(filter).try_init();
    }
}

/// Generates a new correlation identifier for request and task tracing.
pub fn new_correlation_id() -> Uuid {
    Uuid::now_v7()
}

/// Masks a secret string so only its presence is observable in diagnostics.
pub fn redact_secret(value: Option<&str>) -> &'static str {
    match value {
        Some(v) if !v.is_empty() => "[REDACTED]",
        _ => "[UNSET]",
    }
}
