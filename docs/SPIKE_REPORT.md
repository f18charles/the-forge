# Spike report — VS Code workbench inside Tauri (spec 10)

Branch `spike/workbench`. Throwaway code; this report is the product.
Environment used for this pass: Windows, agent session, no interactive desktop,
no Ubuntu desktop. Numbers that need a real launch are marked **not measured**;
that is why the decision is conditional.

## Pinned versions

All `@codingame/*` packages: **41.0.0** (`monaco-vscode-api`,
`monaco-vscode-editor-api` aliased as `monaco-editor`,
`monaco-vscode-extension-api` aliased as `vscode`, and every service override /
default extension listed in `apps/workbench/package.json`).
`@codingame/esbuild-import-meta-url-plugin` **1.0.3**. Vite **6.4.6**,
React **18.3.1**, TypeScript **5.6.x**, Tauri **2**.

## Check 1 — workbench runs in Tauri on both OSes (blocker)

Status: **boots on Windows; visual checks and Ubuntu still open.**

Run evidence (Windows, `pnpm --filter workbench tauri dev`): the window opens,
`FORGE_READY 5034` is printed (dev-mode Vite, so not comparable to the
production cold-start limit), and stdout has no boot errors. Rendering,
Quick Open, panels and the tab-survival behaviour were not verified by eye in
this headless session — the user was asked to confirm.

| Item | Windows | Ubuntu |
|---|---|---|
| App starts, explorer shows project, file opens with colors | boots; visuals unconfirmed | not measured |
| Ctrl+P / Ctrl+Shift+P | not measured | not measured |
| Problems / Output tabs | not measured | not measured |
| Offline (workers + WASM from bundle) | not measured | not measured |
| Extension host starts clean | no startup error in stdout | not measured |
| Idle RAM ≤ 500 MB | not measured | not measured |
| Cold start ≤ 4 s | 5034 ms in dev mode (not the limit benchmark) | not measured |
| Installer sizes / build time | not measured | not measured |

What is in place for the measurement: `scripts/measure-windows.ps1`,
`scripts/measure-linux.sh`, and a `report_ready` command that prints
`FORGE_READY <ms>` on stdout.

CSP used (final, in `src-tauri/tauri.conf.json`):
`default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'
'unsafe-inline'; worker-src 'self' blob:; font-src 'self' data:; img-src 'self'
data: blob:; connect-src 'self' ipc: http://ipc.localhost`.

## Check 2 — Rust pty drives the workbench terminal panel

Status: **not implemented**. The terminal service override is not wired.

Why: `getTerminalServiceOverride()` needs a backend implementing the
package's terminal backend interface, bridging to
`forge-term` (`term_open`/`term_input`/`term_resize`/`term_close` plus
`terminalOutput` events). That bridge was not written in this pass, so the
override was left out (including it without a backend breaks the panel).

Fallback not built either: a custom view hosting the existing xterm component
in the panel. This is the next thing to try; `forge-term` already exists, so the
fallback has no unknown dependencies.

## Check 3 — overlay as a file scheme (blocker)

Status: **implemented at the trust boundary; UI behaviours scripted, not run in
a window.**

Implemented:

- Read-only `file:` `FileSystemProvider` over `fs_stat`, `fs_read_dir`,
  `fs_read_file` (project-relative, `safe_join`). Writes throw
  `NoPermissions`.
- `forge-staged:` provider over `list_staged`, `get_staged_content` and
  `update_pending_file`; editing the staged side updates the overlay.
- Review dock lists staged files with Accept / Reject / open-diff. State comes
  from `list_staged`; the diff is opened with the native `vscode.diff` command,
  `file:` on the left, `forge-staged:` on the right. New files use an empty
  untitled document on the left, deleted files on the right.
- `dev_stage_file(path, content)` behind the `spike` cargo feature (default on)
  so staging works without an agent.

Automated proofs (`cargo test -p forge-workbench`, 3/3 green):
`staged_content_never_reaches_disk`,
`editing_staged_side_invalidates_the_old_hash` (old hash → `hashMismatch`,
disk untouched), `accept_writes_exactly_the_reviewed_bytes`.

Not proven: hashMismatch banner in the running UI, new/deleted diff rendering,
Quick Open / Search seeing staged files, SCM group (optional, not done).

## Check 4 — native LSP and DAP

Status: **not attempted** (time-boxed; no interactive desktop here). Recorded
as risk, not a no-go. Nothing in the architecture blocks it: the file provider
is a normal URI provider, so a websocket bridge to a native server can attach
to `forge-staged:` documents as virtual documents.

## Workarounds and surprises

