// Mirrors 00_CONTEXT_AND_TREE.md §5. Keep names identical to Rust.

export type Role = "architect" | "backend" | "tests" | "custom";
export type SessionState = "idle" | "queued" | "running" | "waitingForUser" | "error";
export type ChangeKind = "new" | "modified" | "deleted";
export type ReviewStatus = "pending" | "accepted" | "rejected" | "stale";
export type DiffOp = "context" | "add" | "remove";
export type ConflictStatus = "open" | "approved" | "kept" | "discussing";
export type ConflictDecision = "approve" | "keep" | "discuss";
export type GateMode = "hard" | "warn";
export type ErrorSource = "agent" | "terminal" | "core";
export type ProcessState = "running" | "exited" | "failed";
export type NodeKind = "layer" | "module";
export type NodeStatus = "unchanged" | "new" | "modified" | "planned";
export type ReasoningLevel = "off" | "low" | "high" | "max";
export type ProviderKind = "openai" | "anthropic";

export interface SessionInfo {
  id: string;
  name: string;
  role: Role;
  state: SessionState;
  model: string;
  provider: string;
  progress: number;
  stepLabel: string;
  startedAt: number;
}

export interface ContextFileState {
  name: string;
  path: string;
  order: number;
  enabled: boolean;
  loaded: boolean;
}
export interface ContextStatus {
  files: ContextFileState[];
  allLoaded: boolean;
  tokens: number;
  mode: GateMode;
}

export interface PendingFile {
  path: string;
  kind: ChangeKind;
  status: ReviewStatus;
  sessionId: string;
  originalHash: string | null;
  proposedHash: string;
  additions: number;
  deletions: number;
  mentionedInSummary: boolean;
}
export interface DiffLine {
  op: DiffOp;
  oldNo: number | null;
  newNo: number | null;
  text: string;
}
export interface FileDiff {
  path: string;
  original: string;
  proposed: string;
  proposedHash: string;
  lines: DiffLine[];
  additions: number;
  deletions: number;
}

export interface Conflict {
  id: string;
  sessionId: string;
  ruleSource: string;
  rule: string;
  description: string;
  evidence: string[];
  proposedFlow: string[];
  reasoning: string;
  status: ConflictStatus;
  createdAt: number;
}

export type TranscriptItem =
  | { type: "userMessage"; id: string; text: string; ts: number }
  | { type: "agentMessage"; id: string; text: string; ts: number }
  | { type: "reasoning"; id: string; text: string; ts: number }
  | {
      type: "toolCall";
      id: string;
      name: string;
      summary: string;
      status: "running" | "ok" | "error";
      durationMs: number | null;
      ts: number;
    }
  | { type: "contextLoaded"; id: string; files: string[]; tokens: number; ts: number }
  | {
      type: "reviewRequest";
      id: string;
      path: string;
      additions: number;
      deletions: number;
      kind: ChangeKind;
      ts: number;
    }
  | { type: "conflictRaised"; id: string; conflictId: string; ts: number }
  | { type: "error"; id: string; message: string; ts: number };

export interface ProcessInfo {
  id: string;
  label: string;
  command: string;
  state: ProcessState;
  port: number | null;
  errorCount: number;
  startedAt: number;
}
export interface ErrorItem {
  id: string;
  source: ErrorSource;
  title: string;
  detail: string;
  sessionId: string | null;
  processId: string | null;
  ts: number;
}
export interface UsageBreakdown {
  systemPrompt: number;
  contextBundle: number;
  history: number;
  toolOutputs: number;
  fileReads: number;
  userMessages: number;
  output: number;
  reasoning: number;
  estimated: boolean;
}
export interface UsageInfo {
  inputTokens: number;
  outputTokens: number;
  costUsd: number;
  estimated: boolean;
  breakdown?: UsageBreakdown;
}
export interface GitInfo {
  branch: string;
  dirty: boolean;
}
export interface DirEntry {
  name: string;
  path: string;
  isDir: boolean;
}
export interface FileContent {
  path: string;
  content: string;
  hash: string;
  language: string;
}

export interface ArchNode {
  id: string;
  label: string;
  kind: NodeKind;
  status: NodeStatus;
  path: string | null;
}
export interface ArchEdge {
  from: string;
  to: string;
}
export interface ArchGraph {
  nodes: ArchNode[];
  edges: ArchEdge[];
}

