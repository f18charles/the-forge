# 08 — Feature landscape, case studies and roadmap

Purpose: list what an IDE and an agent harness are made of, study VS Code and opencode, measure Forge against them, and turn the gap into an ordered plan. Status key: ✅ have · 🟡 partial · ❌ missing · ★ Forge's differentiators.

Forge status was checked against the code in `the-forge_1.zip` (branch merged from `integration/forge-build`).

---

## 1. IDE features (what "IDE-esque" means)

### 1.1 Workspace and files
| Feature | Forge |
|---|---|
| File explorer tree with lazy loading | ✅ |
| Create file / folder, rename, delete (to trash), duplicate, move (drag and drop) | ❌ |
| Reveal in OS file manager, copy path, copy relative path | ❌ |
| Explorer context menu (right-click) and inline action buttons | ❌ |
| File icon theme by file type and folder name (Material Icon Theme style) | 🟡 three text labels (TS, {}, M↓) |
| Git decorations in the tree (modified, untracked, ignored colors) | 🟡 only agent-pending badges |
| Multi-root workspaces, recent projects list, "open folder" | 🟡 open folder only |
| File watcher keeps tree in sync with disk | ✅ |

### 1.2 Editor
| Feature | Forge |
|---|---|
| Syntax highlighting, bracket matching, folding, minimap, multi-cursor | ✅ via Monaco (minimap off) |
| Save (Ctrl+S), dirty indicator, auto-save, unsaved-changes prompt, reload on external change | ❌ (only pending agent files are editable) |
| Tabs: preview tab, pin, close others, reorder, split editors / groups | 🟡 basic tabs, no split |
| Find/replace in file | ✅ Monaco built-in |
| Find in files (Ctrl+Shift+F) with regex, include/exclude globs | ❌ (agent has a search tool, user has no UI) |
| Quick open file (Ctrl+P), go to symbol (Ctrl+Shift+O), go to line (Ctrl+G) | ❌ |
| Breadcrumbs, outline view | ❌ |
| Language intelligence (completion, hover, go-to-definition, rename, diagnostics) via LSP | 🟡 only Monaco's built-in TS/JS/JSON/CSS/HTML |
| Formatters, format on save, snippets, Emmet | ❌ |
| Diff editor (side-by-side and inline) | ✅ for pending files |

### 1.3 Shell and tooling
| Feature | Forge |
|---|---|
| Integrated terminal, multiple tabs, split, kill, rename | 🟡 tabs yes, split no |
| **Terminal profiles**: detect installed shells (Windows PowerShell, PowerShell 7, cmd, Git Bash, WSL distros; bash/zsh/fish on Linux/macOS), default profile, profile picker | ❌ (hard-coded powershell.exe or bash) |
| Tasks (build/test/run) and run configurations | ❌ |
| Debugger (breakpoints, call stack, watch) via Debug Adapter Protocol | ❌ |
| Problems panel (errors/warnings from LSP and tasks), Output panel | ❌ |
| Source control view: status, stage, commit, branches, diff, blame, history | 🟡 branch + dirty only |
| Test explorer | ❌ |

### 1.4 Customization and ergonomics
| Feature | Forge |
|---|---|
| Command palette (Ctrl+Shift+P), every action is a command | ❌ |
| **Keybindings**: VS Code default keymap, user `keybindings.json`, chords (Ctrl+K Ctrl+S), `when` contexts, keymap editor | 🟡 six hard-coded shortcuts |
| Settings: user vs workspace layers, JSON + UI, search | 🟡 UI only, one layer |
| **Color themes** (VS Code theme JSON: workbench colors + TextMate token colors + semantic tokens) | 🟡 one hard-coded dark theme |
| Icon themes, product icon themes | ❌ |
| Custom context menus and menu bar contributed by commands | 🟡 menu bar yes, context menus none |
| Status bar with clickable items, notifications/toasts, progress | 🟡 status bar yes, no toasts |
| Window management: menus, title bar, zoom, full screen, zen mode, layout toggles | 🟡 |
| Extensions marketplace, extension API | ❌ |
| Workspace trust, remote development (SSH, WSL, containers) | ❌ |

