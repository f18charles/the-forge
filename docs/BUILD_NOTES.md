# Forge build notes — spec 13 (P2) and spec 14 (cross-OS workflow)

## Decisions

- **Option B confirmed** (spec 13 decision log): VS Code workbench via
  `monaco-vscode-api` inside Tauri. Option C rejected. Spec 12 dropped.
- **No size, RAM or startup limits.** The old `ubuntu-evidence` CI job and its
  Xvfb measurement gate were removed in W0. The measurement scripts remain in
  `scripts/` for reference only.
- **Styling out of scope**: workbench default dark theme plus plain Forge
  panels.
- **Trust boundary**: user-initiated file operations live in
  `forge-core::userfs`; agent tools never depend on it and still write only
  through the overlay.
- **Cross-OS scripts** (spec 14) are Node scripts in `scripts/*.mjs`; only
  prerequisite installation is OS-specific (`setup-ubuntu.sh`,
  `setup-windows.ps1`).

## Known issues / notes

- Watch this file evolve per work package (W0–W9 and spec 14 sections 1–7).
- W9 (retiring `apps/desktop`) is proposal-only until the user approves; no
  files are deleted in this phase.

## Spec 14 §3 — check entry point and cross-OS tests

- Line endings: **exact UTF-8 bytes are hashed** (SHA-256). CRLF and LF are
  intentionally different hashes; accepted/staged content is written back
  byte-for-byte and context files are never normalised. Tests cover both.
- `safe_join` now rejects Windows drive prefixes (`C:/...`), UNC/absolute
  paths, trailing dots/spaces and reserved device names (`CON`, `NUL`,
  `COM1`...) on every OS, not just Windows.
- The template `.forge/context.toml` used `[[file]]` while the manifest struct
  expects `[[files]]`; corrected so new projects actually load context files.
- `scripts/check.mjs` runs check-case, cargo fmt/clippy/test, tsc for both UIs,
  desktop unit tests, workbench UI build and Playwright in order.

## Spec 14 §4 — OS-specific risks

- **Keychain**: keyring errors now carry the OS-specific fix text (Linux:
  start `gnome-keyring-daemon` in a D-Bus session; Windows: check Credential
  Manager). The opt-in encrypted-file fallback is **not built yet** — noted as
  a known issue; `pnpm doctor` checks Secret Service availability and fails
  with the fix command.
- **Webview**: `FORGE_WEBKIT_COMPAT=1` sets `WEBKIT_DISABLE_DMABUF_RENDERER=1`
  and `WEBKIT_DISABLE_COMPOSITING_MODE=1` before Tauri starts. WebView2/missing
  runtime is checked by `pnpm doctor`; `FORGE_NATIVE_FRAME=1` keeps the native
  frame.
- **Paths**: drive letters, UNC prefixes, reserved Windows names and trailing
  dots/spaces rejected by `safe_join` on every OS (tested).
- **File watching**: `pnpm doctor` warns when `fs.inotify.max_user_watches` is
  low on Linux.
- **Shell profiles / trash / reveal** are implemented and tested in W2/W3.

## W1 — Shell and layout

- `pnpm dev` / `pnpm build` / `pnpm ui` now run `apps/workbench`; the old
  shell is `dev:legacy` / `build:legacy` / `ui:legacy`.
- The workbench Tauri shell now owns `forge-core` and exposes the full shared
  protocol command surface (same names/shapes as `apps/desktop`) plus the
  read-only `fs_*` provider commands.
- React top bar (menus, model picker, Stop all, settings gear, frameless window
  controls and resize handles), tab strip (Agents / File View / Architecture &
  Context) and Settings page are wired to the Forge store; workbench parts stay
  mounted so editors survive tab switches.
- Status bar items are contributed through the workbench `IStatusbarService`:
  branch, context n/n, agents running, files to review/errors, model, tokens/cost
  and settings. Forge commands (`forge.openSettings`, `forge.openTab.*`,
  `forge.stopAll`) are registered on the workbench command service and used by
  menu/status-bar clicks.
- Playwright W1 tests: shell boots, tabs render, file survives tab switches,
  menus/gears/commands work, window controls render frameless.

## W2 — Terminal and shell profiles

- Terminal uses the xterm custom view (`TerminalDrawer`) backed by `forge-term`
  through `termOpen/termInput/termResize/termClose` and `terminalOutput`;
  output arriving before mount is buffered in `terminalBus` and replayed.
