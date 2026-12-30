use serde::{Deserialize, Serialize};
use sf_core::Error;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ErrorCode {
    InvalidParams,
    UnknownMethod,
    NotFound,
    Offline,
    Unsupported,
    Denied,
    LocalOnly,
    Held,
    Conflict,
    Failed,
}

/// `message` 給開發者看，畫面用 `code` 查自己的文字。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApiError {
    pub code: ErrorCode,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
}

impl ApiError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            target: None,
        }
    }

    pub(crate) fn invalid(message: impl std::fmt::Display) -> Self {
        Self::new(ErrorCode::InvalidParams, message.to_string())
    }

    pub(crate) fn not_found(id: &str) -> Self {
        Error::NotFound(id.to_owned()).into()
    }

    pub(crate) fn local_only() -> Self {
        Error::LocalOnly.into()
    }
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ApiError {}

impl From<Error> for ApiError {
    fn from(error: Error) -> Self {
        let message = error.to_string();
        let (code, target) = match error {
            Error::NotFound(id) => (ErrorCode::NotFound, Some(id)),
            Error::Offline(id) => (ErrorCode::Offline, Some(id)),
            Error::Held(id) => (ErrorCode::Held, Some(id)),
            Error::Conflict(id) => (ErrorCode::Conflict, Some(id)),
            Error::Unsupported(_) => (ErrorCode::Unsupported, None),
            Error::LocalOnly => (ErrorCode::LocalOnly, None),
            Error::Invalid(_) => (ErrorCode::InvalidParams, None),
            Error::Shortcut(problem) => (ErrorCode::InvalidParams, Some(problem.code().to_owned())),
        };
        Self {
            code,
            message,
            target,
        }
    }
}