---

## 2. Agent harness features

### 2.1 Core loop
| Feature | Forge |
|---|---|
| Streaming chat with tool calls, multi-step loop, stop/cancel | ✅ |
| **Provider-agnostic**: many providers, model picker per session, custom endpoints, model list fetch, capability flags (tools, vision, reasoning, context size) | 🟡 4 hard-coded providers, bugs (see 09) |
| Reasoning/"thinking" models handled correctly (reasoning content kept, shown, billed) | ❌ |
| Connection test, clear error messages, retries, rate-limit handling, timeouts | ❌ |
| Context window management: compaction/summarization, token counting | ❌ |
| Cost and token tracking | ✅ |

### 2.2 Agent customization
| Feature | Forge |
|---|---|
| Project instructions (`AGENTS.md`), global + nested per-folder instructions | 🟡 ★ context gate with ordered files; no nested loading |
| Named agents with own prompt/model/tool permissions (markdown-defined), primary vs subagent | 🟡 fixed roles |
| Plan mode (read-only) vs build mode | ❌ |
| Skills (reusable instruction folders), slash commands, custom commands | ❌ (chips are visual only) |
| MCP servers (local and remote) | ❌ |
| Plugins/hooks (react to events, add tools) | ❌ |
| Web fetch / web search tool | ❌ |
| LSP diagnostics fed back to the agent after edits, formatters | ❌ |

### 2.3 Safety and control
| Feature | Forge |
|---|---|
| Permission rules (allow / ask / deny per tool and pattern), policies | 🟡 shell approval + protected paths |
| ★ Context gate enforced by the engine | ✅ |
| ★ Overlay staging; nothing touches disk before review | ✅ |
| ★ Per-file review with hash check; no accept-all | ✅ |
| ★ Architecture rules checked mechanically; agent pauses and asks | ✅ |
| ★ Tamper-evident audit log | ✅ (no viewer UI yet) |
| Undo / snapshots / checkpoints | 🟡 (review replaces most need; no undo after accept) |
| Sandboxing of commands | ❌ |

### 2.4 Workflow and reach
| Feature | Forge |
|---|---|
| Multiple parallel sessions | ✅ |
| Subagents / delegation between agents | ❌ |
| Session management: rename, delete, fork, export, share link | ❌ |
| Headless server / SDK / CLI client | ❌ (core is separable; not exposed) |
| Config layering (global, project, inline) and managed policies | 🟡 |
| Desktop + terminal + web clients | 🟡 desktop only |

---

## 3. Case study A — Visual Studio Code

**Architecture.** Electron app with several processes: a renderer that hosts the *workbench* (layout, views, menus), a main process, an isolated **extension host** (Node) so a slow extension cannot freeze the UI, plus helper processes for terminals (pty host) and file watching. The editor is **Monaco**, which is only one component of the workbench.

**What makes it an IDE (not Monaco):**
1. **Everything is a command**, and menus, keybindings, command palette and context menus are *contributions* that point at command IDs. Adding a feature = register a command, then contribute where it appears.
2. **Contribution points**: extensions declare commands, keybindings, menus, views, languages, grammars, themes, icon themes, snippets, debuggers, tasks, settings. The core stays small.
3. **Protocols instead of per-language code**: Language Server Protocol (language features) and Debug Adapter Protocol (debugging) let one client support every language.
4. **Layered settings** (default → user → workspace → folder) in JSON with schemas, same for keybindings (`keybindings.json` entries are `{ key, command, when }`, with `when` context expressions).
5. **Themes are data**: a theme JSON maps workbench colors, TextMate scope colors and semantic token colors; icon themes map file names/extensions/language IDs to SVG icons.
6. **Marketplace and trust model**: extensions plus Workspace Trust. Microsoft's Marketplace is licensed for Microsoft products; forks use Open VSX.
7. VS Code itself now includes **agent features** (agent mode, MCP, custom instructions including `AGENTS.md`), which shows the two categories converging.

