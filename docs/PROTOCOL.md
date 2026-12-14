# Forge protocol

This document mirrors section 5 of the shared context. The protocol exists in three
places that must stay identical: `crates/forge-protocol`, `apps/desktop/src/types/protocol.ts`
and this file. Change all three together or none.

Rust serialization rules:

- Structs derive `Debug, Clone, PartialEq, Serialize, Deserialize` and use
  `#[serde(rename_all = "camelCase")]`.
- Tagged unions use `#[serde(tag = "type", rename_all = "camelCase")]`.
- String enums use `#[serde(rename_all = "camelCase")]`.
- `Option<T>` is `T | null` and serializes as null.
- Timestamps are `i64` unix milliseconds.
- All paths are project-relative with `/` separators.
- TypeScript names are identical.

## Types

```ts
type Role = "architect" | "backend" | "tests" | "custom";
type SessionState = "idle" | "queued" | "running" | "waitingForUser" | "error";
type ChangeKind = "new" | "modified" | "deleted";
type ReviewStatus = "pending" | "accepted" | "rejected" | "stale";
type DiffOp = "context" | "add" | "remove";
type ConflictStatus = "open" | "approved" | "kept" | "discussing";
type ConflictDecision = "approve" | "keep" | "discuss";
type GateMode = "hard" | "warn";
type ErrorSource = "agent" | "terminal" | "core";
type ProcessState = "running" | "exited" | "failed";
type NodeKind = "layer" | "module";
type NodeStatus = "unchanged" | "new" | "modified" | "planned";

interface SessionInfo {
  id: string;
  name: string;
  role: Role;
  state: SessionState;
  model: string;
  provider: string;
  progress: number; // 0..1
  stepLabel: string;
  startedAt: number;
}

interface ContextFileState {
  name: string;
  path: string;
  order: number;
  enabled: boolean;
  loaded: boolean;
}
interface ContextStatus {
  files: ContextFileState[];
  allLoaded: boolean;
  tokens: number;
  mode: GateMode;
}

interface PendingFile {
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
interface DiffLine {
  op: DiffOp;
  oldNo: number | null;
  newNo: number | null;
  text: string;
}
interface FileDiff {
  path: string;
  original: string;
  proposed: string;
  proposedHash: string;
  lines: DiffLine[];
  additions: number;
  deletions: number;
}

interface Conflict {
  id: string;
  sessionId: string;
  ruleSource: string;
  rule: string;
  description: string;
  evidence: string[]; // "path:line"
  proposedFlow: string[];
  reasoning: string;
  status: ConflictStatus;
  createdAt: number;
}

type TranscriptItem =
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

interface ProcessInfo {
  id: string;
  label: string;
  command: string;
  state: ProcessState;
  port: number | null;
  errorCount: number;
  startedAt: number;
}
interface ErrorItem {
  id: string;
  source: ErrorSource;
  title: string;
  detail: string;
  sessionId: string | null;
  processId: string | null;
  ts: number;
}
interface UsageInfo {
  inputTokens: number;
  outputTokens: number;
  costUsd: number;
}
interface GitInfo {
  branch: string;
  dirty: boolean;
}

interface DirEntry {
  name: string;
  path: string;
  isDir: boolean;
}
interface FileContent {
  path: string;
  content: string;
  hash: string;
  language: string;
}

interface ArchNode {
  id: string;
  label: string;
  kind: NodeKind;
  status: NodeStatus;
  path: string | null;
}
interface ArchEdge {
  from: string;
  to: string;
}
interface ArchGraph {
  nodes: ArchNode[];
  edges: ArchEdge[];
}

interface ModelRef {
  provider: string;
  model: string;
}
interface ModelSettings {
  architect: ModelRef;
  builder: ModelRef;
}
type ProviderKind = "openai" | "anthropic";
interface ModelInfo {
  id: string;
  name: string;
  contextWindow: number | null;
  supportsTools: boolean;
  supportsReasoning: boolean;
}
interface ProviderConfig {
  id: string;
  name: string;
  kind: ProviderKind;
  baseUrl: string;
  headers: Record<string, string>;
  models: ModelInfo[];
  apiKeySet: boolean;
}
type ProviderErrorKind =
  | "auth"
  | "modelNotFound"
  | "rateLimit"
  | "network"
  | "tls"
  | "timeout"
  | "badRequest"
  | "server";
interface ProviderTestResult {
  ok: boolean;
  latencyMs: number;
  error?: { kind: ProviderErrorKind; message: string; hint: string };
}
type ReasoningLevel = "off" | "low" | "high" | "max";
interface ReasoningSettings {
  architect: ReasoningLevel;
  builder: ReasoningLevel;
}
interface EditorSettings {
  fontSize: number;
  wordWrap: boolean;
  defaultView: "edit" | "changes";
}
interface ShellProfile { id: string; name: string; path: string; args: string[] }
interface SearchFile { path: string; staged: boolean }
interface SearchFilesResult { files: SearchFile[]; truncated: boolean }
interface TextMatch { path: string; line: number; column: number; text: string; staged: boolean }
interface SearchTextResult { matches: TextMatch[]; truncated: boolean }
interface TerminalSettings { defaultProfile: string }
interface Settings {
  provider: string; // default provider id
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

interface Snapshot {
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
  usageBreakdown: UsageBreakdown;
  context: ContextStatus;
  settings: Settings;
  arch: ArchGraph;
}
```

