# BATCH 03 — Agents, core facade, Tauri shell

Prerequisite: `00_CONTEXT_AND_TREE.md` pasted first. Crates from batches 01–02 exist (`forge-protocol`, `forge-overlay`, `forge-audit`, `forge-context`, `forge-index`, `forge-term`). Depend on them by relative path.

---

## Crate `forge-agents`

Purpose: LLM providers, tools, and the agent loop. Deps: forge-protocol, forge-overlay, forge-audit, forge-context, forge-index, forge-term, tokio, reqwest (`stream`, `json`, `rustls-tls`, no default features), futures, async-trait, serde, serde_json, rusqlite (bundled), ignore, regex, uuid, chrono, tracing.

### `Cargo.toml`, `src/lib.rs`
Re-export `SessionRunner`, `RunnerDeps`, `Store`, `build_provider`, `Budget`.

### `src/budget.rs`
```rust
pub struct Price { pub input_miss: f64, pub input_hit: f64, pub output: f64 }   // USD per 1M tokens
pub fn price_for(model: &str) -> Price;   // "deepseek-flash" 0.30/0.006/1.20, "deepseek-pro" 1.32/0.044/3.96, others 0/0/0 (documented as user-configurable later)
pub struct Budget { pub limit_usd: f64, pub spent_usd: f64, pub input_tokens: u64, pub output_tokens: u64 }
impl Budget { pub fn add(&mut self, model:&str, input:u64, cache_hit:u64, output:u64) -> UsageInfo; pub fn exceeded(&self)->bool; }
```

### `src/providers/mod.rs`
```rust
pub struct ChatMessage { pub role: String /*system|user|assistant|tool*/, pub content: String,
  pub tool_calls: Vec<ToolCallReq>, pub tool_call_id: Option<String> }
pub struct ToolCallReq { pub id: String, pub name: String, pub args: serde_json::Value }
pub struct ToolSpec { pub name: String, pub description: String, pub schema: serde_json::Value }
pub struct ChatRequest { pub model: String, pub messages: Vec<ChatMessage>, pub tools: Vec<ToolSpec>, pub max_tokens: u32 }
pub enum StreamChunk { Text(String), ToolCall(ToolCallReq), Usage { input: u64, cache_hit: u64, output: u64 }, Done }
#[async_trait] pub trait LlmProvider: Send + Sync {
  async fn stream(&self, req: ChatRequest) -> ForgeResult<BoxStream<'static, ForgeResult<StreamChunk>>>;
}
pub fn build_provider(s: &Settings, api_key: Option<String>) -> ForgeResult<Arc<dyn LlmProvider>>;
// provider "anthropic" => AnthropicProvider; deepseek|openai|ollama => OpenAiCompat with s.baseUrl (ollama needs no key)
```
`ChatMessage`/`ChatRequest` are internal and need only `Serialize`/`Clone` (they are persisted by the store).

### `src/providers/openai_compat.rs`
`POST {base_url}/chat/completions`, `stream: true`, `stream_options.include_usage = true`, tools as function-calling. Parse SSE lines, accumulate partial `tool_calls` deltas by index until complete, emit `ToolCall` when the stream ends or finish_reason arrives. Map `prompt_cache_hit_tokens` (DeepSeek) to `cache_hit`. HTTP errors become `ForgeError` code `provider` with the status and a short body excerpt (never include the key).

### `src/providers/anthropic.rs`
`POST {base_url or https://api.anthropic.com}/v1/messages`, headers `x-api-key`, `anthropic-version: 2023-06-01`, streaming. Handle `content_block_start/delta/stop` for text and `tool_use` (accumulate `input_json_delta`), `message_delta` usage. Convert system message to the top-level `system` field and tool results to `tool_result` blocks.

### `src/tools/mod.rs`
```rust
pub enum ToolOutcome { Ok(String), NeedsUser(Conflict), Err(String) }
pub struct ToolDeps { pub root: PathBuf, pub overlay: Arc<Mutex<Overlay>>, pub index: Arc<Mutex<ProjectIndex>>,
  pub rules: Arc<Rules>, pub term: Arc<TermManager>, pub audit: Arc<Mutex<AuditLog>>, pub settings: Settings }
/// Tools can only be built from a ContextToken => trust rule 1 is enforced by the type system.
pub struct ToolSet { /* private */ }
impl ToolSet {
  pub fn new(token: ContextToken, deps: ToolDeps, session_id: String) -> Self;
  pub fn specs(&self) -> Vec<ToolSpec>;
  pub async fn call(&self, name: &str, args: serde_json::Value) -> ToolOutcome;
}
```
Each tool implements an internal `Tool` trait (`name`, `description`, `schema`, `async fn run`). Every call appends an audit entry (`ToolCall`: tool name + path only). Unknown tool => `Err`.

