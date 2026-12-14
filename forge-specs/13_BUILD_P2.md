# 13 — Build P2: Forge on the workbench (functional first)

Decision log: Option B is chosen (VS Code workbench via `monaco-vscode-api` inside Tauri). Option C is rejected. Spec 12 is dropped. **No size, RAM or startup limits.** RAG and Postgres are scrapped. Autopilot is paused. **Styling is out of scope**: use the workbench's default dark theme and plain Forge panels. Build to be functional; optimization comes later.

Branch: create `feat/workbench-main` from `spike/workbench-evidence`. One commit per work package (W0–W9), each with tests. Before each commit: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, UI build + tests. Keep `apps/desktop` working until W9. Protocol changes go into `forge-protocol`, `types/protocol.ts`, `docs/PROTOCOL.md` and the mock bridge together. Read `00_CONTEXT_AND_TREE.md` section 7 (trust rules) first; nothing below may weaken them. Record decisions and problems in `docs/BUILD_NOTES.md`.

**Trust boundary for this phase:** commands written for *user* actions (file operations, saving) live in a new module `forge-core::userfs`. Agent tools must not depend on it (agents write only through the overlay). Add a test or dependency check that `forge-agents` does not import `userfs`.

---

## W0 — Housekeeping
- CI: remove the `ubuntu-evidence` (Xvfb/measurement) job and every RAM/startup limit check. Keep the compile, test, clippy and bundle jobs on both Ubuntu and Windows.
- `docs/SPIKE_REPORT.md`: set verdict to **GO (Option B)**, note memory limits were dropped by decision, and that the terminal (Check 2) is built in W2. Delete references to spec 12.

## W1 — Shell and layout
- Make `apps/workbench` the primary app (`pnpm dev`/`pnpm build` run it; `apps/desktop` stays available as `dev:legacy`).
- Layout in Custom Views mode: React top bar (menus File/Edit/View/Agent/Help wired to workbench commands via the command service, Stop all, settings gear, window controls, frameless with resize handles, as in spec 07 A1–A2); a React tab strip **Agents / File View / Architecture & Context**; activity bar, side panel, editor part, bottom panel and status bar as workbench parts. Editors must survive switching tabs.
- Forge status bar items contributed through the status bar service: git branch, context n/n, agents running, N to review, model, tokens/cost, settings.
- Acceptance: Playwright test opens each tab, opens a file in File View, switches tabs and back with the file still open.

## W2 — Terminal and shell profiles
- Terminal panel backed by `forge-term` (service backend; fall back to an xterm custom view if needed). Starts in the project folder.
- New command `listShellProfiles` → `{ id, name, path, args }[]`. Detect on Windows: Windows PowerShell, PowerShell 7 (`pwsh`), cmd, Git Bash (search `Git\bin\bash.exe` under Program Files and the PATH), WSL distros (`wsl -l -q`); on Linux/macOS: entries of `/etc/shells` that exist (bash, zsh, fish, sh). Settings key `terminal.defaultProfile`; profile dropdown in the terminal header; `termOpen` takes a profile id.
- Acceptance: tests for detection logic with fake file systems; typing, resize, Ctrl+C, two tabs, output before mount not lost.