**Lessons for Forge:** build a **command registry** first; make menus, shortcuts, palette and context menus read from it; make themes and icon themes *data you import* rather than code you write.

## 4. Case study B — opencode

**Architecture.** A **client/server** design: a server holds sessions, tools and providers, and several clients talk to it — terminal UI, desktop app, web UI, mobile app, and an SDK. This is the same split Forge has (Rust core + UI).

**Notable features** (from its docs and site):
- **Any model**: 200+ providers through the Models.dev registry, including local models; credentials via a connect/auth flow.
- **Multi-session**: several agents in parallel on one project.
- **Agents**: built-in `build` (default), `plan` (no edits), `general` (subagent); custom agents defined as markdown files in `.opencode/agents/` with their own model, prompt, mode and permissions.
- **Permissions**: rules with action/resource/effect (allow, ask, deny) and managed **policies** that can hard-deny providers, tools or MCP servers.
- **Instructions**: `AGENTS.md` at global, project and nested folder levels; nested files load as the agent explores.
- **Extensibility**: MCP servers (local/remote), plugins that hook events, skills, custom tools, custom commands, LSP and formatters, themes and keybinds in config.
- **Config layering**: remote defaults → global → custom path → project `opencode.json` → `.opencode/` directories → inline env config.
- **Server mode** (`serve`, `web`), snapshots/undo, web search.

**Lessons for Forge:** (1) markdown/JSON-defined agents, commands and skills in the project folder; (2) permission rules instead of one-off flags; (3) a provider *registry* (data), not an enum (code); (4) expose the core as a server so a CLI or web client can reuse it.

**Where Forge is deliberately different:** opencode optimizes for speed and breadth (agents act, you review afterwards via git). Forge optimizes for **trust**: the engine blocks code access until context is read, stages everything, forces per-file review and asks on architecture conflicts. Keep that; it is the product.

---

## 5. Gap summary (what the "skin on a frame" feeling comes from)

Forge built the **unique core** (gate, overlay, review, conflicts, audit) and a **UI shell**, but not the **IDE substrate** (command registry, file operations, save, search, keybinding system, theming system, terminal profiles) nor the **harness breadth** (provider registry, MCP, custom agents, permissions, compaction). Ten of the thirty-plus "table stakes" rows above are missing, which is why it feels like a viewer rather than an IDE.

---

## 6. The strategic choice: where does the IDE layer come from?

