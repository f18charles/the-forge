# BATCH 05 — UI features and app assembly

Prerequisite: `00_CONTEXT_AND_TREE.md` pasted first, then `design_reference.html`, then the **already generated** files from batch 04 that these components import: `src/types/protocol.ts`, `src/store/useAppStore.ts`, `src/store/selectors.ts`, `src/bridge/index.ts`, `src/components/ui/*`, `src/lib/*`. (Paste them so names and signatures match exactly.) All paths are inside `apps/desktop/src/`. Each component is a default export named like its file, uses only Tailwind utility classes and the design tokens (`bg`, `panel`, `card`, `line`, `primary`, `secondary`, `error`, `warn`, `info`, `muted`, `faint`).

**v1 limitation to respect:** the protocol has no "save arbitrary file" command. Therefore the main editor is **editable only for pending (agent-proposed) files**; other files open read-only. Context files are edited in the Architecture tab through `writeContextFile`.

---

## `App.tsx`
Column layout, full height: `TopBar`; middle row = `LeftSidebar` | center column (`MainTabs` flex-1 over `TerminalDrawer`) | `RightSidebar`; `StatusBar`. On mount call `initBridge()` and run the returned cleanup on unmount. Global shortcuts: `Ctrl/Cmd+1/2/3` switch tabs, ``Ctrl+` `` toggles terminal, `Ctrl+,` opens settings. Min width 1000px; no page scroll.

---

## Agents tab (`components/agents/`)

### `AgentsTab.tsx`
Column: `SessionTabs`, `Transcript` (flex-1), `PromptBox`. If there are no sessions show a centered empty state with a "Create Architect session" button.

### `SessionTabs.tsx`
Tab strip (bg panel2). Each tab: colored dot by state (running = secondary, queued = warn, waitingForUser = warn + pulse, error = error, idle = faint) + session name; active tab has primary text and bottom border. Final `＋ New` tab opens an inline popover with a role select (Architect/Backend/Tests/Custom) and name input, then calls `createSession` and activates it.

### `Transcript.tsx`
Scroll container, max content width ~768px. Renders `selectActiveTranscript` items via `TranscriptItemView`, then the in-flight streaming text (from `streaming`) as a partial agent message. Auto-scrolls to bottom on new content unless the user scrolled up more than 80px. Bottom status line: when running show a pulsing secondary dot and `stepLabel`; when `waitingForUser` show a warn dot and "Waiting for your decision…".

### `TranscriptItemView.tsx`
Switch on `item.type`:
- `userMessage` → card with left margin 48px, bg #2a2140, label `YOU` (primary).
- `agentMessage` → card, label = session role in caps (secondary). Render a minimal safe markdown subset **as React elements** (paragraphs, `-`/`1.` lists, inline `code` in mono info color, fenced code blocks in mono on #161616). Never use `dangerouslySetInnerHTML`.
- `toolCall` → compact mono card: `▸ {name} {summary}` and right side `✓ {durationMs}` (secondary), `✕` (error) or a spinner while running.
- `contextLoaded` → `ContextLoadedCard`; `reviewRequest` → `ReviewRequestCard`; `conflictRaised` → `ConflictCard` (look the conflict up by id; render nothing if missing); `error` → card with error border.

### `ContextLoadedCard.tsx`
Props `{ files: string[]; tokens: number }`. Secondary-tinted border, header `CONTEXT LOADED BEFORE CODE (every run)`, numbered pills (`1 ✓ AGENTS.md`), footer `Code access unlocked after context was read · {tokens} tokens`.

### `ReviewRequestCard.tsx`
Props from the item. Primary-tinted border. `＋` (new) or `~` (modified) or `−` (deleted) + path in info mono, `+a −d` counts, a pill: `awaiting review` (primary) if the path is in `pending`, else `resolved` (neutral). Button `Review →` calls `openFile(path)` then `setMainTab("files")`.

### `ConflictCard.tsx`
Props `{ conflictId }`. Warn border. Title `⚠ Architecture conflict · agent paused` (when status open). Shows `ruleSource` and `rule`, the `description`, `evidence` as mono lines, a boxed section `AGENT'S RECOMMENDED FLOW` with the numbered `proposedFlow` and the `reasoning` in muted text. Buttons while open: **Approve** (primary) → `resolveConflict(id, "approve")` then open the Architecture tab with `ARCHITECTURE.md` selected so the user can record the decision; **Keep architecture** (outline, secondary) → `"keep"`; **Discuss** (outline) → `"discuss"` and focus the prompt box. After resolution show `✓ Decision recorded: {approved|kept|discussing}` and disable buttons. Buttons are disabled while the request is in flight.

