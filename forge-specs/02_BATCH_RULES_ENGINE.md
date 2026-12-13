# BATCH 02 — Rules engine: context gate, architecture index, terminal, project templates

Prerequisite: `00_CONTEXT_AND_TREE.md` pasted first. Batch 01 crates (`forge-protocol`, `forge-overlay`, `forge-audit`) already exist; depend on them by path (`forge-protocol = { path = "../forge-protocol" }`).

---

## Crate `forge-context` — the context gate

Purpose: load the project's context files in order and issue the only token that unlocks code access. Deps: forge-protocol, toml, serde, tracing, tempfile (dev).

### `Cargo.toml`, `src/lib.rs`
Re-export `ContextManifest`, `ContextSpec`, `ContextGate`, `ContextToken`, `ContextBundle`, `load_manifest`.

### `src/manifest.rs`
File format at `<root>/.forge/context.toml`:
```toml
mode = "hard"            # or "warn"
[[file]]
name = "AGENTS.md"
path = "context/AGENTS.md"     # relative to .forge/
enabled = true
```
```rust
pub struct ContextSpec { pub name: String, pub path: String, pub enabled: bool }
pub struct ContextManifest { pub mode: GateMode, pub files: Vec<ContextSpec> }   // vector order = run order
pub fn load_manifest(root: &Path) -> ForgeResult<ContextManifest>;   // missing file => default manifest with the four standard files
pub fn save_manifest(root: &Path, m: &ContextManifest) -> ForgeResult<()>;
```
Default order: AGENTS.md, skills.md, ARCHITECTURE.md, conventions.md.

### `src/loader.rs`
```rust
pub struct LoadedFile { pub name: String, pub order: u32, pub content: String }
pub struct LoadResult { pub loaded: Vec<LoadedFile>, pub missing: Vec<String> }
pub fn load_all(root: &Path, m: &ContextManifest) -> ForgeResult<LoadResult>;  // enabled files only, in order
pub fn read_context_file(root: &Path, m: &ContextManifest, name: &str) -> ForgeResult<String>;
pub fn write_context_file(root: &Path, m: &ContextManifest, name: &str, content: &str) -> ForgeResult<()>; // must use forge_overlay::safe_join semantics; create parent dirs
pub fn estimate_tokens(s: &str) -> u32;   // chars / 4, rounded up
```
(Do not depend on forge-overlay; re-implement a tiny local path check that rejects `..` and absolute paths.)

### `src/gate.rs`
```rust
pub struct ContextToken { session_id: String, issued_at: i64 }   // fields PRIVATE; no public constructor
impl ContextToken { pub fn session_id(&self) -> &str; pub fn issued_at(&self) -> i64; }
pub struct ContextBundle { pub text: String, pub files: Vec<String>, pub tokens: u32, pub warnings: Vec<String> }
pub struct ContextGate { root: PathBuf }
impl ContextGate {
  pub fn new(root: PathBuf) -> Self;
  /// Reload manifest + files. hard mode: any missing enabled file => Err(contextNotLoaded) listing the names.
  /// warn mode: issue token anyway and put missing names in bundle.warnings.
  /// bundle.text = each file as "=== <name> ===\n<content>\n", in order.
  pub fn pass(&self, session_id: &str) -> ForgeResult<(ContextToken, ContextBundle)>;
  pub fn status(&self) -> ForgeResult<ContextStatus>;     // loaded flags reflect what is on disk now
  pub fn reorder(&self, order: &[String]) -> ForgeResult<ContextStatus>;  // rewrites manifest order, unknown names rejected
}
```
`ContextToken` creation must be impossible outside this crate (private fields, constructor `pub(crate)`). Add a doc comment explaining this is a compile-time guarantee for trust rule 1.

### `tests/gate.rs`
hard mode with a missing file fails; warn mode succeeds with warnings; order is respected in `bundle.text`; reorder changes order; disabled files are skipped; token carries the session id.

---

## Crate `forge-index` — architecture graph and conflict detection

