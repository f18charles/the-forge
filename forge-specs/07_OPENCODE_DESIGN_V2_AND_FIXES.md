# 07 — opencode prompt: design v2 + remaining fixes

Context: branch `integration/forge-build` builds, tests pass, clippy and `tsc` are clean, a Windows NSIS bundle exists. This prompt covers (A) the updated design, then (B) the open engineering items, in priority order. Read `forge-specs/00_CONTEXT_AND_TREE.md` (protocol and trust rules stay the source of truth) and open `Forge.html` in a browser as the visual spec: it is the approved design (v2). Where this file and the HTML disagree, the HTML wins for looks and this file wins for behavior.

Rules: one commit per numbered step, run `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `pnpm --filter desktop build:ui` before each commit. Do not change the protocol (it exists in `forge-protocol`, `types/protocol.ts`, `docs/PROTOCOL.md`; if a step truly needs a change, change all three and say so). Do not merge to `main`. Record anything you cannot finish in `docs/INTEGRATION_NOTES.md`.

---

## Step 0 — line endings
Repo shows CRLF noise from Windows. Add `.gitattributes` with `* text=auto eol=lf` (and `*.ico binary`, `*.png binary`), run `git add --renormalize .`, commit alone as "normalize line endings".

---

# Part A — Design v2 (UI)

Tabs do **not** change: Agents, File View, Architecture & Context stay as they are in the repo. The left sidebar contains only the explorer (no context section). Do not add anything for those.

## A1. Top bar (`components/layout/TopBar.tsx`)
Match the HTML header:
- Left: `FORGE`, then the menu bar (`File`, `Edit`, `View`, `Agent`, `Help`), visible from the `lg` breakpoint up (`hidden lg:flex`).
- Right: Model select (from settings), `■ Stop all`, `⚙` settings, then window controls (minimize, maximize/restore, close).
- The project name and branch pill are **no longer in the top bar**. Show the project in the window title instead: `"{projectName} — Forge"` (`"Forge"` when no project), updated whenever `projectName` changes via `getCurrentWindow().setTitle(...)`. The branch stays in the status bar only.
- When no project is open keep the existing "Open project…" button on the right.

**Menus** (real, not decorative). Build `components/layout/MenuBar.tsx` + `Menu.tsx`: click opens a dropdown (bg `card`, border `line`, rounded, shadow), hover switches between open menus, `Esc`/outside click closes, arrow-key navigation, items show shortcuts right-aligned in `faint`.
- **File:** Open project… · Open settings (`Ctrl+,`) · separator · Quit (calls window close).
- **Edit:** Undo, Redo, Cut, Copy, Paste, Select all (use `document.execCommand` or the focused Monaco editor's `trigger`; disable items when nothing applicable is focused).
- **View:** Agents (`Ctrl+1`), File View (`Ctrl+2`), Architecture & Context (`Ctrl+3`), Settings (`Ctrl+,`), separator, Toggle terminal (``Ctrl+` ``).
- **Agent:** New session…, Stop all, separator, Open audit log folder (reveal `.forge/` via the opener/shell plugin or show the path in the status bar if the plugin is not available).
- **Help:** About Forge (small modal: version, platform, core version), Keyboard shortcuts (modal listing the same shortcuts).
Menu actions call the same store actions the buttons use. No new Tauri commands unless unavoidable.

## A2. Frameless window with custom controls
- `tauri.conf.json`: window `decorations: false`, keep `resizable: true`, `shadow: true`, min size 1000×640.
- `capabilities/default.json`: add `core:window:allow-minimize`, `allow-toggle-maximize`, `allow-close`, `allow-start-dragging`, `allow-start-resize-dragging`, `allow-set-title`, `allow-is-maximized`, `allow-is-decorated`.
- Drag: put `data-tauri-drag-region` on the header's empty areas only (not on menus, select, or buttons). Double-click on a drag region toggles maximize.
- Controls: three 44px-wide buttons at the far right of the header; `–` minimize, `▢`/`❐` maximize/restore (icon follows `onResized`/`isMaximized`), `✕` close (hover red `error`, black text). Hide them below the `sm` breakpoint as in the HTML.
- **Resizing:** undecorated windows need explicit resize handles on Linux. Add `components/layout/ResizeHandles.tsx`: 4px transparent hit areas on all edges and 8px on corners, rendered only when the window is not maximized, calling `getCurrentWindow().startResizeDragging(direction)`; correct cursor per edge.
- **Safety net:** custom controls and handles render **only if `await getCurrentWindow().isDecorated()` is false**. Add an env/config switch `FORGE_NATIVE_FRAME=1` (read in `lib.rs`, creates the window with `decorations(true)`) so the native frame can be used if the frameless window misbehaves on a platform. Document this in the README.
- Verify on Windows (drag, snap to edges, maximize, resize from every edge) and on Ubuntu (see B3). If Ubuntu is poor, default `decorations` to true on Linux only and note it in `INTEGRATION_NOTES.md`.

