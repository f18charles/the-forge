use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ErrorCode {
    HashMismatch,
    ContextNotLoaded,
    PathEscapes,
    NotFound,
    ProtectedPath,
    BudgetExceeded,
    Provider,
    Io,
    Invalid,
    Internal,
}

impl ErrorCode {
    pub fn as_str(&self) -> &'static str {
        match self {
            ErrorCode::HashMismatch => "hashMismatch",
            ErrorCode::ContextNotLoaded => "contextNotLoaded",
            ErrorCode::PathEscapes => "pathEscapes",
            ErrorCode::NotFound => "notFound",
            ErrorCode::ProtectedPath => "protectedPath",
            ErrorCode::BudgetExceeded => "budgetExceeded",
            ErrorCode::Provider => "provider",
            ErrorCode::Io => "io",
            ErrorCode::Invalid => "invalid",
            ErrorCode::Internal => "internal",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForgeError {
    pub code: ErrorCode,
    pub message: String,
}

impl ForgeError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
    pub fn hash_mismatch(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::HashMismatch, message)
    }
    pub fn context_not_loaded(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::ContextNotLoaded, message)
    }
    pub fn path_escapes(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::PathEscapes, message)
    }
    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::NotFound, message)
    }
    pub fn protected_path(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::ProtectedPath, message)
    }
    pub fn budget_exceeded(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::BudgetExceeded, message)
    }
    pub fn provider(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Provider, message)
    }
    pub fn io(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Io, message)
    }
    pub fn invalid(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Invalid, message)
    }
    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Internal, message)
    }
}

impl fmt::Display for ForgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code.as_str(), self.message)
    }
}

impl std::error::Error for ForgeError {}

impl From<std::io::Error> for ForgeError {
    fn from(e: std::io::Error) -> Self {
        ForgeError::io(e.to_string())
    }
}

impl From<serde_json::Error> for ForgeError {
    fn from(e: serde_json::Error) -> Self {
        ForgeError::invalid(e.to_string())
    }
}

pub type ForgeResult<T> = Result<T, ForgeError>;
