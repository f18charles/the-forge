# FORGE — Shared Context, File Tree and Protocol

Paste this file FIRST in every DeepSeek chat, then paste ONE batch file (01–05). Start a new chat per batch.

---

## 0. Generation rules (apply to every batch)

1. Output every file as `### FILE: <path>` followed by exactly one fenced code block. No commentary between files.
2. Every file must be complete and compile-ready: all imports, no `TODO`, no `...`, no "rest unchanged", no placeholder bodies.
3. Use ONLY the paths, crate names, type names, function names and message names defined in this document and in the batch file. Do not rename or invent public APIs.
4. Never change the protocol (section 5). If something seems missing, add a private helper, do not alter the contract.
5. If you run out of room, finish the current file, then write `CONTINUE FROM: <next path>` and stop. When told "continue", resume at that path.
6. Do not ask questions. If a detail is unspecified, choose the simplest option and leave a one-line `// NOTE:` comment.
7. Prefer small, readable functions. Comment the *why* of anything related to the trust rules (section 7).

---

## 1. What Forge is

Forge is a cross-platform desktop IDE and AI-agent harness for software architects and engineers (Windows and Ubuntu). The user designs software, watches AI agents build it in real time, and can intervene at any moment. It is similar in spirit to opencode but built around **trust and architecture**:

- Before touching code, every agent run must first read the project's **context files** (`AGENTS.md`, `skills.md`, `ARCHITECTURE.md`, `conventions.md`) in a user-defined order. This is enforced by the engine, not by prompting.
- Agents never write to the real disk. Their edits go to an in-memory **overlay**. The user reviews **every changed file** (new or modified) in a diff view and accepts or rejects **each file individually**. Only accepted files are written to disk.
- If an agent's proposal contradicts the project's architecture rules, the agent **pauses and asks the user** and shows its recommended flow. Nothing proceeds until the user decides.
- Nothing is trusted blindly: all actions are recorded in a tamper-evident audit log.

## 2. UI layout (matches the design reference HTML)

- Top bar: logo "◆ FORGE", project name, git branch pill, model picker, "Stop all" button, settings gear.
- Left sidebar (240px): file explorer with badges (NEW, M) and a "N files awaiting review" footer.
- Main area with 3 tabs: **Agents**, **File View**, **Architecture & Context**. (Settings opens as a full page replacing the main area.)
  - Agents: session tabs (Architect, Backend, Tests, + New), transcript, context-loaded card, review-request cards, architecture-conflict card, prompt box.
  - File View: open-file tabs, review banner (Accept / Reject per file), toolbar (Edit | Changes toggle, +N −N stats, language), Monaco editor, unified diff view.
  - Architecture & Context: run-order strip, list of project context files with editor, live architecture diagram (nodes marked new / modified / planned).
- Right sidebar (288px): Errors (agent errors link to the session, terminal errors open the terminal drawer), ongoing processes (agents with progress, terminal tasks), changes list, token and cost counter.
- Bottom terminal drawer (toggle).
- Bottom purple status bar: branch, error/warning counts, context status (4/4), agents running, files to review, latest status message, cursor position, indentation, encoding, language, model, token and cost, settings.
- Theme: Material dark. Font: Arial for UI, monospace for code.

## 3. Tech stack (decided)

- Shell: **Tauri 2** (Rust). The Rust core runs **inside** the Tauri process (no sidecar).
- Core: Rust (stable, edition 2021), cargo workspace. Crates: tokio, serde, serde_json, thiserror, anyhow (only in app glue), tracing, sha2, hex, similar, ignore, notify, rusqlite (bundled), reqwest (rustls, stream), futures, async-trait, tree-sitter (+ tree-sitter-typescript, tree-sitter-rust, tree-sitter-javascript), portable-pty, toml, globset, uuid, chrono, keyring.
- UI: TypeScript (strict), React 18, Vite, Tailwind CSS 3, Zustand, `@monaco-editor/react` with locally bundled `monaco-editor` (no CDN; the app must work offline), `@tauri-apps/api` v2, xterm.js (`@xterm/xterm`, `@xterm/addon-fit`).
- Package managers: cargo and pnpm workspaces.
- LLM providers: OpenAI-compatible HTTP (covers DeepSeek, OpenAI, Ollama via `base_url`) and Anthropic Messages API. Default: DeepSeek.