- `forge-term::TermManager` now spawns shells in the project root, supports
  `open_profile` (direct binary + args, no shell wrapper), and `Core::open_project`
  updates the root.
- `listShellProfiles` detects `/etc/shells` entries (Unix) and PowerShell, pwsh,
  cmd, Git Bash + `wsl -l -q` distros (Windows), with injectable `FsProbe`
  tests for both layouts. `TermOpenArgs.profileId` selects a profile;
  `Settings.terminal.defaultProfile` picks the default (first profile when empty).
- Workbench terminal header has a profile dropdown; Playwright covers default
  profile, two tabs, resize, Ctrl+C input and pre-mount output replay.

## W3 — File operations and saving (user actions only)

- `forge-core::userfs` + protocol commands `fsCreateFile`, `fsCreateDir`,
  `fsRename`, `fsDelete`, `fsCopy`, `fsWriteFile`, `fsReveal`; all paths go
  through `safe_join` and refuse `.forge/**` / `.git/**` (message points to the
  Architecture tab). Delete uses the `trash` crate; when the OS trash is
  unavailable it returns a clear error and the UI confirms a permanent delete.
- `fsWriteFile` takes an optional `expectedHash`; a mismatch returns
  `hashMismatch`, and the workbench file provider shows a save-conflict error.
- Every user op appends a `UserFileOp` audit entry (op + path, never content).
- Workbench `file:` provider is writable (write/delete/rename/copy/mkdir) with
  open-file hash tracking and external change notifications from `fs_changed`.
- File menu / command service: New File, New Folder, Rename, Delete, Copy As,
  Reveal, Save. (Explorer context-menu contributions are not wired yet; noted
  as a follow-up.)
- Tests: `forge-core` userfs temp-dir tests (create/rename/delete/escape/
  `.forge` rejection/hash conflict/trash fallback); Playwright creates a file,
  types, saves with Ctrl+S, renames and deletes it.

## W4 — `.forge` handling (trust requirement)

