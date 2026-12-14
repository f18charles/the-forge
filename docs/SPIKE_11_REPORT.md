# Spec 11 completion report — spike evidence

Date: 2026-12-14
Branch: `spike/workbench-evidence`
Base: `main` (spec 10 spike merged as PR #2)

## What was done

| Spec 11 item | State | Evidence |
|---|---|---|
| 1. Windows production measurements | **Blocked** — no Windows machine in this session | `scripts/measure-windows.ps1` now runs `-Runs 3`, reports private working set for the app + every `msedgewebview2.exe` descendant, plain working set for comparison, process list, cold start. Not executed. |
| 2. Ubuntu evidence via CI | **Implemented, not yet run** | New `ubuntu-evidence` job in `.github/workflows/workbench-spike.yml` builds the release bundle, probes the four WebKitGTK modes, runs 60 s idle measurement under Xvfb, screenshots the root window, uploads logs/numbers/screenshot/`.deb`/AppImage. `scripts/measure-linux.sh` now reports PSS (limit number) + RSS. |
| 3. Check 3/Check 1 behaviours in a browser engine | **Done** | Playwright + mocked Tauri IPC. 6/6 tests pass on Chrome 158 headless. Screenshots in `docs/spike-screenshots/`. |
| 4. Check 2 terminal | **Not done** | No terminal backend/view; see "Does not work". |
| 5. Report | **Done** | `docs/SPIKE_REPORT.md` updated: measurements table, per-check/per-OS status, workarounds, risks, **INCONCLUSIVE — evidence pending** verdict. |

## What works

- The workbench boots in a real Chromium browser engine from the Vite
  dev/preview pipeline, with the mocked IPC layer.
- Explorer, file open, `Ctrl+P` Quick Open, `Ctrl+Shift+P` command palette,
  Problems/Output panel tabs all render.
- Agents → File View tab switching keeps the open editor mounted and its
  content intact.
- Review dock: stage → list → open diff → Accept/Reject, with exactly the
  reviewed hash on Accept; nothing touches disk before Accept.
- Stale-hash Accept shows a readable `hashMismatch` banner (`formatError` fix)
  and writes nothing.
- Extension host, editor and TextMate workers load in Chromium with no page
  errors.
- The release measurement tooling is ready for both OSes: Windows private
  working set, Linux PSS, three-run Windows mode, WebKit workaround probe,
  screenshots, CI artifacts.
- `pnpm --filter workbench build:ui` typechecks and builds.
- Rust overlay tests (3/3) were green in the prior pass; Check 3 semantics are
  unchanged in this pass.

## What does not work / is unproven

- **No Tauri launch was measured here.** This host lacks `gdk-3.0` /
  `webkit2gtk-4.1` development `.pc` files and has no passwordless sudo, so
  `cargo test -p forge-workbench` fails in `gdk-sys`'s build script. Runtime
  libraries exist; headers do not.
- **No Windows measurements.** The installer/build and `0x800700AA` first-
  launch investigation still need a clean Windows login.
- **CI job has not run.** The numbers, screenshot and bundle exist only as
  workflow definitions until it is pushed.
- **Check 2 terminal** is still missing: no `term_open`/`term_input`/
  `term_resize`/`term_close` bridge, no xterm panel, no output replay.
- **Check 4 LSP/DAP** skipped on purpose.
- `@vscode/diff` `worker.js?esm` did **not** load in Chromium because the diff
  editor uses its built-in algorithm. Whether the external worker works under
  WebKitGTK remains unknown (the package is installed but unused on this path).
- The hash-mismatch UI test simulates the backend rejection; it does not edit
  the staged side inside the running diff editor.
- Offline behaviour and TypeScript language features are unproven.
- Chromium is not WebView2/WebKitGTK; UI results do not prove the Tauri webviews.

## State of the application

The spike remains a **thin, additive shell**, not a product:

- `apps/workbench` boots the VS Code workbench as a library in Custom Views
  mode, with Agents / File View / Architecture tabs and a review dock.
- The Rust shell exposes a read-only project filesystem and the overlay
  commands; the only disk write path is `Overlay::accept(path, reviewed_hash)`.
- `apps/desktop` is untouched, as required.
- Trust rules hold at the tested boundary: staged bytes stay in memory until
  Accept; the reviewed hash is enforced; rejected files leave no trace.
- The window is unverified inside a Tauri webview, terminal/LSP/DAP are absent,
  and packaging is only proven by the existing Windows dev boot and the prior
  Rust tests.

## Proof commands run

```bash
pnpm --filter workbench build:ui
PLAYWRIGHT_CHANNEL=chrome pnpm --filter workbench exec playwright test --reporter=list
# 6 passed (35.4s)

cargo test -p forge-workbench
# blocked locally: gdk-3.0.pc / webkit2gtk-4.1.pc missing (build script)
```

CI (on push):

```bash
# ubuntu-evidence: bundle + Xvfb + measure + screenshot + artifacts
# browser-evidence: Playwright Chromium + screenshots/traces
```

## Next actions

1. Push the branch and watch the two `workbench-spike` jobs; attach the
   artifacts to the report and replace "pending CI" with real numbers.
2. On a clean Windows login, run the installed release exe twice, then
   `scripts/measure-windows.ps1 -Runs 3 -Exe <installed exe> -Workspace <project>`.
3. Walk `docs/SPIKE_CHECKLIST.md` on Ubuntu 22.04/24.04 and Windows.
4. Decide with spec 10's rule. Above +30 % miss on a limit with no fix → Option C.
5. If the decision is GO/GO WITH CONDITIONS, schedule Check 2 (terminal
   fallback) before P2.