## 4. Directory tree (authoritative)

```
forge/
├── README.md
├── package.json
├── pnpm-workspace.yaml
├── Cargo.toml
├── rust-toolchain.toml
├── .gitignore
├── docs/
│   ├── PROTOCOL.md
│   └── ARCHITECTURE.md
├── templates/forge-project/.forge/
│   ├── context.toml
│   ├── rules.toml
│   └── context/{AGENTS.md, skills.md, ARCHITECTURE.md, conventions.md}
├── crates/
│   ├── forge-protocol/
│   │   ├── Cargo.toml
│   │   └── src/{lib.rs, types.rs, commands.rs, events.rs, error.rs}
│   ├── forge-overlay/
│   │   ├── Cargo.toml
│   │   ├── src/{lib.rs, overlay.rs, staged.rs, diff.rs, hash.rs, fsio.rs}
│   │   └── tests/overlay_flow.rs
│   ├── forge-audit/
│   │   ├── Cargo.toml
│   │   └── src/{lib.rs, entry.rs, log.rs}
│   ├── forge-context/
│   │   ├── Cargo.toml
│   │   ├── src/{lib.rs, manifest.rs, loader.rs, gate.rs}
│   │   └── tests/gate.rs
│   ├── forge-index/
│   │   ├── Cargo.toml
│   │   ├── src/{lib.rs, scanner.rs, parser.rs, graph.rs, rules.rs, conflict.rs}
│   │   └── tests/conflicts.rs
│   ├── forge-term/
│   │   ├── Cargo.toml
│   │   └── src/{lib.rs, manager.rs, task.rs}
│   ├── forge-agents/
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs, agent.rs, runner.rs, prompt.rs, budget.rs, store.rs
│   │       ├── providers/{mod.rs, openai_compat.rs, anthropic.rs}
│   │       └── tools/{mod.rs, read_file.rs, list_dir.rs, search.rs, write_file.rs, run_command.rs, raise_conflict.rs}
│   └── forge-core/
│       ├── Cargo.toml
│       └── src/{lib.rs, core.rs, bus.rs, settings.rs, project.rs, watcher.rs, git.rs}
└── apps/desktop/
    ├── package.json, index.html, vite.config.ts, tsconfig.json, tsconfig.node.json
    ├── tailwind.config.ts, postcss.config.js
    ├── src-tauri/
    │   ├── Cargo.toml, build.rs, tauri.conf.json
    │   ├── capabilities/default.json
    │   └── src/{main.rs, lib.rs, commands.rs, events.rs, state.rs}
    └── src/
        ├── main.tsx, App.tsx, index.css
        ├── types/protocol.ts
        ├── bridge/{index.ts, tauri.ts, mock.ts, mockData.ts}
        ├── store/{useAppStore.ts, selectors.ts, subscribe.ts}
        ├── lib/{cn.ts, format.ts, language.ts, monaco.ts}
        └── components/
            ├── ui/{Button.tsx, Pill.tsx, Card.tsx, Toggle.tsx}
            ├── layout/{TopBar.tsx, StatusBar.tsx, LeftSidebar.tsx, RightSidebar.tsx, MainTabs.tsx, TerminalDrawer.tsx}
            ├── explorer/{FileTree.tsx, FileTreeNode.tsx}
            ├── agents/{AgentsTab.tsx, SessionTabs.tsx, Transcript.tsx, TranscriptItemView.tsx, ContextLoadedCard.tsx, ReviewRequestCard.tsx, ConflictCard.tsx, PromptBox.tsx}
            ├── files/{FileViewTab.tsx, OpenFileTabs.tsx, FileToolbar.tsx, ReviewBanner.tsx, EditorPane.tsx, DiffPane.tsx}
            ├── architecture/{ArchitectureTab.tsx, RunOrderStrip.tsx, ContextFileList.tsx, ContextFileEditor.tsx, ArchitectureDiagram.tsx}
            ├── settings/{SettingsPage.tsx, SettingRow.tsx}
            └── processes/{ProcessesPanel.tsx, ErrorCard.tsx, ChangesList.tsx}
```