Purpose: understand imports with tree-sitter, apply `.forge/rules.toml`, and detect violations *mechanically* before the user is asked. Deps: forge-protocol, tree-sitter, tree-sitter-typescript, tree-sitter-javascript, tree-sitter-rust, ignore, globset, toml, serde, tracing, tempfile (dev).

### `Cargo.toml`, `src/lib.rs`
Re-export `ProjectIndex`, `Rules`, `Layer`, `Violation`, `check_staged`, `Lang`.

### `src/scanner.rs`
```rust
pub enum Lang { TypeScript, Tsx, JavaScript, Rust }
pub struct SourceFile { pub path: String, pub lang: Lang }
pub fn lang_for(path: &str) -> Option<Lang>;                // by extension (.ts .tsx .js .jsx .mjs .rs)
pub fn scan_project(root: &Path) -> Vec<SourceFile>;        // `ignore` crate: respect .gitignore, skip .forge, node_modules, target
```

### `src/parser.rs`
```rust
pub struct ImportRef { pub raw: String, pub line: u32 }     // line is 1-based
pub fn extract_imports(lang: Lang, source: &str) -> Vec<ImportRef>;
   // TS/JS: import_statement, export ... from, require("x"), dynamic import("x")
   // Rust: `use` declarations (store the path text, e.g. "crate::db::schema") and `mod x;`
pub fn resolve_import(from: &str, raw: &str, known: &HashSet<String>) -> Option<String>;
   // TS/JS: only relative ("./", "../") specifiers; try .ts .tsx .js .jsx, /index.ts etc.; bare packages return None
   // Rust: "crate::a::b" -> src/a/b.rs or src/a/b/mod.rs or src/a.rs; others None
```
Tree-sitter parse failures must never panic; return an empty list.

### `src/rules.rs`
File `<root>/.forge/rules.toml`:
```toml
[[layer]]
name = "api"
paths = ["src/api/**"]
may_import = ["handlers"]     # layers this layer may import; same-layer imports are always allowed
[[layer]]
name = "handlers"
paths = ["src/handlers/**"]
may_import = ["db"]
[[layer]]
name = "db"
paths = ["src/db/**"]
may_import = []
```
```rust
pub struct Layer { pub name: String, pub paths: Vec<String>, pub may_import: Vec<String> }
pub struct Rules { pub layers: Vec<Layer> }                 // compiled globsets kept internally
impl Rules {
  pub fn load(root: &Path) -> ForgeResult<Rules>;            // missing file => empty rules (no violations ever)
  pub fn layer_of(&self, path: &str) -> Option<&Layer>;
  pub fn allows(&self, from: &str, to: &str) -> bool;
  pub fn rule_text(&self, from: &str, to: &str) -> String;   // e.g. "api may only import: handlers"
}
```

### `src/graph.rs`
```rust
pub struct ProjectIndex { /* files: HashMap<String, FileEntry>, known: HashSet<String> */ }
pub struct ResolvedImport { pub target: String, pub line: u32 }
impl ProjectIndex {
  pub fn build(root: &Path) -> ProjectIndex;
  pub fn update_file(&mut self, path: &str, content: &str);   // re-parse one file (used for staged content too)
  pub fn remove_file(&mut self, path: &str);
  pub fn imports_of(&self, path: &str) -> Vec<ResolvedImport>;
  /// Layer-level graph for the Architecture tab. Node per rules layer (kind layer). Node status:
  /// "new" if any changed file of kind New is in the layer, "modified" if any Modified, "planned" if the
  /// layer has no files yet, else "unchanged". Edges = declared may_import plus actually used layer-to-layer imports.
  pub fn to_arch_graph(&self, rules: &Rules, changed: &[(String, ChangeKind)]) -> ArchGraph;
}
```
If rules are empty, build a graph with one module node per top-level `src/*` directory instead.

