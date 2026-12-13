# BATCH 01 — Foundations: workspace configs, protocol, overlay, audit

Prerequisite: `00_CONTEXT_AND_TREE.md` pasted first. Generate every file listed here, in order.

---

## Root files

### `Cargo.toml`
Cargo workspace. `resolver = "2"`. Members: all `crates/*` and `apps/desktop/src-tauri`. `[workspace.package]` with `version = "0.1.0"`, `edition = "2021"`, `license = "MIT"`. `[workspace.dependencies]` pinning shared deps (tokio with `full`, serde with `derive`, serde_json, thiserror, tracing, sha2, hex, similar, uuid with `v4`+`serde`, chrono, async-trait, futures, tempfile for dev). Crates may use `dep.workspace = true`. Release profile: `lto = "thin"`, `codegen-units = 1`, `strip = true`.

### `rust-toolchain.toml`
Stable channel, components `rustfmt` and `clippy`.

### `pnpm-workspace.yaml`
Packages: `apps/*`.

### `package.json` (root)
Private. Scripts: `dev` (runs `pnpm --filter desktop tauri dev`), `build` (`pnpm --filter desktop tauri build`), `ui` (`pnpm --filter desktop dev:ui` — browser-only with mock bridge), `lint`, `test:rust` (`cargo test --workspace`).

### `.gitignore`
Standard Rust + Node + Tauri ignores (`target`, `node_modules`, `dist`, `.forge/forge.db`, `.forge/audit.log`, `*.log`, `.DS_Store`).

### `README.md`
Short: what Forge is, the three trust rules, prerequisites (Rust, Node 20+, pnpm, Tauri Linux deps for Ubuntu: `libwebkit2gtk-4.1-dev build-essential libssl-dev libayatana-appindicator3-dev librsvg2-dev`), run commands (`pnpm install`, `pnpm dev`, `pnpm ui`, `cargo test --workspace`), repo layout summary.

### `docs/PROTOCOL.md`
Human-readable copy of section 5 of the shared context (types, commands, events, errors).

### `docs/ARCHITECTURE.md`
Describe the crates and who depends on whom: `forge-protocol` ← everything; `forge-overlay`, `forge-audit`, `forge-context`, `forge-index`, `forge-term` ← `forge-agents` ← `forge-core` ← `forge-desktop`. Describe the data flow of one agent change (propose → stage → architecture check → per-file review → accept → write) and the trust rules.

---

## Crate `forge-protocol`

Purpose: the shared contract. Pure data types, no logic, no I/O. Deps: serde, serde_json, thiserror.

### `crates/forge-protocol/Cargo.toml`
### `crates/forge-protocol/src/lib.rs`
`pub mod types; pub mod commands; pub mod events; pub mod error;` and `pub use` of everything so consumers write `forge_protocol::PendingFile`.

### `src/types.rs`
All types from section 5.1 exactly (including enums, `TranscriptItem` as a `tag = "type"` enum). Add `impl Default` for `Settings` (provider deepseek, baseUrl `https://api.deepseek.com`, models architect `deepseek-pro` / builder `deepseek-flash`, sessionBudgetUsd 5.0, gateMode hard, rereadContext true, approveShellCommands true, protectedPaths empty, editor 13/false/changes, theme materialDark) and for `UsageInfo`, `GitInfo`, `ArchGraph`.

### `src/commands.rs`
One request struct per command in 5.2 that has arguments (e.g. `ReadFileArgs`, `SendPromptArgs`, `AcceptFileArgs`, …), camelCase. Plus `pub const COMMAND_NAMES: &[&str]` listing the snake_case command names.

### `src/events.rs`
Payload structs for events with composite payloads (`TranscriptAppended`, `StreamDelta`, `TerminalOutput`, `ErrorCleared`, `FsChanged`), plus `pub enum CoreEvent` (one variant per event in 5.3, carrying its payload) and `impl CoreEvent { pub fn name(&self) -> &'static str; pub fn payload(&self) -> serde_json::Value }` — `name` returns `"forge://session_updated"` style names, `payload` returns the variant's payload serialized exactly as in section 5.3 (no wrapper object).

### `src/error.rs`
`ForgeError { code: ErrorCode, message: String }`, `ErrorCode` enum (camelCase) from 5.4, constructors (`ForgeError::hash_mismatch(...)`, etc.), `Display`, `std::error::Error`, `From<std::io::Error>`, `From<serde_json::Error>`. `pub type ForgeResult<T>`.

---

## Crate `forge-overlay` (the heart of the trust model)

Purpose: staging area for agent edits plus the accept/reject state machine. Deps: forge-protocol, sha2, hex, similar, tempfile (dev), tracing.

### `Cargo.toml`, `src/lib.rs`
Re-export `Overlay`, `StagedFile`, `hash_content`, `safe_join`, `compute_diff`.

### `src/hash.rs`
`pub fn hash_content(s: &str) -> String` — hex SHA-256 of UTF-8 bytes.

### `src/fsio.rs`
- `pub fn safe_join(root: &Path, rel: &str) -> ForgeResult<PathBuf>` — reject absolute paths, `..`, empty, and backslashes; normalize; result must stay inside `root` (code `pathEscapes`).
- `pub fn read_to_string_opt(path) -> ForgeResult<Option<String>>` (None if missing).
- `pub fn atomic_write(path, content) -> ForgeResult<()>` — create parent dirs, write to a temp file in the same directory, fsync, rename over target.

