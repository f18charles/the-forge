# Spike report — VS Code workbench inside Tauri (specs 10 and 11)

Branch `spike/workbench-evidence` (continues `spike/workbench`). Throwaway
code; this report is the product.

Environment used for this pass: Linux (Ubuntu-class host), no interactive
desktop, no passwordless `sudo`, and no Tauri system headers (`gdk-3.0` /
`webkit2gtk-4.1` `.pc` files are missing), so the Tauri binary cannot be built
or launched on this machine. Windows has no machine in this session. Numbers
that need a real launch are marked **not measured**; the Ubuntu CI job added in
this pass will produce them on a runner. That is why the verdict remains
**INCONCLUSIVE — evidence pending**.

## Pinned versions

All `@codingame/*` packages: **41.0.0** (`monaco-vscode-api`,
`monaco-vscode-editor-api` aliased as `monaco-editor`,
`monaco-vscode-extension-api` aliased as `vscode`, and every service override /
default extension listed in `apps/workbench/package.json`).
`@codingame/esbuild-import-meta-url-plugin` **1.0.3**. Vite **6.4.6**,
React **18.3.1**, TypeScript **5.6.x**, Tauri **2**, Playwright **1.66.0**.

## Measurements

Limits: idle RAM **≤ 500 MB**, cold start **≤ 4 s**; a miss of more than 30 %
with no fix triggers the Option C fallback (spec 10).

| Metric | Limit | Windows release | Ubuntu CI (WebKitGTK) | Chromium (Playwright) |
|---|---|---|---|---|
| Cold start, launch → `FORGE_READY` | ≤ 4 s | **not measured** — no Windows machine | **pending CI run** (`scripts/linux-evidence.sh`) | not comparable (Vite dev server, mocked IPC) |
| Idle RAM | ≤ 500 MB PSS | **not measured** — script now reports private working set | **pending CI run** — PSS summed over app + WebKit children | n/a |
| Installer size | record | not measured | **pending CI run** — `.deb`/AppImage uploaded | n/a |
| Build time | record | not measured | **pending CI run** — `build.txt` | n/a |
| Runs | 3 | script supports `-Runs 3` | one CI run; re-run the job for more | n/a |

What is in place now:

- `scripts/measure-windows.ps1` takes `-Runs 3` and reports, per run,
  `cold_start_ms`, `forge_reported_ready_ms`, `idle_private_mb` (private
  working set summed over the app and every descendant, including all
  `msedgewebview2.exe` children), `idle_working_set_mb`, process count/names.
- `scripts/measure-linux.sh` reports `idle_pss_mb` from
  `/proc/<pid>/smaps_rollup` summed over the app and all descendants
  (`WebKitWebProcess`, `WebKitNetworkProcess`, ...), with `idle_rss_mb` for
  reference. It also validates the executable/workspace, fails if the app
  exits early, and optionally takes a screenshot (`FORGE_SCREENSHOT`).
- `scripts/linux-evidence.sh` probes `none`, `WEBKIT_DISABLE_DMABUF_RENDERER=1`,
  `WEBKIT_DISABLE_COMPOSITING_MODE=1`, then both; records the winning mode,
  then runs the 60 s idle measurement and screenshots the Xvfb root window.
- `.github/workflows/workbench-spike.yml` builds the release bundle on
  `ubuntu-latest`, installs `xvfb`, `xdotool`, ImageMagick and `dbus-x11`, runs
  the evidence script under `xvfb-run`, and uploads logs, numbers, screenshot,
  `.deb` and AppImage.
- The Windows WebView2 `0x800700AA` (ERROR_BUSY) investigation is **not done**:
  it needs a clean Windows login and repeated first/second launches of the
  installed release build. This remains a startup blocker until measured.

## Check 1 — workbench runs in Tauri on both OSes (blocker)

Status: **boots on Windows (dev, prior pass); UI behaviours now proven in
Chromium; Tauri release launch still unmeasured on both OSes.**

Playwright (Chrome 158 headless, mocked `invoke` backed by the command
semantics in `src-tauri/src/commands.rs`) proves in a real browser engine:

- workbench boots, explorer lists the workspace, `AGENTS.md` opens with text;
- `Ctrl+P` opens Quick Open and finds `main.ts`;
- `Ctrl+Shift+P` opens the command palette;
- panel tabs render (`Problems`, `Output`);
- Agents → File View keeps the open editor and its content;
- extension host, editor and TextMate workers load with no page errors.

