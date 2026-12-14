# Spike report — VS Code workbench inside Tauri (specs 10 and 11)

Branch `spike/workbench-evidence` (continues `spike/workbench`). Throwaway
code; this report is the product.

Environment used for this pass: Linux (Ubuntu-class host) with no interactive
desktop, no passwordless `sudo`, and no Tauri system headers (`gdk-3.0` /
`webkit2gtk-4.1` `.pc` files are missing), so the Tauri binary cannot be built
or launched on the local machine. Windows has no machine in this session. The
Ubuntu numbers come from GitHub Actions (`ubuntu-latest`, Xvfb, release
bundle); the Windows numbers are still **not measured**.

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
| Cold start, launch → `FORGE_READY` | ≤ 4 s | **not measured** — no Windows machine | **2869 ms / 2885 ms** on two measured runs; probe boots 4148 ms / 3302 ms | not comparable (mocked IPC, browser engine) |
| Idle RAM | ≤ 500 MB PSS | **not measured** — script reports private working set | **718.1 / 723.9 MB PSS** (931.2 / 937.1 MB RSS) — **FAIL, +43.6 % / +44.8 %** | n/a |
| Installer size | record | not measured | `.deb` 5,709,754 B (5.4 MiB); AppImage 89,197,048 B (85.1 MiB) | n/a |
| Build time | record | not measured | 197 s (release bundle, cold cache) | n/a |
| Runs | 3 | script supports `-Runs 3` | 2 probes + 2 full runs (49245095727, 49246368463) | 6/6 specs, local and CI |

Two Ubuntu CI runs (49245095727, 49246368463, both 2026-12-14) reached
`FORGE_READY` with **no WebKitGTK workaround**. Process breakdown after 60 s
idle in the first run: `forge-workbench` 98.7 MB PSS, `WebKitNetworkProcess`
26.3 MB, `WebKitWebProcess` 610.3 MB (second run within 1 MB of each). The
window rendered the shell, explorer, README and panel:
`docs/spike-screenshots/07-ubuntu-webkitgtk.png`.

The cold start is borderline across four boots: 2869 / 2885 ms on the measured
runs, 3302 / 4148 ms on the short probe boots. The RAM result is consistent:
718.1 / 723.9 MB PSS, so the decision does not depend on a single sample. Raw
evidence: `docs/spike-evidence/ubuntu-*-*.txt`.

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

Status: **boots on Windows (dev, prior pass); boots and renders on Ubuntu
(release, CI); UI behaviours proven in Chromium; WebView2/WebKitGTK UI
behaviours still unmeasured.**

Playwright (Chrome 158 headless, mocked `invoke` backed by the command
semantics in `src-tauri/src/commands.rs`; locally against the dev server and in
CI against the production `vite preview` bundle) proves in a real browser
engine:

- workbench boots, explorer lists the workspace, `AGENTS.md` opens with text;
- `Ctrl+P` opens Quick Open and finds `main.ts`;
- `Ctrl+Shift+P` opens the command palette;
- panel tabs render (`Problems`, `Output`);
- Agents → File View keeps the open editor and its content;
- extension host, editor and TextMate workers load with no page errors.

Screenshots: `docs/spike-screenshots/01-workbench.png` through
`04-tab-survival.png`. Evidence JSON: `docs/spike-screenshots/diff-worker.json`.
Chromium is **not** WebView2 or WebKitGTK: these results do not prove Tauri
rendering or worker loading in those engines. The Ubuntu screenshot
`07-ubuntu-webkitgtk.png` proves the window renders under WebKitGTK; keyboard
and panel behaviours there still need the manual checklist.

| Item | Windows | Ubuntu |
|---|---|---|
| App starts, explorer shows project, file opens with colors | dev boot confirmed earlier; release unmeasured | **release boot + screenshot pass** (Xvfb) |
| Ctrl+P / Ctrl+Shift+P | **Chromium pass**; WebView2 unmeasured | **Chromium pass**; WebKitGTK unmeasured |
| Problems / Output tabs | **Chromium pass** | **Chromium pass**; visible in screenshot |
| Offline (workers + WASM from bundle) | not measured | not measured |
| Extension host starts clean | no startup error in stdout (prior pass) | no boot error in captured stdout |
| Idle RAM ≤ 500 MB | not measured | **FAIL — 718.1 / 723.9 MB PSS** |
| Cold start ≤ 4 s | 5034 ms in dev mode (not the limit benchmark) | **2869 / 2885 ms** measured; **3302 / 4148 ms** probes |
| Installer sizes / build time | not measured | `.deb` 5.4 MiB, AppImage 85.1 MiB, 197 s build |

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
- Two Ubuntu CI runs on `ubuntu-latest` agree: 718.1 and 723.9 MB PSS. The gap
  to the 650 MB fallback threshold is 68–74 MB, so normal variance is unlikely
  to change the decision.
- Cold start is borderline: 2869/2885 ms measured, 3302/4148 ms on probe boots.
  It passes the 4 s limit on the measured runs, not on the slowest boot.
- WebKitGTK memory may differ from WebView2, but Ubuntu is a required target;
  a Windows-only pass would not rescue Option B.
- `@vscode/diff` `worker.js?esm` under WebKitGTK is unverified (not loaded on
  the current diff path).
- Check 2 (terminal) is a product gap; the workbench cannot host a terminal yet.
- Check 4 (LSP/DAP) is unstarted.
- TypeScript language features and offline behaviour are unproven in a webview.

## Verdict

**NO-GO for Option B (VS Code workbench inside Tauri); fall back to Option C
(VS Code extension shell).**

The Ubuntu release build reached `FORGE_READY` and rendered correctly with no
WebKitGTK workaround in two CI runs. Cold start is borderline but passes on the
measured runs (2869/2885 ms against 4 s; probe boots 3302/4148 ms). Idle
memory is not: **718.1/723.9 MB PSS against a 500 MB limit (+43.6 %/+44.8 %)**,
past spec 10's +30 % fallback threshold, with no fix demonstrated. The DOM-heavy workbench plus its WebKit processes is the cost;
nothing in this spike brings it near the budget.

Positive findings still stand: the workbench boots as a library, Custom Views
attaches the parts, the build pipeline (Vite + WASM + workers + CSP) produces a
bundle, and the overlay review path works end-to-end in Rust and in a real
browser engine without weakening the trust rules. Those findings transfer to
Option C, where VS Code supplies the editor shell and the Rust core integrates
through file providers.

Windows is still unmeasured. It is unlikely to overturn the decision unless a
single structural memory fix brings idle PSS below 650 MB on both platforms. If the team wants to challenge the 500 MB budget itself, that is
a product decision, not a spike result.

Next actions:

1. Run `scripts/measure-windows.ps1 -Runs 3` on a clean Windows login for the
   record; Ubuntu already has two consistent runs.
2. Keep the trust-path work (overlay, hash check, review flow) as the core for
   Option C.
3. Run `docs/SPIKE_CHECKLIST.md` by hand on Ubuntu 22.04/24.04 and Windows
   only to close residual Check 1/3 gaps.
4. Do not spend the Check 2 terminal time box on Option B.
