# BATCH 04 — UI foundation: configs, types, bridge, store, layout, explorer

Prerequisite: `00_CONTEXT_AND_TREE.md` pasted first. ALSO paste `design_reference.html` (the approved mockup) after it — match its look, spacing, colors and behavior. All paths below are inside `apps/desktop/`.

---

## Design tokens (use these exact values; define them in `tailwind.config.ts`)

| Token | Value | Use |
|---|---|---|
| `bg` | #121212 | app background |
| `panel` | #1a1a1a | sidebars |
| `panel2` | #181818 | tab strips |
| `card` | #1e1e1e | cards, top bar |
| `line` | #2c2c2c | borders |
| `primary` | #BB86FC | accent, active tab, status bar |
| `secondary` | #03DAC6 | success, additions, running |
| `error` | #CF6679 | errors, deletions |
| `warn` | #FFCA28 | modified, queued, conflicts |
| `info` | #4FC3F7 | file names, types |
| `text` | #e0e0e0 | body text |
| `muted` | #9e9e9e | secondary text |
| `faint` | #757575 | hints |

Fonts: UI `Arial, Helvetica, sans-serif`; code `Consolas, Menlo, monospace`. Base text 13px. Rounded corners 8px for cards, 4px for rows. Dark only.

---

## Config files

### `package.json`
Name `desktop`, private, type module. Scripts: `dev:ui` (`vite`), `build:ui` (`tsc --noEmit && vite build`), `tauri` (`tauri`), `dev` (`tauri dev`), `build` (`tauri build`). Dependencies: react, react-dom, zustand, clsx, `@tauri-apps/api` ^2, `@tauri-apps/plugin-dialog` ^2, `@monaco-editor/react`, `monaco-editor`, `@xterm/xterm`, `@xterm/addon-fit`. Dev: vite, `@vitejs/plugin-react`, typescript, tailwindcss ^3, postcss, autoprefixer, `@tauri-apps/cli` ^2, `@types/react`, `@types/react-dom`.

### `index.html`
Standard Vite entry, `<div id="root">`, title "Forge", dark `color-scheme`, script `/src/main.tsx`.

### `vite.config.ts`
React plugin, `server: { port: 1420, strictPort: true }`, `clearScreen: false`, `build.target: "es2021"`, `manualChunks` that splits `monaco-editor` into its own chunk. Alias `@` → `src`.

### `tsconfig.json`, `tsconfig.node.json`
Strict TS, `jsx: react-jsx`, `moduleResolution: bundler`, path alias `@/*`, `noUnusedLocals: true`. Node config includes `vite.config.ts`, `tailwind.config.ts`.

### `tailwind.config.ts`, `postcss.config.js`
Content `index.html` and `src/**/*.{ts,tsx}`. Extend colors and fonts with the tokens above.

---