1. `#[tauri::command]` + `generate_handler!` in the same module gives
   `E0255 __cmd__* defined multiple times`. Moving commands and handler into
   `commands.rs` fixed it; the cfg-gated list is selected by a `handler_list!`
   macro so `dev_stage_file` disappears without the feature.
2. `registerFileSystemOverlay` takes VSCode's **internal**
   `IFileSystemProviderWithFileReadWriteCapability` (lowercase `readdir`,
   `capabilities`, VSCode `FileType`), not the public `vscode.FileSystemProvider`.
   The read-only provider had to import deep paths from
   `@codingame/monaco-vscode-api/vscode/vs/...`. It declares the read-write
   capability but every write throws — a real limitation to revisit.
3. Worker setup uses URL strings in `MonacoEnvironment.getWorkerUrl`; the
   demo's `Worker` object map does not typecheck under TS 5.6/DOM lib.
4. Views mode (`getViewsServiceOverride`) works with `attachPart`; the editor
   part is kept mounted while the “File View” tab is hidden and a `resize`
   event is fired on return. Survival was not verified by hand.
5. The extension host worker needs `worker-src blob:` and the TextMate
   oniguruma WASM needs `'wasm-unsafe-eval'`; both are in the CSP above.
6. `@vscode/diff` pulls `node:fs/promises`; Vite externalises it with a warning.
   It did not fail the build, but it needs watching on WebKitGTK.
7. Terminal service skipped (Check 2); Output/Markers/Search/SCM services are
   included so the panel tabs render.
8. `safe_join` rejects an empty path, so `fs_stat("")` could not describe the
   workspace root. The spike commands map `""` to the root for stat/read-dir
   only; file reads stay strict.
9. `Parts` values are strings, not numbers; casting them broke `attachPart`
   with "Part not found". Pass the enum member directly.
10. The `file:` overlay must be registered **before** `initialize()` (the
    workspace folder is resolved through it), while the public
    `vscode.workspace.registerFileSystemProvider` only works **after** it.
11. `attachPart` throws for parts whose services are missing (activity bar,
    status bar, title bar, banner, explorer). Those service overrides are now
    imported; each attach is guarded and reported instead of aborting boot.
12. Running the raw `cargo build` binary (not `tauri dev`) hit WebView2
    `0x800700AA` "resource in use" in this session, likely a stale WebView2
    process/user-data lock left by earlier kills. `tauri dev` launches fine;
    recheck the standalone binary on a clean login before measuring.

## Services that worked / did not

Worked (imported, bundled, no build error): base, host, files, views, quick
access, keybindings, themes, textmate, languages, configuration, dialogs,
notifications, model, extensions (worker host), output, markers, search, SCM.

Not used: editor (exclusive with views), workbench (exclusive), terminal
(needs backend), debug (Check 4 not attempted), testing, notebook, chat.

Default extensions: theme defaults, javascript, typescript basics, json, css,
html. TypeScript **language features** were deliberately left out because they
need `SharedArrayBuffer`/cross-origin isolation headers, which are awkward
behind the Tauri custom protocol.

## Effort estimate for phases P2–P5 (if Option B is chosen)

| Phase | Scope | Estimate |
|---|---|---|
| P2 | Provider registry/agents UI, permissions, custom agents, plan vs build | 3–4 weeks |
| P3 | IDE substrate on workbench services: search, quick open, SCM review group, file ops, save path through overlay | 6–10 weeks |
| P4 | MCP client, LSP (native bridge), DAP, formatter hook | 5–7 weeks |
| P5 | Trust polish: staged diagnostics gate, audit viewer, checkpoints, packaging both OSes | 4–6 weeks |

## Recommendation

**GO WITH CONDITIONS — not yet a GO.**

- The hard integration questions answered positively so far: the workbench
  boots as a library, Custom Views mode attaches parts where we want them, the
  build pipeline (Vite + WASM + workers + CSP) produces a bundle, and the
  overlay can be presented as a diff scheme without weakening the trust path.
- Conditions before committing to Option B:
  1. Run `scripts/measure-windows.ps1` and `scripts/measure-linux.sh` on
     target hardware; RAM ≤ 500 MB and start ≤ 4 s must hold on both.
  2. Run `docs/SPIKE_CHECKLIST.md` on Ubuntu 22.04/24.04.
  3. Wire the terminal fallback (xterm in a custom view) and prove it.
  4. Re-check the `@vscode/diff` `node:fs` externalisation under WebKitGTK.
- If condition 1 misses by > 30 % with no fix, fall back to **Option C**
  (VS Code extension shell): the diff editor, terminal and LSP already exist
  there, and this spike has shown the Rust core integrates cleanly through
  file-provider commands.