## Commands (UI to core)

The Tauri command name is the snake_case form of the name below. Arguments are one object
with camelCase keys. All commands return `Result<T, ForgeError>`.

| Command | Args | Returns |
|---|---|---|
| getSnapshot | — | Snapshot |
| openProject | { path } | Snapshot |
| listDir | { path } | DirEntry[] |
| readFile | { path } | FileContent |
| createSession | { role, name } | SessionInfo |
| sendPrompt | { sessionId, text } | void |
| stopSession | { sessionId } | void |
| stopAll | — | void |
| getFileDiff | { path } | FileDiff |
| updatePendingFile | { path, content } | PendingFile |
| acceptFile | { path, contentHash } | void |
| rejectFile | { path } | void |
| resolveConflict | { conflictId, decision } | Conflict |
| readContextFile | { name } | string |
| writeContextFile | { name, content } | void |
| reorderContextFiles | { order: string[] } | ContextStatus |
| getArchGraph | — | ArchGraph |
| termOpen | { label, command, profileId? } | ProcessInfo |
| listShellProfiles | — | ShellProfile[] |
| fsCreateFile | { path } | void |
| fsCreateDir | { path } | void |
| fsRename | { from, to } | void |
| fsDelete | { path, permanent? } | void |
| fsCopy | { from, to } | void |
| fsWriteFile | { path, content, expectedHash? } | string (new hash) |
| fsReveal | { path } | void |
| searchFiles | { query, limit? } | SearchFilesResult |
| searchText | { pattern, regex, caseSensitive, include?, exclude?, limit? } | SearchTextResult |
| termInput | { processId, data } | void |
| termResize | { processId, cols, rows } | void |
| termClose | { processId } | void |
| getSettings | — | Settings |
| saveSettings | { settings } | Settings |
| setApiKey | { providerId, key } | Settings |
| clearApiKey | { providerId } | Settings |
| testProvider | { providerId, modelId } | ProviderTestResult |
| listModels | { providerId } | ModelInfo[] |

## Events (core to UI)

The Tauri event name is `forge://` plus the snake_case name.

| Event | Payload |
|---|---|
| snapshot | Snapshot |
| sessionUpdated | SessionInfo |
| transcriptAppended | { sessionId, item: TranscriptItem } |
| streamDelta | { sessionId, itemId, text } — batched, at most one event per 50 ms per session |
| pendingChanged | PendingFile[] (full list) |
| conflictRaised | Conflict |
| conflictUpdated | Conflict |
| processUpdated | ProcessInfo |
| terminalOutput | { processId, data } |
| errorRaised | ErrorItem |
| errorCleared | { id } |
| usageUpdated | UsageInfo |
| contextStatusChanged | ContextStatus |
| fsChanged | { paths: string[] } |
| archUpdated | ArchGraph |
| gitUpdated | GitInfo |

## Error type

```ts
interface ForgeError {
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
```

In Rust, `ForgeError` implements `std::error::Error`, `Serialize` and `From<std::io::Error>`.