### `PromptBox.tsx`
Card with a textarea (2 rows, grows to 8). Enter sends, Shift+Enter newline. Footer chips `@ file`, `/ command`, `Plan mode` (visual only, `title="coming soon"`) and the right-aligned primary **Send ↵** button. While the active session is `running` the button becomes a danger **Stop** (`stopSession`). Disabled when no session. Exposes focus via a store flag `focusPrompt` (add if missing).

---

## File view (`components/files/`)

### `FileViewTab.tsx`
Column: `OpenFileTabs`, `ReviewBanner` (if the active file is pending), `FileToolbar`, then `EditorPane` or `DiffPane` depending on `fileView`. Empty state "Select a file from the explorer". Must stay mounted when hidden (parent controls visibility).

### `OpenFileTabs.tsx`
Tab per `openFiles`: file name, a primary `●` if pending, close ✕ (stops propagation). Active tab primary underline. Horizontal scroll.

### `FileToolbar.tsx`
Left: segmented control **Edit | Changes** (Changes enabled only if the file is pending; otherwise disabled with tooltip "No pending changes"). Then `+{additions}` (secondary) `−{deletions}` (error) from the diff and the muted text `vs. original`. Right: language label in mono faint.

### `ReviewBanner.tsx`
Primary-tinted strip. Text: `Agent created this file. Edit freely, then accept or reject.` for new, `Agent modified this file. Review the changes, then accept or reject.` for modified, `Agent deleted this file.` for deleted. If `mentionedInSummary` is false add a warn pill `Not mentioned in agent's summary`. Buttons: **✓ Accept** (secondary) and **✕ Reject** (outline error). Accept first flushes any pending draft save, then calls `acceptFile(path)`. If status is `stale` replace the buttons with a warn message `File changed since you opened it` and a **Reload diff** button. Per-file only — there is no "accept all".

### `EditorPane.tsx`
`@monaco-editor/react` `Editor` with theme `forge-dark` (call `ensureMonaco()` first), language from `languageFor`, value = `drafts[path] ?? fileCache[path].content`, `readOnly` unless the file is pending, options: minimap off, font from `settings.editor`, `wordWrap` from settings, `scrollBeyondLastLine: false`, `automaticLayout: true`, `renderLineHighlight: "line"`. `onChange` → `setDraft`. Decorations: for each `add` line in the diff mark the line number gutter / left border in secondary; for pending files only. On cursor change call `setCursor({line,col})`. Dispose models of closed files.

### `DiffPane.tsx`
Monaco `DiffEditor` in inline mode (`renderSideBySide: false`), read-only, original = `diff.original`, modified = `drafts[path] ?? diff.proposed`, same theme/options. If there are no changes show `No changes from the original.` Top-left small legend: green = added, red = removed.

---

## Architecture & Context tab (`components/architecture/`)

### `ArchitectureTab.tsx`
Column: `RunOrderStrip`; below a row: `ContextFileList` (w-56) | right column with `ArchitectureDiagram` above `ContextFileEditor`.