### Tools
- `read_file.rs` — args `{path}`; uses `overlay.read_through`; cap 200 KB (truncate with a note); returns content.
- `list_dir.rs` — args `{path}`; depth 2, respects .gitignore, skips `.forge`; one entry per line with `/` suffix for dirs.
- `search.rs` — args `{pattern, glob?}`; regex search across project (overlay-aware for staged files); max 50 matches as `path:line: text`.
- `write_file.rs` — args `{path, content}`. Steps: (1) if path matches `settings.protectedPaths` => `NeedsUser` (a Conflict with ruleSource `protectedPaths`, proposedFlow ["Approve editing this protected file", "Keep it unchanged"]); (2) `overlay.stage`; (3) update index with the staged content and run `forge_index::check_staged` against all staged files; if violations => `NeedsUser(violation_to_conflict(...))` (the file stays staged so the user can inspect it); (4) else `Ok("staged for review: <path> (+a −d)")`. Audit `Staged`.
- `run_command.rs` — args `{command}`; if `settings.approveShellCommands` => `NeedsUser` (ruleSource `shell`, description shows the command; on approval the runner re-invokes with `approved: true`); else `term.run_to_completion` (timeout 120 s) and return exit code + tail of output.
- `raise_conflict.rs` — args `{ruleSource, rule, description, evidence[], proposedFlow[], reasoning}` => always `NeedsUser(Conflict{...})`. This is how the agent reports an architecture contradiction it noticed itself.

### `src/prompt.rs`
```rust
pub fn system_prompt(role: Role, bundle: &ContextBundle) -> String;
pub fn parse_summary_files(final_text: &str) -> Vec<String>;   // reads lines after a "FILES CHANGED:" heading, one path per line, strips "-"/"*"/backticks
```
System prompt contains: role description (architect plans and delegates, backend implements, tests writes tests), the full context bundle text, and the non-negotiable rules: you cannot write to disk, `write_file` only stages for human review; read the architecture rules; never bypass layering; if a design contradicts ARCHITECTURE.md call `raise_conflict` with your recommended flow; always end a task with `FILES CHANGED:` listing every file you staged.

### `src/store.rs`
SQLite at `<root>/.forge/forge.db`. Tables: `sessions(id, json)`, `transcript(session_id, seq, json)`, `history(session_id, seq, json)` (LLM messages), `usage(session_id, input, output, cost)`.
```rust
impl Store { pub fn open(path:&Path)->ForgeResult<Self>; pub fn save_session(&self,&SessionInfo)->ForgeResult<()>; pub fn load_sessions(&self)->ForgeResult<Vec<SessionInfo>>;
  pub fn append_transcript(&self, sid:&str, item:&TranscriptItem)->ForgeResult<()>; pub fn load_transcript(&self, sid:&str)->ForgeResult<Vec<TranscriptItem>>;
  pub fn append_history(&self, sid:&str, m:&ChatMessage)->ForgeResult<()>; pub fn load_history(&self, sid:&str)->ForgeResult<Vec<ChatMessage>>; }
```
Use one connection behind a `Mutex`; WAL mode.

### `src/agent.rs`
`pub struct AgentSpec { pub session: SessionInfo }` and helpers to create `SessionInfo` (new uuid, state idle, model chosen from settings by role: architect => `models.architect`, others => `models.builder`).