export interface ModelRef {
  provider: string;
  model: string;
}
export interface ModelSettings {
  architect: ModelRef;
  builder: ModelRef;
}
export interface SearchFile {
  path: string;
  staged: boolean;
}
export interface SearchFilesResult {
  files: SearchFile[];
  truncated: boolean;
}
export interface TextMatch {
  path: string;
  line: number;
  column: number;
  text: string;
  staged: boolean;
}
export interface SearchTextResult {
  matches: TextMatch[];
  truncated: boolean;
}
export interface ShellProfile {
  id: string;
  name: string;
  path: string;
  args: string[];
}
export interface TerminalSettings {
  defaultProfile: string;
}
export interface ModelInfo {
  id: string;
  name: string;
  contextWindow: number | null;
  supportsTools: boolean;
  supportsReasoning: boolean;
}
export interface ProviderConfig {
  id: string;
  name: string;
  kind: ProviderKind;
  baseUrl: string;
  headers: Record<string, string>;
  models: ModelInfo[];
  apiKeySet: boolean;
}
export type ProviderErrorKind =
  | "auth"
  | "modelNotFound"
  | "rateLimit"
  | "network"
  | "tls"
  | "timeout"
  | "badRequest"
  | "server";
export interface ProviderError {
  kind: ProviderErrorKind;
  message: string;
  hint: string;
}
export interface ProviderTestResult {
  ok: boolean;
  latencyMs: number;
  error?: ProviderError;
}
export interface ReasoningSettings {
  architect: ReasoningLevel;
  builder: ReasoningLevel;
}
export interface EditorSettings {
  fontSize: number;
  wordWrap: boolean;
  defaultView: "edit" | "changes";
}
export interface Settings {
  provider: string;
  providers: ProviderConfig[];
  models: ModelSettings;
  reasoning: ReasoningSettings;
  sessionBudgetUsd: number;
  gateMode: GateMode;
  rereadContext: boolean;
  approveShellCommands: boolean;
  protectedPaths: string[];
  editor: EditorSettings;
  terminal: TerminalSettings;
  theme: "materialDark";
}

export interface Snapshot {
  projectRoot: string | null;
  projectName: string;
  git: GitInfo;
  sessions: SessionInfo[];
  transcripts: Record<string, TranscriptItem[]>;
  pending: PendingFile[];
  conflicts: Conflict[];
  processes: ProcessInfo[];
  errors: ErrorItem[];
  usage: UsageInfo;
  usageBreakdown?: UsageBreakdown;
  context: ContextStatus;
  settings: Settings;
  arch: ArchGraph;
}

// ---- Command argument types ----
export type OpenProjectArgs = { path: string };
export type ListDirArgs = { path: string };
export type ReadFileArgs = { path: string };
export type CreateSessionArgs = { role: Role; name: string };
export type SendPromptArgs = { sessionId: string; text: string };
export type SessionIdArgs = { sessionId: string };
export type PathArgs = { path: string };
export type UpdatePendingFileArgs = { path: string; content: string };
export type AcceptFileArgs = { path: string; contentHash: string };
export type ResolveConflictArgs = { conflictId: string; decision: ConflictDecision };
export type ReadContextFileArgs = { name: string };
export type WriteContextFileArgs = { name: string; content: string };
export type ReorderContextFilesArgs = { order: string[] };
export type TermOpenArgs = { label: string; command: string };
export type TermInputArgs = { processId: string; data: string };
export type TermResizeArgs = { processId: string; cols: number; rows: number };
export type TermCloseArgs = { processId: string };
export type SaveSettingsArgs = { settings: Settings };
export type SetApiKeyArgs = { providerId: string; key: string };
export type ClearApiKeyArgs = { providerId: string };
export type TestProviderArgs = { providerId: string; modelId: string };
export type ListModelsArgs = { providerId: string };

// ---- Event payloads ----
export interface TranscriptAppendedEvent {
  sessionId: string;
  item: TranscriptItem;
}
export interface StreamDeltaEvent {
  sessionId: string;
  itemId: string;
  text: string;
}
export interface TerminalOutputEvent {
  processId: string;
  data: string;
}
export interface ErrorClearedEvent {
  id: string;
}
export interface FsChangedEvent {
  paths: string[];
}

export interface ForgeError {
  code:
    | "hashMismatch"
    | "contextNotLoaded"
    | "pathEscapes"
    | "notFound"
    | "protectedPath"
    | "budgetExceeded"
    | "provider"
    | "io"
    | "invalid"
    | "internal";
  message: string;
}

export const EVENT = {
  snapshot: "forge://snapshot",
  sessionUpdated: "forge://session_updated",
  transcriptAppended: "forge://transcript_appended",
  streamDelta: "forge://stream_delta",
  pendingChanged: "forge://pending_changed",
  conflictRaised: "forge://conflict_raised",
  conflictUpdated: "forge://conflict_updated",
  processUpdated: "forge://process_updated",
  terminalOutput: "forge://terminal_output",
  errorRaised: "forge://error_raised",
  errorCleared: "forge://error_cleared",
  usageUpdated: "forge://usage_updated",
  contextStatusChanged: "forge://context_status_changed",
  fsChanged: "forge://fs_changed",
  archUpdated: "forge://arch_updated",
  gitUpdated: "forge://git_updated",
} as const;