## A3. File View: three modes (`components/files/*`)
Derive the kind of the active file from `pending`:
- **modified**: file is pending with `kind === "modified"`.
- **new**: pending with `kind === "new"`.
- **deleted**: pending with `kind === "deleted"` (not in the HTML; see below).
- **plain**: not pending.

Behavior (see the HTML for the exact look):
| Mode | Toolbar | View | Banner |
|---|---|---|---|
| modified | `Edit \| Changes` toggle, `+a −d` stats, caption `vs. original` | **Opens in Changes** (DiffPane), user can switch to Edit; the choice is remembered per file | "Agent modified this file. Review the changes, then accept or reject." |
| new | **no toggle**; green `NEW FILE` pill, `+a −0`, caption `every line is an addition` | Editor only. Whole editor has a faint green wash (`rgba(3,218,198,.07)`), every line number is green, plus a 3px green bar on the right edge of the gutter | "Agent created this file. Edit freely, then accept or reject." |
| deleted | no toggle; red `DELETED` pill, `+0 −d`, caption `file will be removed` | Read-only editor showing the original with a faint red wash and red gutter | "Agent deleted this file. Accept to remove it from disk, or reject to keep it." |
| plain | no toggle, no stats; caption `no pending changes` | Editor (read-only in v1 since there is no save command; keep the existing behavior) | none |

Implementation notes:
- Store: replace the single `fileView` with `fileViewByPath: Record<string, "edit" | "changes">`. On `openFile`, default is `"changes"` for modified files and `"edit"` otherwise. `settings.editor.defaultView` applies **only to modified files** (update the Settings label to "Open modified files in"). Keep a `selectFileKind(path)` selector.
- Monaco (`EditorPane.tsx`): for new/deleted use `deltaDecorations` (or `createDecorationsCollection`) with `isWholeLine: true`, `className: "forge-added-line"` / `"forge-removed-line"` and `linesDecorationsClassName` for the gutter bar; define the CSS classes in `index.css` (the only custom CSS allowed besides scrollbars). For modified files in Edit mode keep the existing green gutter on added lines.
- `FileToolbar`, `ReviewBanner`, `FileViewTab` take the kind and render per the table; no toggle is rendered for new/deleted/plain.
- After accept/reject the file becomes plain (tint disappears) without reloading the page.
- Add unit tests (vitest + @testing-library/react, add devDeps) for the kind derivation and toolbar rendering of all four modes.

