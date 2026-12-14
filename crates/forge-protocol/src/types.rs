use crate::providers::ProviderConfig;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

fn default_models() -> ModelSettings {
    ModelSettings {
        architect: ModelRef {
            provider: "deepseek".to_string(),
            model: "deepseek-v4-pro".to_string(),
        },
        builder: ModelRef {
            provider: "deepseek".to_string(),
            model: "deepseek-flash".to_string(),
        },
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
pub enum Role {
    Architect,
    Backend,
    Tests,
    Custom,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SessionState {
    Idle,
    Queued,
    Running,
    WaitingForUser,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ChangeKind {
    New,
    Modified,
    Deleted,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ReviewStatus {
    Pending,
    Accepted,
    Rejected,
    Stale,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DiffOp {
    Context,
    Add,
    Remove,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ConflictStatus {
    Open,
    Approved,
    Kept,
    Discussing,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ConflictDecision {
    Approve,
    Keep,
    Discuss,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GateMode {
    Hard,
    Warn,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ErrorSource {
    Agent,
    Terminal,
    Core,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ProcessState {
    Running,
    Exited,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NodeKind {
    Layer,
    Module,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NodeStatus {
    Unchanged,
    New,
    Modified,
    Planned,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ToolCallStatus {
    Running,
    Ok,
    Error,
}

// ---------- Session / context ----------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionInfo {
    pub id: String,
    pub name: String,
    pub role: Role,
    pub state: SessionState,
    pub model: String,
    #[serde(default)]
    pub provider: String,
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
        Self {
            files: Vec::new(),
            all_loaded: false,
            tokens: 0,
            mode: GateMode::Hard,
        }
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
    UserMessage {
        id: String,
        text: String,
        ts: i64,
    },
    AgentMessage {
        id: String,
        text: String,
        ts: i64,
    },
    Reasoning {
        id: String,
        text: String,
        ts: i64,
    },
    ToolCall {
        id: String,
        name: String,
        summary: String,
        status: ToolCallStatus,
        duration_ms: Option<u64>,
        ts: i64,
    },
    ContextLoaded {
        id: String,
        files: Vec<String>,
        tokens: u64,
        ts: i64,
    },
    ReviewRequest {
        id: String,
        path: String,
        additions: u32,
        deletions: u32,
        kind: ChangeKind,
        ts: i64,
    },
    ConflictRaised {
        id: String,
        conflict_id: String,
        ts: i64,
    },
    Error {
        id: String,
        message: String,
        ts: i64,
    },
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
pub struct UsageBreakdown {
    pub system_prompt: u64,
    pub context_bundle: u64,
    pub history: u64,
    pub tool_outputs: u64,
    pub file_reads: u64,
    pub user_messages: u64,
    pub output: u64,
    pub reasoning: u64,
    /// True when the provider omitted usage and the breakdown is estimated.
    #[serde(default)]
    pub estimated: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UsageInfo {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cost_usd: f64,
    /// True when the provider omitted usage and the numbers were estimated.
    #[serde(default)]
    pub estimated: bool,
    #[serde(default)]
    pub breakdown: UsageBreakdown,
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
pub struct ModelRef {
    pub provider: String,
    pub model: String,
}

impl ModelRef {
    pub fn new(provider: &str, model: &str) -> Self {
        Self {
            provider: provider.to_string(),
            model: model.to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ModelSettings {
    pub architect: ModelRef,
    pub builder: ModelRef,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum ReasoningLevel {
    #[default]
    Off,
    Low,
    High,
    Max,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReasoningSettings {
    pub architect: ReasoningLevel,
    pub builder: ReasoningLevel,
}

impl Default for ReasoningSettings {
    fn default() -> Self {
        Self {
            architect: ReasoningLevel::High,
            builder: ReasoningLevel::Off,
        }
    }
}

impl ReasoningSettings {
    pub fn for_role(&self, role: &Role) -> ReasoningLevel {
        match role {
            Role::Architect => self.architect,
            _ => self.builder,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchFile {
    pub path: String,
    #[serde(default)]
    pub staged: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SearchFilesResult {
    pub files: Vec<SearchFile>,
    pub truncated: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextMatch {
    pub path: String,
    pub line: u32,
    pub column: u32,
    pub text: String,
    #[serde(default)]
    pub staged: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SearchTextResult {
    pub matches: Vec<TextMatch>,
    pub truncated: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShellProfile {
    pub id: String,
    pub name: String,
    pub path: String,
    #[serde(default)]
    pub args: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct TerminalSettings {
    /// Empty means the first detected profile.
    #[serde(default)]
    pub default_profile: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorSettings {
    pub font_size: u32,
    pub word_wrap: bool,
    pub default_view: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub enum Theme {
    MaterialDark,
}

impl From<String> for Theme {
    /// Only one theme exists; unknown values fall back to it.
    fn from(_value: String) -> Self {
        Theme::MaterialDark
    }
}

impl From<Theme> for String {
    fn from(_value: Theme) -> Self {
        "materialDark".to_string()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    /// Id of the provider that new sessions use by default.
    pub provider: String,
    #[serde(default = "crate::providers::default_providers")]
    pub providers: Vec<ProviderConfig>,
    pub models: ModelSettings,
    #[serde(default)]
    pub reasoning: ReasoningSettings,
    pub session_budget_usd: f64,
    pub gate_mode: GateMode,
    pub reread_context: bool,
    pub approve_shell_commands: bool,
    pub protected_paths: Vec<String>,
    pub editor: EditorSettings,
    #[serde(default)]
    pub terminal: TerminalSettings,
    pub theme: Theme,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            provider: "deepseek".to_string(),
            providers: crate::providers::default_providers(),
            models: default_models(),
            reasoning: ReasoningSettings::default(),
            session_budget_usd: 5.0,
            gate_mode: GateMode::Hard,
            reread_context: true,
            approve_shell_commands: true,
            protected_paths: Vec::new(),
            editor: default_editor(),
            terminal: TerminalSettings::default(),
            theme: Theme::MaterialDark,
        }
    }
}

// ---------- Provider diagnostics ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ProviderErrorKind {
    Auth,
    ModelNotFound,
    RateLimit,
    Network,
    Tls,
    Timeout,
    BadRequest,
    Server,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderError {
    pub kind: ProviderErrorKind,
    pub message: String,
    pub hint: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderTestResult {
    pub ok: bool,
    pub latency_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<ProviderError>,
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
    #[serde(default)]
    pub usage_breakdown: UsageBreakdown,
    pub context: ContextStatus,
    pub settings: Settings,
    pub arch: ArchGraph,
}
#[cfg(test)]
mod settings_tests {
    use super::*;

    #[test]
    fn default_models_use_accepted_deepseek_ids() {
        let s = Settings::default();
        assert_eq!(s.models.architect.provider, "deepseek");
        assert_eq!(s.models.architect.model, "deepseek-v4-pro");
        assert_eq!(s.models.builder.model, "deepseek-flash");
    }

    #[test]
    fn reasoning_defaults_are_per_role() {
        let s = Settings::default();
        assert_eq!(s.reasoning.architect, ReasoningLevel::High);
        assert_eq!(s.reasoning.builder, ReasoningLevel::Off);
    }

    #[test]
    fn settings_without_reasoning_field_get_role_defaults() {
        let mut json = serde_json::to_value(Settings::default()).unwrap();
        json.as_object_mut().unwrap().remove("reasoning");
        let s: Settings = serde_json::from_value(json).unwrap();
        assert_eq!(s.reasoning.architect, ReasoningLevel::High);
        assert_eq!(s.reasoning.builder, ReasoningLevel::Off);
    }

    #[test]
    fn settings_without_providers_get_the_presets() {
        let mut json = serde_json::to_value(Settings::default()).unwrap();
        json.as_object_mut().unwrap().remove("providers");
        let s: Settings = serde_json::from_value(json).unwrap();
        assert!(s.providers.iter().any(|p| p.id == "deepseek"));
        assert_eq!(s.provider, "deepseek");
    }

    #[test]
    fn theme_keeps_its_json_name() {
        let json = serde_json::to_value(Settings::default()).unwrap();
        assert_eq!(json["theme"], "materialDark");
        assert_eq!(json["provider"], "deepseek");
    }
}