Batches: **01** foundations (root configs, protocol, overlay, audit) · **02** rules engine (context, index, term) · **03** agents, core facade, Tauri shell · **04** UI foundation (configs, types, bridge, store, layout, explorer) · **05** UI features and app assembly.

## 5. Protocol (single source of truth)

Notation is TypeScript-like. Rust: derive `Debug, Clone, PartialEq, Serialize, Deserialize`, use `#[serde(rename_all = "camelCase")]` on structs, `#[serde(tag = "type", rename_all = "camelCase")]` on enums marked `union`, plain `#[serde(rename_all = "camelCase")]` on string enums. `Option<T>` = `T | null` and is serialized as null. Timestamps are `i64` unix milliseconds. All paths are project-relative with `/` separators. TypeScript names are identical.

### 5.1 Types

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

interface SessionInfo { id: string; name: string; role: Role; state: SessionState; model: string;
  progress: number /*0..1*/; stepLabel: string; startedAt: number }

interface ContextFileState { name: string; path: string; order: number; enabled: boolean; loaded: boolean }
interface ContextStatus { files: ContextFileState[]; allLoaded: boolean; tokens: number; mode: GateMode }

interface PendingFile { path: string; kind: ChangeKind; status: ReviewStatus; sessionId: string;
  originalHash: string | null; proposedHash: string; additions: number; deletions: number;
  mentionedInSummary: boolean }
interface DiffLine { op: DiffOp; oldNo: number | null; newNo: number | null; text: string }
interface FileDiff { path: string; original: string; proposed: string; proposedHash: string; lines: DiffLine[];
  additions: number; deletions: number }

interface Conflict { id: string; sessionId: string; ruleSource: string; rule: string; description: string;
  evidence: string[] /* "path:line" */; proposedFlow: string[]; reasoning: string; status: ConflictStatus; createdAt: number }

type TranscriptItem = union {
  userMessage: { id: string; text: string; ts: number };
  agentMessage: { id: string; text: string; ts: number };
  toolCall: { id: string; name: string; summary: string; status: "running"|"ok"|"error"; durationMs: number | null; ts: number };
  contextLoaded: { id: string; files: string[]; tokens: number; ts: number };
  reviewRequest: { id: string; path: string; additions: number; deletions: number; kind: ChangeKind; ts: number };
  conflictRaised: { id: string; conflictId: string; ts: number };
  error: { id: string; message: string; ts: number };
}

interface ProcessInfo { id: string; label: string; command: string; state: ProcessState;
  port: number | null; errorCount: number; startedAt: number }
interface ErrorItem { id: string; source: ErrorSource; title: string; detail: string;
  sessionId: string | null; processId: string | null; ts: number }
interface UsageInfo { inputTokens: number; outputTokens: number; costUsd: number }
interface GitInfo { branch: string; dirty: boolean }

interface DirEntry { name: string; path: string; isDir: boolean }
interface FileContent { path: string; content: string; hash: string; language: string }

interface ArchNode { id: string; label: string; kind: NodeKind; status: NodeStatus; path: string | null }
interface ArchEdge { from: string; to: string }
interface ArchGraph { nodes: ArchNode[]; edges: ArchEdge[] }

interface ModelSettings { architect: string; builder: string }
interface EditorSettings { fontSize: number; wordWrap: boolean; defaultView: "edit" | "changes" }
interface Settings { provider: "deepseek" | "anthropic" | "openai" | "ollama"; baseUrl: string; apiKeySet: boolean;
  models: ModelSettings; sessionBudgetUsd: number; gateMode: GateMode; rereadContext: boolean;
  approveShellCommands: boolean; protectedPaths: string[]; editor: EditorSettings; theme: "materialDark" }