### `src/runner.rs` — the agent loop
```rust
pub struct RunnerDeps { pub root, pub gate: Arc<ContextGate>, pub provider: Arc<dyn LlmProvider>, pub tool_deps: ToolDeps,
  pub store: Arc<Store>, pub bus: broadcast::Sender<CoreEvent>, pub budget: Arc<Mutex<Budget>>, pub conflict_rx_factory: Arc<dyn Fn(String)->oneshot::Receiver<ConflictDecisionPayload> + Send+Sync> }
pub struct SessionRunner { /* ... */ }
impl SessionRunner {
  pub fn new(session: SessionInfo, deps: RunnerDeps) -> Self;
  pub fn spawn(self, user_text: String) -> JoinHandle<()>;   // runs one task to completion
  pub fn cancel(&self);                                      // via CancellationToken-like AtomicBool + tokio Notify
}
```
Algorithm (implement exactly):
1. Set state `running`; emit `SessionUpdated`. Append user message to transcript.
2. `gate.pass(session_id)`. On error: transcript `error`, state `error`, `ErrorRaised` (source agent), stop. On success: emit `ContextStatusChanged`, transcript `contextLoaded` (files, tokens), audit `ContextLoaded`.
3. Build `ToolSet::new(token, ...)`. Messages = system prompt + stored history + user message (persist each).
4. Loop up to 40 steps: stream the provider. Text chunks are appended to an agent message item and emitted as `StreamDelta`, **coalesced to at most one event per 50 ms**; send a final complete `TranscriptAppended`. Collect tool calls. Add usage to budget, emit `UsageUpdated`; if exceeded => error `budgetExceeded`, stop.
5. For each tool call: transcript `toolCall` running → call → update ok/error with duration. On `NeedsUser(conflict)`: store conflict, emit `ConflictRaised`, transcript `conflictRaised`, set state `waitingForUser`, audit, then **await** the decision receiver (the loop is suspended, not cancelled). On decision: approve => tool result "approved by user, continue" (for `run_command` re-run with approval; for write_file nothing more); keep => reject the staged file if any and tool result "user kept the architecture; re-plan within the rules"; discuss => tool result "user wants to discuss; wait for their next message" and finish the task cleanly with state `idle`. Set state back to `running` after approve/keep.
6. A turn with no tool calls ends the task. Parse `FILES CHANGED:` from the last agent text and call `overlay.mark_mentioned`; emit `PendingChanged`; emit `ReviewRequest` transcript items for each staged file of this session; state `idle`, progress 1.0.
7. Update `progress` and `stepLabel` (e.g. "Step 3 of ~", current tool name) and emit `SessionUpdated` on each step.
All errors surface as transcript `error` + `ErrorRaised`; never panic.

---

## Crate `forge-core` — the facade

Purpose: one object the app (and a future CLI) talks to. No Tauri here. Deps: all forge crates, tokio, notify, serde_json, keyring, dirs, tracing, uuid, chrono.

### `Cargo.toml`, `src/lib.rs`
Re-export `Core`.

### `src/bus.rs`
`pub struct EventBus { tx: broadcast::Sender<CoreEvent> }` with `new() (capacity 1024)`, `emit(CoreEvent)`, `subscribe()`, `sender()`.

### `src/settings.rs`
Load/save `Settings` JSON at `dirs::config_dir()/forge/settings.json` (create dir; fall back to defaults). API key only through keyring service `"forge"`, user `"api-key"`: `get_api_key() -> Option<String>`, `set_api_key(&str)`. `apiKeySet` computed from the keyring.

### `src/project.rs`
`pub struct Project { pub root: PathBuf, pub name: String }`. `Project::open(path)`: canonicalize; ensure `.forge/` exists; if missing, copy templates (embedded with `include_str!("../../../templates/forge-project/.forge/...")` for every template file); append `.forge/forge.db` and `.forge/audit.log` to `.gitignore` if not present.

### `src/watcher.rs`
`notify` recursive watcher with 150 ms debounce → `FsChanged{paths}` (relative, `/` separated). Ignore `.git`, `target`, `node_modules`, `.forge/forge.db*`, `.forge/audit.log`. Returns a handle that stops on drop.

### `src/git.rs`
`pub fn git_info(root:&Path) -> GitInfo` using the `git` CLI (`rev-parse --abbrev-ref HEAD`, `status --porcelain`). Missing git/repo => branch `"(no git)"`, dirty false. Never fails.