### `src/diff.rs`
`pub fn compute_diff(path: &str, original: &str, proposed: &str) -> FileDiff` using `similar` line diff. Fill `lines` with `DiffLine` (context lines get both numbers, add only `newNo`, remove only `oldNo`), `additions`, `deletions`, `proposedHash`. Trailing-newline handling must not create a phantom last line.

### `src/staged.rs`
`pub struct StagedFile { pub path, pub kind: ChangeKind, pub original: Option<String>, pub original_hash: Option<String>, pub content: String, pub session_id: String, pub status: ReviewStatus, pub mentioned: bool }` with `fn to_pending(&self) -> PendingFile` (computes additions/deletions via diff) and `fn proposed_hash(&self) -> String`.

### `src/overlay.rs`
```rust
pub struct Overlay { root: PathBuf, files: BTreeMap<String, StagedFile> }
impl Overlay {
  pub fn new(root: PathBuf) -> Self;
  /// Stage an agent write. Reads current disk content as `original`. kind=new if file absent.
  /// Re-staging an already staged path replaces content and resets status to Pending.
  pub fn stage(&mut self, path: &str, content: String, session_id: &str) -> ForgeResult<PendingFile>;
  pub fn stage_delete(&mut self, path: &str, session_id: &str) -> ForgeResult<PendingFile>;
  /// User edited the staged file in the editor. Replaces content, status back to Pending.
  pub fn update_by_user(&mut self, path: &str, content: String) -> ForgeResult<PendingFile>;
  /// What agents and the UI should see: staged content if present, else disk content.
  pub fn read_through(&self, path: &str) -> ForgeResult<Option<String>>;
  pub fn list(&self) -> Vec<PendingFile>;           // sorted by path, only status Pending|Stale
  pub fn diff(&self, path: &str) -> ForgeResult<FileDiff>;
  /// THE ONLY function that writes agent content to disk.
  /// Fails with hashMismatch (and marks Stale) if hash_content(staged.content) != expected_hash.
  /// Fails with hashMismatch (marks Stale) if the file on disk changed since staging (original_hash differs).
  pub fn accept(&mut self, path: &str, expected_hash: &str) -> ForgeResult<()>;
  pub fn reject(&mut self, path: &str) -> ForgeResult<()>;   // drops it; disk untouched
  pub fn mark_mentioned(&mut self, paths: &[String]);        // from agent's final summary
  pub fn pending_count(&self) -> usize;
}
```
Deleting: `accept` of a `deleted` file removes it from disk. Accepted and rejected files are removed from the overlay map after the operation. Add `tracing` logs (no content).

### `tests/overlay_flow.rs`
Use `tempfile`. Tests: stage new file does not create it on disk; accept with correct hash writes it; accept with wrong hash fails and marks stale; accept fails if disk changed after staging; reject leaves disk untouched; `read_through` returns staged content; `safe_join` rejects `../x`, `/etc/passwd`, `a\\b`; user edit changes hash so the old hash no longer accepts; re-stage resets to pending; diff counts correct for modified and new files.

---

## Crate `forge-audit`

Purpose: tamper-evident append-only action log. Deps: forge-protocol (for error), serde, serde_json, sha2, hex, chrono, tracing, tempfile (dev).

### `Cargo.toml`, `src/lib.rs`
Re-export `AuditLog`, `AuditEntry`, `AuditKind`.

### `src/entry.rs`
```rust
pub enum AuditKind { ContextLoaded, ToolCall, Staged, Accepted, Rejected, ConflictRaised, ConflictResolved, CommandApproved, Warning }
pub struct AuditEntry { pub seq: u64, pub ts: i64, pub session_id: Option<String>, pub kind: AuditKind, pub detail: serde_json::Value, pub prev_hash: String, pub hash: String }
```
`hash = hex(sha256(prev_hash + canonical_json(seq, ts, sessionId, kind, detail)))`. Canonical JSON = serde_json with sorted keys (use `BTreeMap`/`serde_json::Value` normalization). Genesis `prev_hash` = 64 zeros.

### `src/log.rs`
```rust
pub struct AuditLog { path: PathBuf, last_hash: String, next_seq: u64 }
impl AuditLog {
  pub fn open(path: PathBuf) -> ForgeResult<Self>;  // creates file; loads last entry to continue the chain
  pub fn append(&mut self, session_id: Option<&str>, kind: AuditKind, detail: serde_json::Value) -> ForgeResult<AuditEntry>;
  pub fn verify(path: &Path) -> ForgeResult<VerifyReport>;  // recompute whole chain
  pub fn tail(&self, n: usize) -> ForgeResult<Vec<AuditEntry>>;
}
pub struct VerifyReport { pub ok: bool, pub entries: u64, pub first_bad_seq: Option<u64> }
```
JSON lines, one entry per line, flushed on every append. Never store file contents or secrets in `detail` (paths, hashes and counts only). Tests inline (`#[cfg(test)]`): chain verifies; editing one line breaks verification at that seq; reopen continues the chain.

---
*End of batch 01.*
