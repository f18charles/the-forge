# FORGE — Handoff context (paste this as the first message in a new Claude chat)

> Instructions for the new Claude: you are continuing a long conversation from another account. Everything you need is below. Read it fully, then reply in two or three sentences confirming where we are and asking the user which open decision (section 9) they want to resolve first. Do not re-explain this document back to the user.

---

## 1. The user and how to work with them

- Building **Forge**: a cross-platform desktop IDE and AI-agent harness for software architects/engineers (**Windows and Ubuntu**). Works on Windows (repo at `D:\FCO\Coding\the-forge`).
- Workflow they chose to save money: **Claude writes specs → DeepSeek chat (free) generates code in batches → opencode integrates, fixes and tests** (opencode runs on DeepSeek API). Claude tokens are scarce, so prefer compact answers, files over long chat, and prompts they can hand to opencode.
- Style: design/UX/workflow first, then build. Wants things kept simple, **Material dark theme, Arial font**. Likes concrete, verified answers (earlier turns searched the web for pricing and API facts). When they ask a short question ("how many files?") answer only that.
- Never claim something works without checking; in past turns Claude inspected the uploaded zips, compiled Rust and type-checked the UI in the sandbox to verify.
- Tone: friendly, direct, admits mistakes (several bugs came from Claude's own specs).

## 2. Product concept (the point of Forge)

An "agent harness" like opencode, but built around **trust and architecture**:
1. **Context gate:** before any code access, every agent run must read the project's context files in a user-defined order (`AGENTS.md`, `skills.md`, `ARCHITECTURE.md`, `conventions.md`). Enforced by the engine (a `ContextToken` that only the gate can create; tools can only be built from it).
2. **Overlay staging:** agents never write to disk. Edits are staged in memory.
3. **Per-file review:** the user accepts or rejects **each changed file** (no accept-all); `Overlay::accept` is the only function that writes agent content, and it requires the content hash the user reviewed.
4. **Architecture conflicts ask the user:** if a change violates `.forge/rules.toml` (layer rules, checked with tree-sitter import graph) or the agent calls `raise_conflict`, the run pauses and shows a card with the agent's recommended flow; user chooses Approve / Keep / Discuss. "I will not follow anything blindly until I fully trust this system."
5. Tamper-evident **audit log** (hash chain); API key in OS keychain.

## 3. Technology decisions (final unless section 9 changes them)

- **Tauri 2** shell (Rust core runs in-process, no sidecar). Chosen over Electron for footprint/Rust fit; risk: WebKitGTK on Ubuntu (needs verification). Electron is the fallback.
- **Rust workspace** crates: `forge-protocol`, `forge-overlay`, `forge-audit`, `forge-context`, `forge-index`, `forge-term`, `forge-agents`, `forge-core`, and `apps/desktop/src-tauri` (`forge-desktop`).
- **UI:** TypeScript strict, React 18, Vite, Tailwind 3, Zustand, `@monaco-editor/react` (bundled locally), xterm.js. UI never writes files or decides review state; it sends commands and renders snapshots/events.
- Protocol: 24 commands (UI→core) and 16 events (core→UI) defined identically in Rust, `types/protocol.ts`, `docs/PROTOCOL.md`.
- LLM providers: OpenAI-compatible (DeepSeek/OpenAI/Ollama) and Anthropic. Default DeepSeek.

## 4. UI design (approved, v2)

Layout: custom frameless top bar with menu bar (File/Edit/View/Agent/Help) + min/max/close; left explorer; main area with **3 tabs: Agents, File View, Architecture & Context**; right sidebar (errors, processes, changes, token/cost); bottom terminal drawer; **purple status bar** (branch, errors/warnings, context n/4, agents running, files to review, cursor, language, model, tokens/cost, settings). Settings is a full page. Project name shows in the window title (not the top bar).

File View has **four modes:** *modified* (Edit | Changes toggle, opens in Changes), *new* (no toggle, "NEW FILE" tag, green tint + green gutter), *deleted* (red, read-only), *plain* (no toggle, "no pending changes").

Design reference file: `design_reference.html` / `Forge.html` in the repo (Tailwind + vanilla JS mock). Published previews (may not open from another account): v1 `https://claude.ai/artifact/AvirkSaKWuY8pd2BHbZ3Jw`, v2 `https://claude.ai/artifact/TtL4DUYP3k9x7BzPbQh1ez`.

## 5. Spec files Claude produced (in repo `forge-specs/`)

| File | Purpose |
|---|---|
| `00_CONTEXT_AND_TREE.md` | Shared context, directory tree, **protocol (source of truth)**, trust rules |
| `01`–`05_BATCH_*.md` | Five batches for DeepSeek chat (foundations; rules engine; agents+core+Tauri shell; UI foundation; UI features) |
| `06_OPENCODE_INTEGRATION.md` | First integration prompt (done) |
| `07_OPENCODE_DESIGN_V2_AND_FIXES.md` | Design v2 + stop-all, shell approval, CI, e2e (done and merged) |
| `08_FEATURE_LANDSCAPE_AND_ROADMAP.md` | IDE vs agent-harness feature lists, VS Code and opencode case studies, gap table, roadmap, A/B/C decision |
| `09_OPENCODE_API_FIX.md` | **Urgent** provider-layer fix prompt (not yet given to opencode as far as I know) |
| `forge-fixes/` | 5 drop-in files Claude wrote earlier (audit Cargo.toml, gate.rs, tests/gate.rs, StatusBar, TerminalDrawer) — already applied |

## 6. Where the code stands (from the latest zip, `the-forge_1.zip`)

- Branch `integration/forge-build` merged to main via PR #1 (opencode did all 07 steps: menus, frameless window, four file modes, stop-all cancels suspended runs, shell approval executes, typed settings, token-count fix, terminal scrollback, accept disabled until diff loaded, CI with Node 24).
- Verified by opencode at the time: `cargo test --workspace` green (24 targets), clippy clean, `tsc` + vite build pass, Windows NSIS bundle built. **Not verified:** Ubuntu build/run, offline Monaco, real-key e2e.
- The user ran it: "It works", then reported the problems in section 7.

## 7. Verified defects (Claude inspected the code)

**API/provider (why DeepSeek fails)**
1. Default Architect model `deepseek-pro` is invalid. Valid DeepSeek IDs: **`deepseek-flash`** and **`deepseek-v4-pro`** (legacy `deepseek-chat`/`deepseek-reasoner` retired). Wrong ID also in price table (`budget.rs`), TopBar, SettingsPage datalist, store defaults, mock data.
2. `openai_compat.rs` serializes internal `ChatMessage` directly: wrong format for tool calls/results (needs `{id,type:"function",function:{name,arguments:string}}`, `{role:"tool",tool_call_id,content}`, no empty `tool_calls`). Requests after the first tool call are malformed.
3. DeepSeek thinking mode is on by default; with tools, `reasoning_content` must be returned on later requests or the API gives 400. Not parsed, not stored, not sent back.
4. No timeouts/retries/backoff, fragile SSE parsing (only `\n`, one pending tool call flushed), no usage fallback.
5. Provider list is a closed enum of 4; no model list, no connection test, errors not actionable in UI.

**IDE feel**
6. "Webby": no `overscroll-behavior` CSS → page rubber-bands.
7. No file create/delete/rename/save commands; no context menus; editor read-only except pending agent files.
8. File icons are three text labels; only one hard-coded dark theme.
9. Terminal: only `powershell.exe` or `/bin/bash`; no detection of Git Bash, pwsh, cmd, WSL, zsh.
10. Only six hard-coded shortcuts; no command registry/palette/VS Code keybindings.

## 8. What the user wants added (explicit requests)

- Connect to **almost every AI API** (provider registry, custom OpenAI-compatible endpoints, model list, connection test).
- **IDE-like**: add/delete/rename files, context menus, Material Icon Theme style file icons, **VS Code Synthwave '84** color theme (neon glow), **VS Code keybindings**, custom dropdown/context menus like real IDEs, **use the device's terminals** (PowerShell, Git Bash, etc.).
- Understand the feature landscape (done in `08`): IDE features, agent-harness features, case studies VS Code and opencode.
- Key insight from case studies: VS Code = command registry + contribution points + themes as data + LSP/DAP; opencode = client/server, provider registry (Models.dev, 200+), markdown-defined agents/commands/skills, permission rules, nested `AGENTS.md`, MCP, plugins, LSP. Forge's edge is **trust** (gate, overlay, per-file review, conflict asking, audit).

## 9. Open decisions and next actions

**Pending decision (asked, unanswered):** where does the IDE layer come from?
- **A.** Keep custom Tauri+Monaco app and build IDE features one by one (full layout control, slowest).
- **B.** Custom app on **`monaco-vscode-api`** (CodinGame): real VS Code theme service, TextMate grammars, keybindings service, extensions/VSIX, quick access → imports Synthwave '84 and Material Icon Theme as-is; hard integration, needs ~1–2 week spike.
- **C.** Forge as a **VS Code extension** (or Code-OSS fork) with the Rust core behind it: Agents webview, "Pending review" tree + native diff editor for per-file review, status bar items, terminals/keybindings/themes/icons for free, plus macOS; layout becomes VS Code's, not the 3-tab design.
- **Claude's recommendation:** a one-week **spike of C** to prove the trust model, reuse the Rust core, and revisit A/B or a fork later.

**Regardless of the choice, do now:**
1. Give `09_OPENCODE_API_FIX.md` to opencode (provider layer + overscroll quick fixes) on a branch `fix/provider-layer`.
2. Ubuntu verification (build, frameless window, Monaco offline, terminal) and a real-key e2e run with `deepseek-flash` and a $1 budget.
3. Then Phase 1 of the roadmap in `08` (command registry, file operations, keybindings, terminal profiles, theme + icon importers, search, source control basics), adjusted to the chosen path.

## 10. Reference facts

- DeepSeek pricing (Oct 2026 sources, peak rates, off-peak is half): Flash $0.30 in / $1.20 out per M tokens, cache-hit input $0.006; V4 Pro $1.32 / $3.96, cache-hit $0.044. Prices have changed several times; re-check https://api-docs.deepseek.com before relying on them. Rough estimate for a whole project built via an agent: ~$35 (Flash) to ~$135 (Pro).
- Synthwave '84 and Material Icon Theme are open-source (believed MIT; confirm in their repos before bundling). The Synthwave glow is injected CSS in VS Code; in an app you control, use text-shadow on token classes.
- Useful sandbox tricks (if the new Claude has a code sandbox): Rust can be installed via micromamba from `conda.anaconda.org` (conda-forge `rust`) when rustup is blocked; `jsdom` via npm for smoke-testing HTML; unzip uploads to scratch and run `cargo check/test` and `tsc --noEmit` to verify claims.

## 11. Files to re-upload to the new chat

1. The latest repo zip (or at least `forge-specs/`, `docs/PROTOCOL.md`, `crates/forge-agents/src/providers/*`, `crates/forge-protocol/src/types.rs`, `apps/desktop/src/types/protocol.ts`, `apps/desktop/src/components/**`).
2. `design_reference.html`.
3. This handoff file.