Almost everything you asked for (file operations, Material icons, Synthwave '84, VS Code keybindings, terminal profiles, context menus, command palette) **already exists in VS Code**. Writing it again on bare Monaco is the largest cost in the project. Three ways forward:

| Path | What it is | Gets you for free | Costs / risks |
|---|---|---|---|
| **A. Keep custom app, build the IDE layer** | Tauri + React + Monaco, add features one by one (this doc's roadmap) | Full control of layout and the frameless look | Months of work to reach VS Code basics; keybinding/theme/icon systems must be written |
| **B. Custom app on `monaco-vscode-api`** | Keep Tauri + Rust core; replace bare Monaco with the CodinGame `monaco-vscode-api` services (VS Code theme service, TextMate grammars, keybindings service, extension support incl. VSIX, quick-access, file service) so real VS Code themes/icon themes/keymaps load | Imports Synthwave '84 and Material Icon Theme *as-is*, real keybinding service, language grammars | Heavy, advanced integration; some services are exclusive of each other; needs a 1–2 week spike to prove it |
| **C. VS Code extension (or Code-OSS fork) + Rust core** | Forge becomes: Agents webview panel, a "Pending review" tree view, VS Code's own diff editor for review, status bar items, terminals and commands from VS Code; Rust core as a sidecar | **Everything** in section 1 immediately, plus macOS, Marketplace/Open VSX | Layout is VS Code's (secondary side bar + editor-area webview rather than your 3-tab design); a fork gives layout control but adds merge maintenance |

**Recommendation:** run a **time-boxed spike for C (extension) first** (about one week): gate → overlay → per-file review → conflict card, all inside VS Code using the existing Rust core. If it proves the trust model with real use, you have a shippable product that is "IDE-esque" by construction; the custom 3-tab UI can follow later as a fork (C+) or via path B if you still want it. Path A alone is the slowest way to the feature list you wrote. Whatever you choose, **the Rust core is reused**: gate, overlay, index, audit, terminal, agents.

Both Synthwave '84 and Material Icon Theme are open-source themes (MIT as far as I know; confirm in their repositories before bundling). Synthwave's neon glow is done in VS Code with injected CSS; in an app you control it is a text-shadow on token classes.

---

## 7. Roadmap (works for A, B or C; tasks marked ⚙ are core/Rust)

**Phase 0 — make what exists work (days)**
1. Fix the provider layer and model IDs (`09_OPENCODE_API_FIX.md`).
2. Overscroll/"webby" fixes, error surfacing.

**Phase 1 — IDE substrate**
1. Command registry + command palette + context menus (everything routed through commands).
2. ⚙ File operations: `createFile`, `createDir`, `renameEntry`, `deleteEntry` (to OS trash), `saveFile`; dirty state, Ctrl+S, auto-save option, external-change handling. Operations by the *user* write directly; operations by *agents* still go through the overlay.
3. Keybinding system: VS Code default keymap as data, `keybindings.json` user overrides, chords, `when` contexts, keymap viewer.
4. Terminal profiles: detect PowerShell, pwsh, cmd, Git Bash (`Git\bin\bash.exe` or `usr\bin`), WSL distros, bash/zsh/fish from `/etc/shells`; default profile setting; profile dropdown in the terminal header; `terminal.integrated.profiles`-style config.
5. Theme importer: read VS Code theme JSON (colors + `tokenColors`) → UI tokens, Monaco theme, xterm theme. Bundle Synthwave '84 (with glow option).
6. Icon theme importer: read Material Icon Theme manifest (file name / extension / language / folder mappings) and render its SVGs in explorer and tabs.
7. ⚙ Search in files (ripgrep-style over the `ignore` crate), quick open, go to line/symbol.
8. Source control basics: changed-files list, stage/unstage, commit, diff.

**Phase 2 — harness breadth**
1. Provider registry (data-driven, `models.dev`-style metadata, custom OpenAI-compatible endpoints, model list refresh).
2. Permission rules (allow/ask/deny with patterns), policies.
3. Custom agents/commands/skills as markdown under `.forge/` (mirror opencode's `.opencode/`), plan vs build mode.
4. MCP client (stdio + HTTP).
5. LSP client so agents see diagnostics after edits; formatter hook.
6. Context compaction; session fork/export; nested `AGENTS.md`.
7. ⚙ Expose the core as a local server (HTTP/WebSocket) so a CLI/web client can attach.

**Phase 3 — differentiators polished**
Audit log viewer, architecture rules editor, conflict history, review analytics, checkpoint/undo after accept.

---

## 8. Sources
- opencode site and docs: opencode.ai (features list), opencode.ai/docs/config (config layers, agents, permissions, MCP), devhints.io/opencode (agents, instructions, commands).
- DeepSeek API docs: api-docs.deepseek.com (model IDs, thinking mode and tool calls).
- `monaco-vscode-api`: github.com/CodinGame/monaco-vscode-api (service overrides for themes, keybindings, extensions, files).
- VS Code architecture and extension API: code.visualstudio.com/api (contribution points, commands, themes, LSP/DAP).