### `RunOrderStrip.tsx`
`Run order:` then pills `1 AGENTS.md → 2 skills.md → 3 ARCHITECTURE.md → 4 conventions.md → code` from `context.files` (primary tint; a missing file's pill is error-tinted), a mode pill (`hard gate` / `warn only`), and right-aligned muted `Enforced on every agent run`.

### `ContextFileList.tsx`
Header `PROJECT CONTEXT`. One row per context file: order number, mono name, dot (secondary = loaded, error = missing), and ▲ ▼ buttons that call `reorderContextFiles` with the new order. Click selects (`selectedContextFile` in the store). Disabled-looking `＋ Add context file` is NOT shown in v1.

### `ContextFileEditor.tsx`
Header with the file name and a status text (`Saved`, `Saving…`, `Error`). Body: Monaco editor (markdown) loaded via `readContextFile(name)`; edits saved with `writeContextFile` debounced 600 ms; reload when the selected file changes. Missing file => empty editor with a hint that saving creates it.

### `ArchitectureDiagram.tsx`
Pure React SVG (no libraries) from `arch`. Layout: compute each node's layer index as the longest path length from nodes without incoming edges (guard against cycles by capping iterations); lay out left-to-right, nodes 130×50, 70px horizontal gap, 24px vertical gap, centered per column. Node border: `secondary` = new, `warn` = modified, dashed `faint` = planned, `#444` = unchanged; label centered, status caption (`NEW`, `MODIFIED`, `PLANNED`) in the status color, 10px. Edges: straight or cubic lines with arrowheads (marker). Header `LIVE ARCHITECTURE` and a legend. `viewBox` computed from content, `width="100%"`, horizontally scrollable if wide. Empty state: "No architecture rules yet. Add .forge/rules.toml".

---

## Settings (`components/settings/`)

### `SettingRow.tsx`
Props `{ label, hint?, children }`: flex row, space-between, py-3, bottom border `line`, label (13px) with optional hint (11px faint) under it.

### `SettingsPage.tsx`
Header `⚙ Settings` with `✕ Close` (back to the Agents tab). Centered column max-w-2xl, sections with uppercase primary 11px headings, in this order:
- **MODELS:** provider select (deepseek / anthropic / openai / ollama; changing it sets the default `baseUrl`: `https://api.deepseek.com`, `https://api.anthropic.com`, `https://api.openai.com/v1`, `http://localhost:11434/v1`), base URL input, API key password input with a **Save key** button (calls `setApiKey`, then clears the field; show `Key stored in the OS keychain` when `apiKeySet`), architect model and builder model inputs with a `datalist` of suggestions (`deepseek-pro`, `deepseek-flash`), session budget (USD number).
- **CONTEXT AND RULES:** gate mode select (`Hard gate (recommended)` / `Warn only`), `Re-read context every run` toggle, `Context files` row with an `Open →` link to the Architecture tab.
- **REVIEW AND SAFETY:** `Per-file review` toggle (checked, disabled, hint "Always on"), `Ask me on architecture conflicts` toggle (checked, disabled, hint "Always on"), `Approve shell commands` toggle, `Protected paths` textarea (one per line).
- **EDITOR:** font size number, word wrap toggle, `Open agent files in` select (Changes / Edit).
- **APPEARANCE:** theme select (only `Material dark`), interface font text `Arial` (read-only).
- Footer: `Forge 0.1.0 · Windows and Ubuntu`.
Changes update a local draft copy and auto-save with `saveSettings` after 500 ms of inactivity (show a small `Saved` text). Locked toggles cannot be changed.

---

## Right sidebar content (`components/processes/`)

### `ProcessesPanel.tsx`
Sections in order: **ERRORS ({n})** (only when there are visible errors; heading in error color) with `ErrorCard`s; **ONGOING PROCESSES** with one card per session (dot + name, state text, progress bar of `progress`, `stepLabel`) followed by cards for each terminal process (`▶ {command}` mono, right-aligned `:{port}` secondary or `{n} error(s)` in error color, click opens the terminal drawer with that process active); **CHANGES** with `ChangesList`.

### `ErrorCard.tsx`
Props `{ error: ErrorItem }`. Error-tinted border. Title: `Agent error · {session name}` for source agent, `Terminal · {process label}` for terminal, `Core error` otherwise; detail text 11px; an action link — agent: `Open session →` (activate that session, switch to Agents tab); terminal: `Open terminal →` (open the drawer with that process). Small ✕ hides it locally (`dismissError` in the store).

### `ChangesList.tsx`
Mono 12px rows from `selectChangedFiles`: kind letter colored (`A` secondary, `M` warn, `D` error), path, `+n −n`. Click opens the file in File View. Empty: `No pending changes`.

---
*End of batch 05. After all batches are in place, hand `06_OPENCODE_INTEGRATION.md` to opencode.*