### `src/conflict.rs`
```rust
pub struct Violation { pub path: String, pub line: u32, pub from_layer: String, pub to_layer: String, pub target: String, pub rule: String }
/// Parse staged content of each file, resolve imports, and report every import that crosses layers illegally.
pub fn check_staged(index: &ProjectIndex, rules: &Rules, staged: &[(String, String)]) -> Vec<Violation>;
pub fn violation_to_conflict(v: &[Violation], session_id: &str, ruleSource: &str) -> Conflict;
   // description summarizes the violation; evidence = "path:line" list; proposedFlow = suggested compliant route
   // (e.g. "Add a function in the 'handlers' layer", "Call it from 'api' instead of 'db'"); reasoning left empty (the agent fills it)
```
### `tests/conflicts.rs`
api importing db directly is a violation; api importing handlers is fine; same-layer import fine; files outside any layer ignored; empty rules => no violations; Rust `use crate::db::x` resolves; bare npm imports ignored.

---

## Crate `forge-term` — terminals and tasks

Purpose: run user terminals and agent commands in PTYs, stream output, detect errors and ports. Deps: forge-protocol, portable-pty, tokio, regex, uuid, tracing.

### `Cargo.toml`, `src/lib.rs`
Re-export `TermManager`, `CommandResult`.

### `src/task.rs`
```rust
pub struct CommandResult { pub exit_code: Option<i32>, pub output: String, pub timed_out: bool }
pub struct OutputAnalyzer;   // stateful line parser
impl OutputAnalyzer { pub fn feed(&mut self, chunk: &str) -> AnalyzerOutput }
pub struct AnalyzerOutput { pub error_lines: Vec<String>, pub port: Option<u16> }
```
Error heuristics (case-insensitive): lines containing `error TS\d+`, `error[E\d+]`, `Error:`, `FAILED`, `panicked at`. Port: `localhost:(\d+)` or `127.0.0.1:(\d+)` or `:(\d{4,5})\b` after the word "listening" or "Local:".

### `src/manager.rs`
```rust
pub struct TermManager { /* map ProcessId -> handle; root; tx: broadcast::Sender<CoreEvent> */ }
impl TermManager {
  pub fn new(root: PathBuf, tx: broadcast::Sender<CoreEvent>) -> Self;
  /// Open an interactive PTY running `command` (empty => user's shell: powershell.exe on Windows, $SHELL or /bin/bash on Linux).
  /// Emits ProcessUpdated on state change, TerminalOutput batched (flush every 30ms or 4KB), ErrorRaised for new error lines
  /// (source terminal, processId set; dedupe identical consecutive lines) and bumps ProcessInfo.errorCount.
  pub fn open(&self, label: &str, command: &str) -> ForgeResult<ProcessInfo>;
  pub fn input(&self, id: &str, data: &str) -> ForgeResult<()>;
  pub fn resize(&self, id: &str, cols: u16, rows: u16) -> ForgeResult<()>;
  pub fn close(&self, id: &str) -> ForgeResult<()>;
  pub fn list(&self) -> Vec<ProcessInfo>;
  /// Non-interactive run for the agent `run_command` tool. Working dir = project root. Output capped at 64KB (keep tail).
  pub async fn run_to_completion(&self, command: &str, timeout: Duration) -> ForgeResult<CommandResult>;
  pub fn shutdown(&self);     // kill all children
}
```
Use `spawn_blocking` for PTY reads. Children must be killed on `close`/`shutdown`/drop. Windows uses ConPTY via portable-pty automatically. Never log command output.

---

## Project templates (copied into a new user project by the app)

### `templates/forge-project/.forge/context.toml`
The default manifest (mode hard, four files, all enabled).
### `templates/forge-project/.forge/rules.toml`
The example three-layer rules above, with comments explaining each field.
### `templates/forge-project/.forge/context/AGENTS.md`
Short operating instructions for agents: read all context first; never edit protected paths without asking; keep handlers thin; summarize every file you changed at the end of each task; if a design conflicts with ARCHITECTURE.md, call `raise_conflict` instead of proceeding.
### `.../skills.md`
Placeholder list of project skills (REST design, testing approach) users can edit.
### `.../ARCHITECTURE.md`
Template with sections: Overview, Layers (api → handlers → db), Rules, Decisions log.
### `.../conventions.md`
Template with naming, error handling and testing conventions.

---
*End of batch 02.*