### `src/core.rs`
```rust
pub struct Core { /* inner: Mutex<Option<ProjectState>>, bus, settings, term, conflict waiters: Mutex<HashMap<String, oneshot::Sender<..>>> */ }
impl Core {
  pub fn new() -> Arc<Core>;
  pub fn subscribe(&self) -> broadcast::Receiver<CoreEvent>;
  pub async fn open_project(&self, path: &str) -> ForgeResult<Snapshot>;
  pub async fn snapshot(&self) -> ForgeResult<Snapshot>;
  pub async fn list_dir(&self, path: &str) -> ForgeResult<Vec<DirEntry>>;          // overlay-aware: staged new files appear
  pub async fn read_file(&self, path: &str) -> ForgeResult<FileContent>;           // read_through, language by extension
  pub async fn create_session(&self, role: Role, name: &str) -> ForgeResult<SessionInfo>;
  pub async fn send_prompt(&self, session_id: &str, text: &str) -> ForgeResult<()>;
  pub async fn stop_session(&self, id: &str) -> ForgeResult<()>;
  pub async fn stop_all(&self) -> ForgeResult<()>;
  pub async fn get_file_diff(&self, path: &str) -> ForgeResult<FileDiff>;
  pub async fn update_pending_file(&self, path: &str, content: &str) -> ForgeResult<PendingFile>;
  pub async fn accept_file(&self, path: &str, content_hash: &str) -> ForgeResult<()>;
  pub async fn reject_file(&self, path: &str) -> ForgeResult<()>;
  pub async fn resolve_conflict(&self, id: &str, d: ConflictDecision) -> ForgeResult<Conflict>;
  pub async fn read_context_file(&self, name: &str) -> ForgeResult<String>;
  pub async fn write_context_file(&self, name: &str, content: &str) -> ForgeResult<()>;
  pub async fn reorder_context_files(&self, order: &[String]) -> ForgeResult<ContextStatus>;
  pub async fn get_arch_graph(&self) -> ForgeResult<ArchGraph>;
  pub async fn term_open / term_input / term_resize / term_close (delegate to forge-term);
  pub async fn get_settings(&self) -> Settings;  pub async fn save_settings(&self, s: Settings) -> ForgeResult<Settings>;  pub fn set_api_key(&self, k:&str)->ForgeResult<()>;
  pub fn shutdown(&self);
}
```
Behavior requirements:
- Operations needing a project but none open => `ForgeError::not_found("no project open")`.
- After every overlay change emit `PendingChanged` (full list) and recompute/emit `ArchUpdated`. After accept/reject also emit `FsChanged` for the path and `GitUpdated`. Audit accept/reject/conflict decisions.
- `accept_file` passes the UI's `content_hash` straight to `Overlay::accept` (the only disk-writing path), then refreshes the index entry.
- On `open_project`: build index, load rules, open store (restore sessions and transcripts), start watcher and git poll, emit `Snapshot`.
- `Snapshot.usage` aggregates the persisted usage. `settings.apiKeySet` from keyring.
- `resolve_conflict` sends the decision to the waiting runner, updates `Conflict.status`, emits `ConflictUpdated`, audits `ConflictResolved`.
- Gate/provider are rebuilt when settings change so a new key or model applies to the next run.

---

## Tauri shell `apps/desktop/src-tauri` (crate `forge-desktop`, lib name `forge_desktop_lib`)

Deps: tauri 2, tauri-build 2, tauri-plugin-dialog 2, forge-core, forge-protocol, tokio, serde, serde_json, anyhow, tracing, tracing-subscriber.

### `Cargo.toml`, `build.rs` (`tauri_build::build()`)

### `tauri.conf.json`
Tauri v2 schema. `productName` "Forge", `identifier` "dev.forge.app", `version` "0.1.0". `build`: `devUrl` `http://localhost:1420`, `frontendDist` `../dist`, `beforeDevCommand` `pnpm dev:ui`, `beforeBuildCommand` `pnpm build:ui`. One window: title "Forge", 1440×900, min 1000×640, centered. `app.security.csp`: `default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; worker-src 'self' blob:; font-src 'self' data:; img-src 'self' data:; connect-src 'self' ipc: http://ipc.localhost`. `bundle`: `active` true, targets `["nsis","deb","appimage"]`, `icon` list `icons/32x32.png, icons/128x128.png, icons/icon.png, icons/icon.ico`. (Icons are generated later with `pnpm tauri icon`.)

### `capabilities/default.json`
Window `main`; permissions `core:default`, `dialog:default`.

### `src/state.rs`
`pub struct AppState { pub core: Arc<Core> }`.

### `src/events.rs`
`pub fn spawn_forwarder(app: AppHandle, core: &Core)` — spawns a task that receives from `core.subscribe()` and `app.emit(event.name(), event.payload())`. On `RecvError::Lagged` send a fresh `snapshot` event instead of failing.

### `src/commands.rs`
One `#[tauri::command] async fn` per command in section 5.2, snake_case names, taking `State<'_, AppState>` plus the args as individual camelCase-compatible parameters (use `#[tauri::command(rename_all = "camelCase")]`), returning `Result<T, ForgeError>`. Each body is a single call into `Core`. Export `pub fn handler() -> impl Fn(Invoke)` via `tauri::generate_handler![...]` listing every command.

### `src/lib.rs`
`pub fn run()` builds the app: dialog plugin, tracing init (env filter `forge=info`), create `Core`, `manage(AppState)`, spawn forwarder in `setup`, `invoke_handler`, and on `WindowEvent::CloseRequested` call `core.shutdown()`.

### `src/main.rs`
`#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]` and call `forge_desktop_lib::run()`.

---
*End of batch 03.*