Screenshots: `docs/spike-screenshots/01-workbench.png` through
`04-tab-survival.png`. Evidence JSON: `docs/spike-screenshots/diff-worker.json`.
Chromium is **not** WebView2 or WebKitGTK: these results do not prove Tauri
rendering or worker loading in those engines.

| Item | Windows | Ubuntu |
|---|---|---|
| App starts, explorer shows project, file opens with colors | dev boot confirmed earlier; release unmeasured | **pending CI** |
| Ctrl+P / Ctrl+Shift+P | **Chromium pass**; WebView2 unmeasured | **Chromium pass**; WebKitGTK unmeasured |
| Problems / Output tabs | **Chromium pass** | **Chromium pass** |
| Offline (workers + WASM from bundle) | not measured | not measured |
| Extension host starts clean | no startup error in stdout (prior pass) | **pending CI** |
| Idle RAM ≤ 500 MB | not measured | **pending CI** |
| Cold start ≤ 4 s | 5034 ms in dev mode (not the limit benchmark) | **pending CI** |
| Installer sizes / build time | not measured | **pending CI** |

CSP used (final, in `src-tauri/tauri.conf.json`):
`default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'
'unsafe-inline'; worker-src 'self' blob:; font-src 'self' data:; img-src 'self'
data: blob:; connect-src 'self' ipc: http://ipc.localhost`.

## Check 2 — Rust pty drives the workbench terminal panel

Status: **not implemented; not attempted in this pass.**

Why: the VS Code terminal service override needs a backend for the package's
terminal interface bridging `term_open`/`term_input`/`term_resize`/`term_close`
and `terminalOutput` events. `forge-term` exists, but the workbench shell does
not depend on it and no terminal view is wired. The fallback (a custom panel
view hosting xterm with replay of pre-mount output) was also not built.

The 2-day time box was not spent: this pass used its time on the measurements,
CI evidence and browser proofs, which spec 11 orders first, and the host cannot
compile the Tauri shell to exercise a pty bridge. This is an explicit gap, not
a proven failure.

## Check 3 — overlay as a file scheme (blocker)

Status: **trust boundary tested in Rust; UI behaviours now automated and
passing in Chromium; not yet run inside a Tauri webview.**

Implemented (prior pass, unchanged semantics):

- Read-only `file:` `FileSystemProvider` over `fs_stat`, `fs_read_dir`,
  `fs_read_file` (project-relative, `safe_join`). Writes throw
  `NoPermissions`.
- `forge-staged:` provider over `list_staged`, `get_staged_content` and
  `update_pending_file`; editing the staged side updates the overlay.
- Review dock lists staged files with Accept / Reject / open-diff. The diff is
  opened with the native `vscode.diff` command, `file:` on the left,
  `forge-staged:` on the right. New files use an empty untitled document on the
  left, deleted files on the right.
- `dev_stage_file(path, content)` behind the `spike` cargo feature (default on).

Automated proofs:

- `cargo test -p forge-workbench`, 3/3 green (prior pass; not re-run here because
  the Tauri build script needs the missing system headers):
  `staged_content_never_reaches_disk`,
  `editing_staged_side_invalidates_the_old_hash` (old hash → `hashMismatch`,
  disk untouched), `accept_writes_exactly_the_reviewed_bytes`.
- Playwright, 6/6 green:
  - staging shows one file in the dock and **nothing is written to disk**;
  - clicking the file opens a `src/spike-demo.ts (staged)` diff and requests
    the staged content;
  - Accept passes exactly the hash the UI reviewed and writes the file;
  - Reject removes the entry and leaves disk untouched;
  - a stale reviewed hash produces a visible `hashMismatch` banner and no
    write. The race is simulated by making the mock backend reject the next
    accept; the hash comparison itself is covered by the Rust test above.
  - the diff opens with no page errors; the `@vscode/diff` `worker.js?esm` was
    **not requested** in Chromium, because the diff editor uses its built-in
    algorithm. The external worker remains the WebKitGTK unknown.

Fix made in this pass: Tauri rejects `invoke` with a serialised error object,
so the dock used to render `[object Object]`. `formatError` in
`src/bridge.ts` now renders `code: message`, which is what makes the
`hashMismatch` banner useful.

Not proven: hash mismatch caused by an actual edit in the running diff under
WebView2/WebKitGTK, new/deleted diff rendering in a Tauri window, Quick
Open / Search seeing staged files, SCM group (optional, not done).

## Check 4 — native LSP and DAP

