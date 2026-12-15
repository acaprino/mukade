//! What a command answers when it cannot do what it was asked: a kind the interface can act on, the
//! words of `mukade`, and the exit code its command line would have used. `mukade serve` sends it
//! in this form (`docs/usage/automation.md`, "mukade serve"); the window passes it on as it came.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CmdError {
    /// `refused` (nothing changed), `not_found`, `failed`, `unreachable` (the chat service).
    pub kind: String,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i32>,
}

impl CmdError {
    pub fn refused(message: impl Into<String>) -> Self {
        Self::new("refused", message, Some(2))
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new("not_found", message, Some(2))
    }

    pub fn failed(message: impl Into<String>) -> Self {
        Self::new("failed", message, None)
    }

    /// A failure of another command line (`vago`), with the exit code it ended with.
    pub fn failed_with(message: impl Into<String>, exit_code: Option<i32>) -> Self {
        Self::new("failed", message, exit_code)
    }

    fn new(kind: &str, message: impl Into<String>, exit_code: Option<i32>) -> Self {
        Self {
            kind: kind.to_string(),
            message: message.into(),
            exit_code,
        }
    }
}

impl std::fmt::Display for CmdError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

pub type CmdResult<T> = Result<T, CmdError>;

/// Whether a request failed before submission, returned an error, or has an unknown outcome.
#[derive(Debug)]
pub enum RequestError {
    BeforeSend(CmdError),
    Rejected(CmdError),
    Unknown(CmdError),
}

impl From<CmdError> for RequestError {
    fn from(error: CmdError) -> Self {
        Self::BeforeSend(error)
    }
}

impl From<RequestError> for CmdError {
    fn from(error: RequestError) -> Self {
        match error {
            RequestError::BeforeSend(error)
            | RequestError::Rejected(error)
            | RequestError::Unknown(error) => error,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wire_form_names_kind_and_message_and_omits_a_missing_code() {
        let json = serde_json::to_value(CmdError::failed("service stopped")).unwrap();
        assert_eq!(
            json,
            serde_json::json!({"kind": "failed", "message": "service stopped"})
        );
        let answered: CmdError = serde_json::from_value(
            serde_json::json!({"kind": "not_found", "message": "gone", "exit_code": 2}),
        )
        .unwrap();
        assert_eq!(answered, CmdError::not_found("gone"));
    }
}