- `.forge/**` is hidden from the workbench file provider (`fs_stat`/`fs_read_dir`
  skip it, `fs_read_file` refuses with "Edit project rules in the Architecture
  tab"). Core `list_dir` already hides `.forge`, `.git`, `node_modules`,
  `target`; search excludes it in W5.
- `.forge/**` is **always** protected in `write_file::protected_rule`; the
  `protectedPaths` setting only adds patterns and cannot remove it. Agent edits
  there raise the approval conflict card with `ruleSource: "protectedPaths"`.
- Shell rule guard: `forge-agents::rules_guard` snapshots `.forge/context/**`,
  `.forge/rules.toml`, `.forge/context.toml` before and after every executed
  shell command (auto-approved, user-approved in runner, and tool path). Any
  byte change is reverted immediately, audited as `RulesModified`, and raised
  as a `projectRulesChanged` conflict card containing the attempted unified
  diff and a Revert/review flow. Tests prove a fake command editing
  `.forge/rules.toml` is caught, the file is restored and `run_command` turns
  into a conflict.
- Known gap: the workbench explorer context menu does not yet expose file ops
  (File menu commands do); context docs editor reuses the desktop Architecture
  panel in W7.

## W5 — Search and Quick Open

- `forge-core::search`: `searchFiles { query, limit }` and `searchText
  { pattern, regex, caseSensitive, include?, exclude?, limit }` using `ignore`
  (respects .gitignore) plus `globset`/`regex`. `.forge`, `.git`,
  `node_modules`, `target` are always excluded; results cap at 5,000 with
  `truncated`; staged overlay content replaces disk content and is marked
  `staged: true`.
- Commands wired in both Tauri shells and the bridge; unit tests cover path
  matching, regex/case handling, include/exclude globs, gitignore and staged
  markers.
- Workbench UI: Forge Quick Open (Ctrl+P) and Search Text (Ctrl+Shift+F) in
  `ForgeSearch.tsx` call the new commands, show a `staged` chip and open the
  file (or staged diff). The native VS Code Quick Open remains available via
  command palette. Playwright covers quick open, text search and staged marker.

## W6 — Keybindings and layered settings

- `forge-core::layers` merges user `<config>/forge/settings.json` with project
  `.forge/settings.json` for the `editor`, `terminal` and `files` namespaces;
  project keys win. Project files are filtered to those namespaces only and
  every security/trust key (`approveShellCommands`, `protectedPaths`,
  `gateMode`, `hooks`, `mcp`, `commands`, ...) is stripped recursively — a
  cloned repo cannot enable shell approval/hooks/MCP/commands or remove .forge
  protection. Tests cover both.
- `load_keybindings` merges user `keybindings.json` with read-only project
  `.forge/keybindings.json`, project entries overriding the same key.
- Workspace trust stays enabled in the workbench config.
- Known gap: the workbench configuration/keybinding editor UI is not yet wired
  to `layers` (the Rust API and tests are); VS Code's default keymap is active
  through the keybindings service override.

## W7 — Port the Forge panels

- Agents tab reuses the desktop React components (`AgentsTab` + session tabs,
  transcript, prompt box, context-loaded card, review/conflict cards) wired
  through the shared bridge/store.
- Architecture & Context tab reuses `ArchitectureTab` (run-order strip, context
  list with reorder, diagram); `ContextFileEditor` is a plain textarea calling
  `readContextFile`/`writeContextFile` instead of loading a second Monaco
  instance.
- Review panel (`ForgeReview.tsx`) lists staged files, opens the native diff
  (`file:` vs `forge-staged:`) and keeps Accept disabled until the diff has
  been opened. Accept sends the hash captured when the diff opened; editing
  the staged side afterwards yields `hashMismatch` and requires reopening the
  diff. Reject leaves disk untouched. Playwright covers stage → diff → edit →
  old hash refused → accept new hash → exact bytes, and reject.
- Known gaps: the review list is a Forge panel, not a registered workbench
  view/SCM group; new/deleted editor decorations and the "not mentioned in
  summary" chip are not implemented; explorer context-menu actions are not
  wired (File menu commands work); Agents composer is still the desktop
  PromptBox (no Plan/Build mode switch UI yet).

## W8 — Token breakdown

- New protocol `UsageBreakdown { systemPrompt, contextBundle, history,
  toolOutputs, fileReads, userMessages, output, reasoning, estimated }` on
  `UsageInfo` (therefore carried by `usageUpdated`) and top-level
  `Snapshot.usageBreakdown`.
- Runner accounts per step from message/tool text (chars/4) and marks the
  breakdown estimated; `Budget` stores the breakdown so `Snapshot` reports it.
  `provider_mock.rs` asserts the breakdown categories on a mock-provider run.
- Workbench right sidebar `Usage` panel shows the breakdown, total tokens,
  total cost and an estimated marker; status bar keeps `tokens · cost`.
  Playwright emits a `usage_updated` event and checks the panel and status bar.
- Known gap: breakdown is stored for the last run/aggregate in Snapshot, not
  broken down per session in the UI yet.

## W9 — Retire the old shell (proposal only — no deletion without approval)

Candidates in `apps/desktop` that are now duplicated/unused by the primary
workbench (`apps/workbench`) once W1–W8 are accepted:

- `apps/desktop/src/components/layout/{TopBar,MenuBar,Menu,StatusBar,ResizeHandles,MainTabs,LeftSidebar,RightSidebar,TerminalDrawer}.tsx`
  — shell replaced by workbench top bar / tabs / status service / terminal
  drawer (desktop copies remain for `dev:legacy`).
- `apps/desktop/src/components/files/*` and `explorer/*` — replaced by the
  workbench file provider + VS Code explorer; `FileViewTab`, `EditorPane`,
  `DiffPane`, `OpenFileTabs`, `FileToolbar`, `ReviewBanner` plus their test are
  unused in the workbench.
- `apps/desktop/src/lib/{monaco.ts,fileKind.ts}` and related Monaco singleton —
  workbench uses `monaco-vscode-api`; `ContextFileEditor` uses a textarea.
- `apps/desktop/src/bridge/mockData.ts` and `src-tauri` command shell — only
  needed if the legacy app is kept for one release as a fallback.
- Keep: `apps/workbench` (primary), all `crates/*`, docs/templates. Awaiting
  user approval before deleting anything; `apps/desktop` stays buildable in
  CI via the workspace.

## Remaining known issues across P2

- Explorer context menus and native SCM group for "Agent review" are not wired
  (File menu + ForgeReview panel cover the behavior).
- Workbench configuration/keybinding editor is not wired to `layers` (Rust
  API + tests exist; VS Code default keymap active).
- Keychain encrypted-file fallback is opt-in design only, not implemented.
- Check 2 terminal works as the custom xterm view; workbench's built-in
  terminal service override is not used.
- Windows manual verification and `apps/desktop` removal await user action.
