//! Event payloads and the `CoreEvent` enum. Tauri event name = `forge://` + snake_case.

use crate::types::{
    ArchGraph, Conflict, ContextStatus, ErrorItem, GitInfo, PendingFile, ProcessInfo, SessionInfo,
    Snapshot, TranscriptItem, UsageInfo,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptAppended {
    pub session_id: String,
    pub item: TranscriptItem,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamDelta {
    pub session_id: String,
    pub item_id: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalOutput {
    pub process_id: String,
    pub data: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ErrorCleared {
    pub id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FsChanged {
    pub paths: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[allow(clippy::large_enum_variant)]
pub enum CoreEvent {
    Snapshot(Snapshot),
    SessionUpdated(SessionInfo),
    TranscriptAppended(TranscriptAppended),
    StreamDelta(StreamDelta),
    PendingChanged(Vec<PendingFile>),
    ConflictRaised(Conflict),
    ConflictUpdated(Conflict),
    ProcessUpdated(ProcessInfo),
    TerminalOutput(TerminalOutput),
    ErrorRaised(ErrorItem),
    ErrorCleared(ErrorCleared),
    UsageUpdated(UsageInfo),
    ContextStatusChanged(ContextStatus),
    FsChanged(FsChanged),
    ArchUpdated(ArchGraph),
    GitUpdated(GitInfo),
}

impl CoreEvent {
    pub fn name(&self) -> &'static str {
        match self {
            CoreEvent::Snapshot(_) => "forge://snapshot",
            CoreEvent::SessionUpdated(_) => "forge://session_updated",
            CoreEvent::TranscriptAppended(_) => "forge://transcript_appended",
            CoreEvent::StreamDelta(_) => "forge://stream_delta",
            CoreEvent::PendingChanged(_) => "forge://pending_changed",
            CoreEvent::ConflictRaised(_) => "forge://conflict_raised",
            CoreEvent::ConflictUpdated(_) => "forge://conflict_updated",
            CoreEvent::ProcessUpdated(_) => "forge://process_updated",
            CoreEvent::TerminalOutput(_) => "forge://terminal_output",
            CoreEvent::ErrorRaised(_) => "forge://error_raised",
            CoreEvent::ErrorCleared(_) => "forge://error_cleared",
            CoreEvent::UsageUpdated(_) => "forge://usage_updated",
            CoreEvent::ContextStatusChanged(_) => "forge://context_status_changed",
            CoreEvent::FsChanged(_) => "forge://fs_changed",
            CoreEvent::ArchUpdated(_) => "forge://arch_updated",
            CoreEvent::GitUpdated(_) => "forge://git_updated",
        }
    }

    /// Serialize the inner payload directly (no wrapper object).
    pub fn payload(&self) -> serde_json::Value {
        match self {
            CoreEvent::Snapshot(v) => serde_json::to_value(v),
            CoreEvent::SessionUpdated(v) => serde_json::to_value(v),
            CoreEvent::TranscriptAppended(v) => serde_json::to_value(v),
            CoreEvent::StreamDelta(v) => serde_json::to_value(v),
            CoreEvent::PendingChanged(v) => serde_json::to_value(v),
            CoreEvent::ConflictRaised(v) => serde_json::to_value(v),
            CoreEvent::ConflictUpdated(v) => serde_json::to_value(v),
            CoreEvent::ProcessUpdated(v) => serde_json::to_value(v),
            CoreEvent::TerminalOutput(v) => serde_json::to_value(v),
            CoreEvent::ErrorRaised(v) => serde_json::to_value(v),
            CoreEvent::ErrorCleared(v) => serde_json::to_value(v),
            CoreEvent::UsageUpdated(v) => serde_json::to_value(v),
            CoreEvent::ContextStatusChanged(v) => serde_json::to_value(v),
            CoreEvent::FsChanged(v) => serde_json::to_value(v),
            CoreEvent::ArchUpdated(v) => serde_json::to_value(v),
            CoreEvent::GitUpdated(v) => serde_json::to_value(v),
        }
        .unwrap_or(serde_json::Value::Null)
    }
}