## A4. Mock behaviors that the design shows
Verify (and fix if missing) in the real UI: new session button creates a session and activates it; Enter sends, Shift+Enter inserts a newline; ``Ctrl+` `` toggles the terminal; clicking the status bar's context item opens the Architecture tab; Settings → "Context files → Open" opens the Architecture tab.

## A5. Visual parity pass
Open `design_reference.html` and the running app side by side (1440×900). Fix differences in colors, spacing, font sizes, tab strips, cards, pills, status bar items, and the settings page. Capture screenshots of: Agents tab with a conflict card, File View (modified, new), Architecture tab, Settings, terminal drawer open. Save them in `docs/screenshots/`.

---

# Part B — Open engineering items (in this order)

## B1. "Stop all" must stop conflict-suspended runs  (trust-critical)
Problem: a runner awaiting `resolve_conflict` is not cancelled by `stop_all`/`stop_session`.
Fix: the runner's wait on the decision channel must `select!` against the cancel signal. On cancel: drop the waiter; resolve the open conflict as **keep** (reject the offending staged file so nothing proceeds, set conflict status `kept`, emit `conflictUpdated`, audit `ConflictResolved` with detail `{decision:"keep", reason:"stopped"}`); set session state `idle`; emit `sessionUpdated`. Also make sure no tool call is mid-flight when cancelling (await or abort it).
Tests: (1) run suspended on a layering violation, call `stop_all`, assert state idle, conflict not open, offending file no longer pending, audit entry present; (2) same for `stop_session`; (3) stopping an idle session is a no-op.

## B2. Shell approval must execute the approved command
Problem: approving resolves the conflict but the command is never run.
Fix: after `approve`, run the command via `TermManager::run_to_completion` (timeout 120 s, output capped) and return exit code and output tail as the tool result; audit `CommandApproved` and the `ToolCall`. `keep` → tool result "user denied this command" (command never runs). `discuss` → run suspends as designed. A command already approved once must not be re-approved when the runner resumes.
Tests: approve runs a harmless cross-platform command (`echo forge`) and the output reaches the transcript tool result; keep does not run it; protected-path approvals still work.

## B3. Ubuntu and offline verification
1. Add `.github/workflows/ci.yml`: matrix `ubuntu-latest` and `windows-latest`; steps: checkout, Rust stable, Node 20, pnpm, Ubuntu deps (`libwebkit2gtk-4.1-dev build-essential libssl-dev libayatana-appindicator3-dev librsvg2-dev patchelf`), cache cargo/pnpm, `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `pnpm install`, `pnpm --filter desktop build:ui`, `pnpm --filter desktop tauri build --bundles deb,appimage` (Ubuntu) / `nsis` (Windows); upload the bundles as artifacts.
2. Run the Ubuntu build artifact on Ubuntu 22.04 or 24.04 (VM or WSL2 with WSLg) and test: the app starts, frameless drag/resize/maximize/close work, Monaco loads with the network disabled, the terminal opens a shell and echoes input, file watcher updates the tree. Record results and fixes in `INTEGRATION_NOTES.md`.
3. If frameless is unreliable on Linux, apply the fallback in A2.

## B4. Real end-to-end run
Follow `06_OPENCODE_INTEGRATION.md` step E with a throwaway project, provider DeepSeek, model `deepseek-flash`, **session budget $1**. Task: "add a GET /health endpoint". Verify: context card first; nothing on disk until Accept; Accept writes exactly the reviewed content; a deliberate layering violation (ask it to call the db from a route) pauses with a conflict card; Stop all works while paused (B1); an approved shell command runs (B2); usage and cost update in the status bar; the audit log verifies (`AuditLog::verify`). Write the result, including real token and cost numbers, in `INTEGRATION_NOTES.md`.

## B5. Deferred minors
- **Gate token mismatch:** `ContextStatus.tokens` and `ContextBundle.tokens` must be computed the same way (both from the `=== name ===` formatted text). Add a test asserting equality.
- **Typed settings in Rust:** make `provider` and `theme` enums (camelCase serde, identical JSON to the TS unions) instead of strings; keep old settings files loading (unknown values fall back to defaults).
- **Terminal scrollback per tab:** keep the last ~200 KB of output per process in `terminalBus` (ring buffer) and replay it into a freshly mounted xterm so reopening the drawer or remounting a tab does not lose history.
- **`acceptFile` needs a cached diff:** keep this rule (you cannot accept a file whose diff you never loaded; it is part of the review guarantee). Improve the UX: opening a pending file loads its diff automatically; the Accept button shows "Loading diff…" and is disabled until it is loaded; if a stale error occurs show "File changed since you opened it — review again" and reload the diff.

---

## Done when
All steps committed; `cargo test --workspace`, clippy `-D warnings`, `tsc`, `vite build`, vitest all pass locally and in CI on both OSes; screenshots in `docs/screenshots/`; `docs/INTEGRATION_NOTES.md` lists what changed, what was verified on which OS, real E2E cost numbers, and anything still open. Report back with the branch name, the commit list, and the exact commands to run the app on Windows and Ubuntu.