Status: **not attempted** (spec 11 says skip until the decision). Recorded as a
risk, not a no-go. The file provider is a normal URI provider, so a websocket
bridge to a native server can attach to `forge-staged:` documents as virtual
documents.

## Workarounds and surprises

1. `#[tauri::command]` + `generate_handler!` in the same module gives
   `E0255 __cmd__* defined multiple times`. Moving commands and handler into
   `commands.rs` fixed it; the cfg-gated list is selected by a `handler_list!`
   macro so `dev_stage_file` disappears without the feature.
2. `registerFileSystemOverlay` takes VSCode's **internal**
   `IFileSystemProviderWithFileReadWriteCapability` (lowercase `readdir`,
   `capabilities`, VSCode `FileType`), not the public `vscode.FileSystemProvider`.
   The read-only provider imports deep paths from
   `@codingame/monaco-vscode-api/vscode/vs/...`. It declares the read-write
   capability but every write throws.
3. Worker setup uses URL strings in `MonacoEnvironment.getWorkerUrl`; the
   demo's `Worker` object map does not typecheck under TS 5.6/DOM lib.
4. Views mode (`getViewsServiceOverride`) works with `attachPart`; the editor
   part is kept mounted while the File View tab is hidden and a `resize` event
   is fired on return. Survival is now proven in Chromium.
5. The extension host worker needs `worker-src blob:` and the TextMate
   oniguruma WASM needs `'wasm-unsafe-eval'`; both are in the CSP.
6. `@vscode/diff` pulls `node:fs/promises`; Vite externalises it with a warning.
   It did not fail the build, but it needs watching on WebKitGTK. The package is
   present but not on the default diff path, so its worker is not loaded.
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
    status bar, title bar, banner, explorer). Those service overrides are
    imported; each attach is guarded and reported instead of aborting boot.
12. Running the raw `cargo build` binary (not `tauri dev`) hit WebView2
    `0x800700AA` "resource in use" in an earlier session, likely a stale
    WebView2 process/user-data lock. Still to be rechecked on a clean Windows
    login with the installed release build.
13. Tauri IPC errors are objects; `String(error)` loses them. The workbench now
    formats `code: message`.
14. Playwright uses local Chrome (`PLAYWRIGHT_CHANNEL=chrome`) and bundled
    Chromium in CI. It is a browser engine, not a webview.
15. Measuring summed RSS over WebKit processes double-counts shared memory.
    Linux now reports PSS; Windows now reports private working set.
16. The evidence host has runtime WebKit libraries but not the `-dev`
    `.pc` files, so the Tauri shell could not be compiled locally.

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

## Remaining risks

- Windows release startup (`0x800700AA`) is unverified; a failure there is a
  blocker, not a footnote.
- The Ubuntu CI job has not run yet. A blank Xvfb window, WebKit sandbox or
  missing GBM would turn the Ubuntu evidence red; the workaround probe records
  which flag is needed.
- PSS and cold start are still unknown; if either misses by more than 30 % with
  no fix, spec 10's rule points to Option C.
- `@vscode/diff` `worker.js?esm` under WebKitGTK is unverified (not loaded on
  the current diff path).
- Check 2 (terminal) is a product gap; the workbench cannot host a terminal yet.
- Check 4 (LSP/DAP) is unstarted.
- TypeScript language features and offline behaviour are unproven in a webview.

## Verdict

**INCONCLUSIVE — evidence pending.** Not a GO, not a NO-GO.

The integration questions answered so far are positive: the workbench boots as
a library, Custom Views attaches the parts, the build pipeline (Vite + WASM +
workers + CSP) produces a bundle, and the overlay review path works end-to-end
in Rust and in a real browser engine without weakening the trust rules.

What decides the verdict, in order:

1. Run the `ubuntu-evidence` CI job and record `cold_start_ms`,
   `idle_pss_mb`, the winning WebKit workaround, the screenshot, `.deb` size
   and build time. If the window is blank or the numbers miss, fix or fall
   back.
2. Run `scripts/measure-windows.ps1 -Runs 3` against the **installed release**
   build on a clean Windows login; record private working set, cold start,
   installer size and build time. Confirm first and second launch.
3. Run `docs/SPIKE_CHECKLIST.md` by hand on Ubuntu 22.04/24.04 and Windows.
4. Only then apply spec 10's decision rule (GO / GO WITH CONDITIONS / NO-GO).
   A > 30 % miss on either limit without a fix means Option C (VS Code
   extension shell).
