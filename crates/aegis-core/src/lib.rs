pub mod auth;
pub mod chat;
pub mod delegation;
pub mod devices;
pub mod tasks;
pub mod verifier;

use aegis_domain::TaskStatus;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("invalid task state transition from {from:?} to {to:?}")]
    InvalidTransition { from: TaskStatus, to: TaskStatus },
}

/// Validates a canonical task state transition in Aegis Core (RULE-010).
pub fn validate_transition(from: TaskStatus, to: TaskStatus) -> Result<(), CoreError> {
    if from.can_transition_to(to) {
        Ok(())
    } else {
        Err(CoreError::InvalidTransition { from, to })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_transition() {
        let err = validate_transition(TaskStatus::Created, TaskStatus::Completed).unwrap_err();
        assert!(matches!(err, CoreError::InvalidTransition { .. }));
    }
}