## `src/index.css`
Tailwind directives. Base layer: `html, body, #root { height: 100%; }`, body background `bg`, text `text`, Arial 13px. Thin dark scrollbars (8px, thumb #333). Selection color `#bb86fc44`. No other custom CSS.

## `src/main.tsx`
Render `<App />` in `React.StrictMode`, import `index.css`.

---

## `src/types/protocol.ts`
Hand-written TypeScript mirror of section 5 of the shared context: every interface and union from 5.1; command argument types (`ReadFileArgs`, `SendPromptArgs`, `AcceptFileArgs`, … one per command in 5.2); event payload types from 5.3; `ForgeError`; and
```ts
export const EVENT = { snapshot: "forge://snapshot", sessionUpdated: "forge://session_updated", transcriptAppended: "forge://transcript_appended", streamDelta: "forge://stream_delta", pendingChanged: "forge://pending_changed", conflictRaised: "forge://conflict_raised", conflictUpdated: "forge://conflict_updated", processUpdated: "forge://process_updated", terminalOutput: "forge://terminal_output", errorRaised: "forge://error_raised", errorCleared: "forge://error_cleared", usageUpdated: "forge://usage_updated", contextStatusChanged: "forge://context_status_changed", fsChanged: "forge://fs_changed", archUpdated: "forge://arch_updated", gitUpdated: "forge://git_updated" } as const;
```

---

## Bridge (the only place that knows about Tauri)

### `src/bridge/index.ts`
```ts
export interface Bridge {
  getSnapshot(): Promise<Snapshot>;
  pickProjectFolder(): Promise<string | null>;        // native folder dialog
  openProject(path: string): Promise<Snapshot>;
  listDir(path: string): Promise<DirEntry[]>;
  readFile(path: string): Promise<FileContent>;
  createSession(role: Role, name: string): Promise<SessionInfo>;
  sendPrompt(sessionId: string, text: string): Promise<void>;
  stopSession(sessionId: string): Promise<void>;
  stopAll(): Promise<void>;
  getFileDiff(path: string): Promise<FileDiff>;
  updatePendingFile(path: string, content: string): Promise<PendingFile>;
  acceptFile(path: string, contentHash: string): Promise<void>;
  rejectFile(path: string): Promise<void>;
  resolveConflict(conflictId: string, decision: ConflictDecision): Promise<Conflict>;
  readContextFile(name: string): Promise<string>;
  writeContextFile(name: string, content: string): Promise<void>;
  reorderContextFiles(order: string[]): Promise<ContextStatus>;
  getArchGraph(): Promise<ArchGraph>;
  termOpen(label: string, command: string): Promise<ProcessInfo>;
  termInput(processId: string, data: string): Promise<void>;
  termResize(processId: string, cols: number, rows: number): Promise<void>;
  termClose(processId: string): Promise<void>;
  getSettings(): Promise<Settings>;
  saveSettings(s: Settings): Promise<Settings>;
  setApiKey(key: string): Promise<void>;
  on(event: string, handler: (payload: any) => void): Promise<() => void>;   // returns unsubscribe
}
export function getBridge(): Bridge;   // Tauri bridge when window.__TAURI_INTERNALS__ exists, else mock bridge (cached singleton)
```

### `src/bridge/tauri.ts`
Implements `Bridge` with `invoke` from `@tauri-apps/api/core` (command = snake_case of the method name, args object camelCase) and `listen` from `@tauri-apps/api/event`. `pickProjectFolder` uses `open({ directory: true })` from the dialog plugin. Rejections are normalized to a `ForgeError` object (if the rejection is not one, wrap as code `internal`).

### `src/bridge/mockData.ts`
Realistic seed data matching the mockup: project "orders-service", branch main, 3 sessions (Architect running, Backend queued, Tests idle), an Architect transcript (user message, agent plan, `read_file` tool call, context-loaded item with the four files, review requests for `src/api/routes.ts` and `src/api/orders.ts`, a conflict "handlers must not call db directly"), pending files (routes.ts new with the 24-line content from the mockup, orders.ts modified with original and proposed content), file tree entries, the four context file contents, an arch graph (Client? no — layers api, handlers, db plus a planned `tests` node), two errors, two processes, usage 18.4k tokens / $0.21, default Settings.

### `src/bridge/mock.ts`
In-memory `Bridge` for browser-only development (`pnpm ui`). Behavior: `acceptFile` verifies the hash (simple deterministic string hash, hex) and throws `hashMismatch` if different, removes the file from pending, emits `pendingChanged`; `rejectFile` same without writing; `updatePendingFile` recomputes hash and diff (line diff implemented locally); `resolveConflict` updates status and emits `conflictUpdated`; `sendPrompt` appends the user message then simulates an agent reply with `streamDelta` events every 50 ms; `on` is backed by a tiny emitter. Data mutations must be done on cloned objects.

---

## Store (Zustand)

### `src/store/useAppStore.ts`
One store with two groups of state.
**Server mirror (read-only copy of core state):** `projectRoot, projectName, git, sessions, transcripts, pending, conflicts, processes, errors, usage, context, settings, arch`.
**UI state:** `mainTab: "agents"|"files"|"arch"|"settings"`, `activeSessionId`, `openFiles: string[]`, `activeFile: string|null`, `fileView: "edit"|"changes"`, `fileCache: Record<string, FileContent>`, `diffCache: Record<string, FileDiff>`, `drafts: Record<string,string>` (unsaved editor text), `terminalOpen`, `activeTerminalId`, `statusMessage`, `streaming: Record<itemId, string>` (partial agent text), `cursor: {line:number; col:number}` with `setCursor`, `selectedContextFile: string` (default `"AGENTS.md"`) with `setSelectedContextFile`, `dismissedErrors: string[]` with `dismissError(id)` (selectors must filter dismissed errors out), `focusPrompt: number` (a counter) with `requestPromptFocus()` that increments it.
**Actions:** `applySnapshot(s)`, `applyEvent(name, payload)` (a switch over all `EVENT` names that updates the mirror; `streamDelta` appends to `streaming`, `transcriptAppended` clears the matching streaming entry), `setMainTab`, `setActiveSession`, `openFile(path)` (adds tab, loads content with `readFile`, and if the file is pending loads `getFileDiff`; sets `fileView` to `settings.editor.defaultView` for pending files, otherwise "edit"), `closeFile`, `setDraft(path, text)` (debounced 400 ms call to `updatePendingFile` when the file is pending, then refresh diff), `setFileView`, `toggleTerminal(open?)`, `setStatus(msg)`, and thin async wrappers that call the bridge and set `statusMessage`: `sendPrompt`, `createSession`, `acceptFile(path)` (uses `diffCache[path].proposedHash`; on `hashMismatch` reload the diff and set status "File changed since you opened it — review again"), `rejectFile`, `resolveConflict`, `stopAll`, `saveSettings`, `openProject`.
Rule: the UI never marks anything accepted/rejected locally; it waits for `pendingChanged`.

### `src/store/selectors.ts`
`selectPendingCount`, `selectPendingByPath(path)`, `selectActiveSession`, `selectActiveTranscript`, `selectOpenConflict(sessionId)`, `selectErrorCounts` (errors and warnings for the status bar), `selectRunningAgents`, `selectChangedFiles` (pending list as `{path, kind, additions, deletions}`).

### `src/store/subscribe.ts`
```ts
export const terminalBus: { on(processId: string, cb: (data: string) => void): () => void; emit(processId: string, data: string): void };
export async function initBridge(): Promise<() => void>;   // loads snapshot, subscribes to every EVENT, returns cleanup
```
`terminalOutput` events go to `terminalBus` only (never into the store). `streamDelta` events are collected and flushed to the store once per animation frame. Other events call `applyEvent` directly.

---

## Lib

### `src/lib/cn.ts` — `cn(...classes)` using clsx.
### `src/lib/format.ts` — `formatTokens(n)` → `"18.4k"`, `formatCost(n)` → `"$0.21"`, `timeAgo(ts)`, `fileName(path)`, `dirName(path)`.
### `src/lib/language.ts` — `languageFor(path)` → `{ monaco: string, label: string }` for ts/tsx/js/jsx/json/md/rs/toml/py/css/html/yaml, default plaintext.
### `src/lib/monaco.ts`
Configure `@monaco-editor/react` loader to use the bundled `monaco-editor` (no CDN). Import worker constructors with Vite `?worker` for editor, json, css, html, ts. Define theme `forge-dark` (background #121212, line numbers #616161, selection #bb86fc33, keyword #BB86FC, string #C3E88D, number #F78C6C, type #4FC3F7, comment #757575). Export `ensureMonaco(): Promise<void>` that runs once.

---

## UI primitives (`src/components/ui/`)
- `Button.tsx` — props `variant: "primary"|"secondary"|"danger"|"ghost"|"outline"`, `size: "sm"|"md"`, standard button props. Primary = bg primary, black bold text; secondary = bg secondary black; danger = bg error black; outline = border line; ghost = transparent hover white/8%.
- `Pill.tsx` — props `tone: "primary"|"secondary"|"warn"|"error"|"neutral"`; small rounded-full 10px text with tinted background (`color/20`).
- `Card.tsx` — `div` with bg card, border line, rounded-lg; optional `tone` prop colors the border (primary, warn, error, secondary at 40%).
- `Toggle.tsx` — controlled switch 34×18, knob 14px, on = bg primary, `disabled` = 50% opacity, `aria-checked`, keyboard accessible.

---

## Layout (`src/components/layout/`)

### `TopBar.tsx`
Height 40px, bg card, bottom border. Left: `◆ FORGE` (primary, bold), `/ {projectName}` (muted), git branch `Pill` (secondary). Right: "Model:" label with a `select` bound to `settings.models` (changing it calls `saveSettings`), `Stop all` danger button (`stopAll`), gear icon button (`setMainTab("settings")`). If no project is open show an "Open project…" outline button that calls `pickProjectFolder` then `openProject`.

### `LeftSidebar.tsx`
Width 240px, bg panel. Header "EXPLORER". Body `<FileTree />` (scrollable). Footer: `{n} files awaiting review` from `selectPendingCount` (singular/plural).

### `RightSidebar.tsx`
Width 288px, bg panel, scrollable. Renders `<ProcessesPanel />` (from batch 05) and, at the bottom, a footer with `Tokens: {formatTokens} · Cost: {formatCost}`.

### `MainTabs.tsx`
Tab strip (bg card) with `⚡ Agents`, `▤ File View` (with a primary `Pill` showing the pending count when > 0), `◇ Architecture & Context`. Active tab: primary text and 2px primary bottom border. Below it render the active page: `AgentsTab`, `FileViewTab`, `ArchitectureTab`, or `SettingsPage` when `mainTab === "settings"` (no tab highlighted). Inactive pages are unmounted except `FileViewTab`, which stays mounted but hidden so Monaco keeps its state.

### `TerminalDrawer.tsx`
Visible when `terminalOpen`. Height 176px, bg #0d0d0d, header "TERMINAL · {label}" with tabs for open processes, a "+" button (opens a shell via `termOpen("shell","")`) and close ✕. Body is xterm.js with the fit addon: subscribes to `terminalBus.on(processId, term.write)`, sends `termInput` on data, `termResize` on resize via `ResizeObserver`. Dispose everything on unmount.

### `StatusBar.tsx`
The purple ribbon: height 24px, bg primary, black 11px text, items are buttons with horizontal padding 10px and `hover:bg-black/15`. Left: `⎇ {branch}{dirty ? "*" : ""}`, `✕ {errors} ⚠ {warnings}` (click opens terminal drawer), `◇ Context {loaded}/{total}` (click → Architecture tab; warn-colored if not all loaded), `⚡ {n} agents` (click → Agents tab), `{n} to review` bold (click → File View). Center: `statusMessage` (default "Ready"). Right: cursor `Ln x, Col y` (from a `cursor` field the editor writes to the store — add `cursor: {line,col}` and `setCursor` to the store), `Spaces: 2`, `UTF-8`, language label of the active file, current model, `{tokens} tok · {cost}`, and the ⚙ settings button.

---

## Explorer (`src/components/explorer/`)

### `FileTree.tsx`
Loads root entries via `bridge.listDir("")` when `projectRoot` changes and again when a `fsChanged` or `pendingChanged` event happens (debounce 200 ms). Keeps `expanded: Set<string>` and `children: Record<string, DirEntry[]>` in local state; expanding a folder lazy-loads it. Sort: folders first, then name. Pending files that do not exist on disk yet (kind new) must be merged into their parent folder's list so they show up with a `NEW` badge. Empty project state: "Open a project to begin".

### `FileTreeNode.tsx`
Props `{ entry: DirEntry; depth: number }`. Row with chevron (▸/▾) for folders, file icon letters (`TS`, `{}`, `M↓`, `RS`) colored by type (TS info, JSON warn, MD primary), indent 12px per depth, `Pill`: `NEW` (secondary) for pending new files, `M` (warn) for pending modified, `D` (error) for deleted. Active file row highlighted `bg primary/13%`. Click file → `openFile(path)` and `setMainTab("files")`. Click folder → toggle.

---
*End of batch 04. Components imported here but defined in batch 05: `AgentsTab`, `FileViewTab`, `ArchitectureTab`, `SettingsPage`, `ProcessesPanel` (default exports at the paths in the tree).*