## W3 — File operations and saving (user actions only)
- New commands in `forge-core::userfs`: `fsCreateFile`, `fsCreateDir`, `fsRename`, `fsDelete` (OS trash via the `trash` crate; fall back to confirm-then-delete), `fsCopy`, `fsWriteFile {path, content, expectedHash?}`, `fsReveal` (open in OS file manager). All paths go through `safe_join`; none may touch `.forge/**` (use the Architecture tab) or `.git/**`.
- Writable `file:` provider: Explorer context menu actions (new file/folder, rename, delete, copy path, reveal), drag-and-drop move, dirty markers, `Ctrl+S`, auto-save setting, save-as-new-hash conflict detection (if disk changed since open, show the workbench's conflict dialog), external changes via the existing watcher.
- Audit: append `UserFileOp` entries (path + op only, no content).
- Acceptance: cargo tests on temp dirs (create/rename/delete/escape attempts/`.forge` rejection); Playwright test creates a file, edits, saves, renames, deletes.

## W4 — `.forge` handling (trust requirement)
- **Hidden:** `.forge/**` does not appear in Explorer, Quick Open, Search, or File View. The `file:` provider refuses to list/open it from the workbench, with the message "Edit project rules in the Architecture tab".
- **Context docs live only in the Architecture & Context tab** (list, reorder, editor via `writeContextFile`; diagram). The File View never opens them.
- **Protected by default:** `.forge/**` is always a protected path in the core; the setting `protectedPaths` can add paths but cannot remove this one. Any agent edit there raises the approval conflict card (`ruleSource: "protectedPaths"`).
- **Shell commands cannot silently change rules:** before and after every approved shell command, hash `.forge/context/**`, `.forge/rules.toml`, `.forge/context.toml`; if anything changed, raise a conflict card ("A command modified your project rules") with the diff and a **Revert** option, and audit it.
- Acceptance: tests for each point, including a fake command that edits `.forge/rules.toml`.

## W5 — Search and Quick Open
- New commands `searchFiles {query, limit}` and `searchText {pattern, regex, caseSensitive, include?, exclude?, limit}` using the `ignore` crate; cap results (5,000) and return `truncated`. Exclude `.forge`, `.git`, `node_modules`, `target`, and gitignored files by default.
- Back the workbench's search service and Quick Open (`Ctrl+P`); `Ctrl+Shift+F` panel works. Staged files from the overlay appear in Quick Open and search with a "staged" marker.
- Acceptance: unit tests for glob/regex handling; Playwright search test.

## W6 — Keybindings and layered settings
- VS Code default keymap through the keybindings service; user overrides in `<config>/forge/keybindings.json`, project overrides in `.forge/keybindings.json` (loaded read-only in the app, edited by the workbench's keybinding editor into the user file).
- Settings: user `<config>/forge/settings.json` and project `.forge/settings.json` feed the configuration service (editor, terminal, files); project overrides user. Forge-specific settings (providers, models, safety, gate mode) stay in the existing React Settings page, opened from the gear/menu. Cloned projects cannot enable hooks, MCP or commands without approval (workspace trust service), even though those features land later.
- Acceptance: tests that layering works and a project file cannot override security settings (`approveShellCommands`, `.forge` protection).

## W7 — Port the Forge panels
- **Agents tab:** reuse the existing React components (session tabs, transcript, composer, context-loaded card, review cards, conflict cards, subagent placeholders not needed yet), wired through the Tauri bridge to the unchanged core commands. Composer modes: Plan / Build only.
- **Review:** the staged files appear as a workbench view and as an SCM group "Agent review"; click opens the native diff editor (`file:` vs `forge-staged:`); per-file Accept/Reject buttons call `acceptFile(path, contentHash)` / `rejectFile`. No accept-all. Accept is disabled until the diff is loaded.
- **File modes in the editor part:** modified → diff editor; new → editor on the staged content with every line decorated as added; deleted → read-only with removed decoration; plain → normal editor. Review banner (kind-specific text, "not mentioned in agent's summary" chip) as an editor overlay/notification.
- **Architecture tab:** reuse `ArchitectureTab` (run-order strip, context list with reorder, context editor via `readContextFile`/`writeContextFile`, diagram).
- Acceptance: Playwright flow on a mocked core: stage → open diff → edit staged side → old hash refused → accept new hash → file written exactly; reject leaves disk untouched.

## W8 — Token breakdown
- Track per run and per session: system prompt + context bundle, history, tool outputs, file reads, user messages, output, reasoning tokens (provider-reported where available, otherwise estimate and mark as estimated). New protocol type `UsageBreakdown` (categories above + `estimated: boolean`) added to `Snapshot` and sent in `usageUpdated`.
- UI: right sidebar "Usage" section with a breakdown per session and total cost; status bar keeps `tokens · cost`. Purpose: show where tokens actually go before any optimization is attempted.
- Acceptance: unit tests for the accounting with the mock provider.

## W9 — Retire the old shell (needs the user's approval)
When W1–W8 pass, list what in `apps/desktop` is unused and propose removal in `docs/BUILD_NOTES.md`; do **not** delete until the user approves.

---

## Out of scope for this phase
RAG/embeddings/Postgres, LSP, debugger, tasks/tests, MCP, hooks, skills/commands, subagents, Autopilot, sessions as editor tabs, themes/icon themes, remote development, any performance work.

## Done when
All packages committed with passing tests on Windows and Ubuntu CI (compile/test/bundle), `docs/BUILD_NOTES.md` lists decisions, known issues and anything not finished, and you report the branch name, commit list, and the exact commands to run the app on Windows.