interface Snapshot { projectRoot: string | null; projectName: string; git: GitInfo; sessions: SessionInfo[];
  transcripts: Record<string, TranscriptItem[]>; pending: PendingFile[]; conflicts: Conflict[];
  processes: ProcessInfo[]; errors: ErrorItem[]; usage: UsageInfo; context: ContextStatus;
  settings: Settings; arch: ArchGraph }
```

### 5.2 Commands (UI → core). Tauri command name = snake_case of the name below; arguments are one object with camelCase keys. All return `Result<T, ForgeError>`.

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
| termOpen | { label, command } | ProcessInfo |
| termInput | { processId, data } | void |
| termResize | { processId, cols, rows } | void |
| termClose | { processId } | void |
| getSettings | — | Settings |
| saveSettings | { settings } | Settings |
| setApiKey | { key } | void |

### 5.3 Events (core → UI). Tauri event name = `forge://` + snake_case name.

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

### 5.4 Error type

```ts
interface ForgeError { code: "hashMismatch"|"contextNotLoaded"|"pathEscapes"|"notFound"|"protectedPath"|"budgetExceeded"|"provider"|"io"|"invalid"|"internal"; message: string }
```
Rust: `ForgeError` implements `std::error::Error`, `Serialize`, and `From<std::io::Error>`.

## 6. Conventions

- Rust: `thiserror` in library crates, `anyhow` only in `forge-desktop`. `tracing` for logs. No `unwrap()`/`expect()` outside tests. Library crates have no Tauri dependency.
- All path inputs go through one function that rejects absolute paths and `..` escapes (`ForgeError::pathEscapes`). It lives in `forge-overlay::fsio` and is reused.
- Async: tokio. Cross-crate events go through `tokio::sync::broadcast` in `forge-core::bus`.
- UI: function components, hooks, Tailwind utility classes only (no CSS modules). One default export per component file, named exactly as the file. The UI never writes files and never decides review state; it sends commands and renders snapshots and events.
- Project data on disk (inside the user's project): `.forge/context.toml` (ordered context file list), `.forge/rules.toml` (machine-readable architecture rules), `.forge/context/*.md` (context files), `.forge/forge.db` (SQLite sessions), `.forge/audit.log` (hash-chained JSON lines). Add `.forge/forge.db` and `.forge/audit.log` to the project's `.gitignore` template.
- Tests: each crate marked with a `tests/` folder must contain tests for the invariants in section 7.

## 7. Trust rules (invariants the code MUST enforce)

1. **Context gate:** no read, search, write or command tool can be created without a `ContextToken`, which only the gate can issue after every enabled context file has been loaded (in the configured order). In `warn` mode the token is still issued but a warning is recorded and emitted.
2. **Overlay only:** agents never write to disk. `write_file` stages content in the overlay. Agents read through the overlay so they see their own staged edits.
3. **Per-file review:** the only function that writes agent content to disk is `Overlay::accept`. It requires the content hash the user reviewed; if the staged content differs, it fails with `hashMismatch`, marks the file `stale`, and the UI must re-fetch the diff.
4. **No unannounced changes:** every staged file appears in `PendingFile` list. `mentionedInSummary` is false for files the agent did not list in its final summary, so the UI can highlight them.
5. **Architecture conflicts ask the user:** when the index detects a violation of `.forge/rules.toml`, or the agent calls `raise_conflict`, the session moves to `waitingForUser`, the agent loop is suspended (not cancelled), and a `Conflict` is emitted. The loop resumes only after `resolveConflict`. "approve" resumes with the proposal; "keep" resumes telling the agent to re-plan within the rules; "discuss" keeps it suspended and shows a chat prompt.
6. **Protected paths and shell approval:** edits to `protectedPaths` and (if enabled) shell commands need explicit user approval, surfaced as a conflict-style card.
7. **Audit:** every tool call, staging, accept, reject and conflict decision is appended to the audit log with a hash chain (`hash = sha256(prevHash + canonicalJson(entry))`).
8. **Secrets:** the API key is stored in the OS keychain (`keyring`), never in settings files, logs or events.

---
*End of shared context. Now paste one batch file.*
