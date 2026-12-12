use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

fn default_models() -> ModelSettings {
    ModelSettings {
        architect: "deepseek-pro".to_string(),
        builder: "deepseek-flash".to_string(),
    }
}

fn default_editor() -> EditorSettings {
    EditorSettings {
        font_size: 13,
        word_wrap: false,
        default_view: "changes".to_string(),
    }
}

// ---------- String enums ----------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Role { Architect, Backend, Tests, Custom }

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SessionState { Idle, Queued, Running, WaitingForUser, Error }

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ChangeKind { New, Modified, Deleted }

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ReviewStatus { Pending, Accepted, Rejected, Stale }

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DiffOp { Context, Add, Remove }

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ConflictStatus { Open, Approved, Kept, Discussing }

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ConflictDecision { Approve, Keep, Discuss }

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GateMode { Hard, Warn }

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ErrorSource { Agent, Terminal, Core }

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ProcessState { Running, Exited, Failed }

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NodeKind { Layer, Module }

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NodeStatus { Unchanged, New, Modified, Planned }

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ToolCallStatus { Running, Ok, Error }

// ---------- Session / context ----------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionInfo {
    pub id: String,
    pub name: String,
    pub role: Role,
    pub state: SessionState,
    pub model: String,
    pub progress: f64,
    pub step_label: String,
    pub started_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextFileState {
    pub name: String,
    pub path: String,
    pub order: u32,
    pub enabled: bool,
    pub loaded: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextStatus {
    pub files: Vec<ContextFileState>,
    pub all_loaded: bool,
    pub tokens: u64,
    pub mode: GateMode,
}

impl Default for ContextStatus {
    fn default() -> Self {
        Self { files: Vec::new(), all_loaded: false, tokens: 0, mode: GateMode::Hard }
    }
}

// ---------- Review / diff ----------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingFile {
    pub path: String,
    pub kind: ChangeKind,
    pub status: ReviewStatus,
    pub session_id: String,
    pub original_hash: Option<String>,
    pub proposed_hash: String,
    pub additions: u32,
    pub deletions: u32,
    pub mentioned_in_summary: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffLine {
    pub op: DiffOp,
    pub old_no: Option<u32>,
    pub new_no: Option<u32>,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileDiff {
    pub path: String,
    pub original: String,
    pub proposed: String,
    pub proposed_hash: String,
    pub lines: Vec<DiffLine>,
    pub additions: u32,
    pub deletions: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Conflict {
    pub id: String,
    pub session_id: String,
    pub rule_source: String,
    pub rule: String,
    pub description: String,
    pub evidence: Vec<String>,
    pub proposed_flow: Vec<String>,
    pub reasoning: String,
    pub status: ConflictStatus,
    pub created_at: i64,
}

// ---------- Transcript (tagged union) ----------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum TranscriptItem {
    UserMessage { id: String, text: String, ts: i64 },
    AgentMessage { id: String, text: String, ts: i64 },
    ToolCall {
        id: String,
        name: String,
        summary: String,
        status: ToolCallStatus,
        duration_ms: Option<u64>,
        ts: i64,
    },
    ContextLoaded { id: String, files: Vec<String>, tokens: u64, ts: i64 },
    ReviewRequest {
        id: String,
        path: String,
        additions: u32,
        deletions: u32,
        kind: ChangeKind,
        ts: i64,
    },
    ConflictRaised { id: String, conflict_id: String, ts: i64 },
    Error { id: String, message: String, ts: i64 },
}

// ---------- Processes / errors / usage / git ----------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessInfo {
    pub id: String,
    pub label: String,
    pub command: String,
    pub state: ProcessState,
    pub port: Option<u16>,
    pub error_count: u32,
    pub started_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ErrorItem {
    pub id: String,
    pub source: ErrorSource,
    pub title: String,
    pub detail: String,
    pub session_id: Option<String>,
    pub process_id: Option<String>,
    pub ts: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UsageInfo {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cost_usd: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct GitInfo {
    pub branch: String,
    pub dirty: bool,
}

// ---------- Filesystem ----------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DirEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileContent {
    pub path: String,
    pub content: String,
    pub hash: String,
    pub language: String,
}

// ---------- Architecture graph ----------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchNode {
    pub id: String,
    pub label: String,
    pub kind: NodeKind,
    pub status: NodeStatus,
    pub path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchEdge {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ArchGraph {
    pub nodes: Vec<ArchNode>,
    pub edges: Vec<ArchEdge>,
}

// ---------- Settings ----------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ModelSettings {
    pub architect: String,
    pub builder: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorSettings {
    pub font_size: u32,
    pub word_wrap: bool,
    pub default_view: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub provider: String,
    pub base_url: String,
    pub api_key_set: bool,
    pub models: ModelSettings,
    pub session_budget_usd: f64,
    pub gate_mode: GateMode,
    pub reread_context: bool,
    pub approve_shell_commands: bool,
    pub protected_paths: Vec<String>,
    pub editor: EditorSettings,
    pub theme: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            provider: "deepseek".to_string(),
            base_url: "https://api.deepseek.com".to_string(),
            api_key_set: false,
            models: default_models(),
            session_budget_usd: 5.0,
            gate_mode: GateMode::Hard,
            reread_context: true,
            approve_shell_commands: true,
            protected_paths: Vec::new(),
            editor: default_editor(),
            theme: "materialDark".to_string(),
        }
    }
}

// ---------- Snapshot ----------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub project_root: Option<String>,
    pub project_name: String,
    pub git: GitInfo,
    pub sessions: Vec<SessionInfo>,
    pub transcripts: BTreeMap<String, Vec<TranscriptItem>>,
    pub pending: Vec<PendingFile>,
    pub conflicts: Vec<Conflict>,
    pub processes: Vec<ProcessInfo>,
    pub errors: Vec<ErrorItem>,
    pub usage: UsageInfo,
    pub context: ContextStatus,
    pub settings: Settings,
    pub arch: ArchGraph,
}