# Spec 11 completion report — spike evidence

Date: 2026-12-14
Branch: `spike/workbench-evidence`
Base: `main` (spec 10 spike merged as PR #2)

## What was done

| Spec 11 item | State | Evidence |
|---|---|---|
| 1. Windows production measurements | **Blocked** — no Windows machine in this session | `scripts/measure-windows.ps1` now runs `-Runs 3`, reports private working set for the app + every `msedgewebview2.exe` descendant, plain working set for comparison, process list, cold start. Not executed. |
| 2. Ubuntu evidence via CI | **Done — run 49245095727 passed** | Two release runs booted under Xvfb with **no WebKitGTK workaround**. Cold start 2869/2885 ms (probe boots 4148/3302 ms); idle **718.1/723.9 MB PSS** vs 500 MB limit; `.deb` 5.4 MiB; AppImage 85.1 MiB; build 197 s. Screenshot + raw logs in `docs/spike-screenshots/` and `docs/spike-evidence/`. |
| 3. Check 3/Check 1 behaviours in a browser engine | **Done** | Playwright + mocked Tauri IPC. 6/6 tests pass locally (Chrome 158) and in CI against the production `vite preview` bundle. Screenshots in `docs/spike-screenshots/`. |
| 4. Check 2 terminal | **Not done** | No terminal backend/view; see "Does not work". |
| 5. Report | **Done** | `docs/SPIKE_REPORT.md` updated: real Ubuntu measurements, per-check/per-OS status, workarounds, risks, **NO-GO for Option B → Option C** verdict. |

## What works

- The workbench boots in a real Chromium browser engine from the Vite
  dev/preview pipeline and from the production bundle, with the mocked IPC
  layer.
- The **release Tauri app boots and renders under WebKitGTK/Xvfb** with no
  `WEBKIT_DISABLE_*` workaround; cold start 2869 ms.
- The Ubuntu `.deb` and AppImage build (197 s) and are uploaded by CI.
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
- The release measurement tooling works: Linux PSS + screenshot + WebKit
  workaround probe in CI; Windows private working set + three-run mode ready
  to run.
- `pnpm --filter workbench build:ui` typechecks and builds.
- Rust overlay tests (3/3) were green in the prior pass; Check 3 semantics are
  unchanged in this pass.

## What does not work / is unproven

- **Local Tauri build is impossible.** This host lacks `gdk-3.0` /
  `webkit2gtk-4.1` development `.pc` files and has no passwordless sudo, so
  `cargo test -p forge-workbench` fails in `gdk-sys`'s build script. Runtime
  libraries exist; headers do not. CI builds and launches the real Tauri app.
- **No Windows measurements.** The installer/build and `0x800700AA` first-
  launch investigation still need a clean Windows login.
- **Idle RAM fails the limit on Ubuntu: 718.1 MB PSS vs 500 MB (+43.6 %).**
  This is past spec 10's +30 % fallback threshold and is the reason for the
  Option C recommendation.
- Cold start is borderline: 2869/2885 ms measured, 3302/4148 ms on probe boots.
- **Check 2 terminal** is still missing: no `term_open`/`term_input`/
  `term_resize`/`term_close` bridge, no xterm panel, no output replay.
- **Check 4 LSP/DAP** skipped on purpose.
- `@vscode/diff` `worker.js?esm` did **not** load in Chromium because the diff
  editor uses its built-in algorithm. Whether the external worker works under
  WebKitGTK remains unknown (the package is installed but unused on this path).
- The hash-mismatch UI test simulates the backend rejection; it does not edit
  the staged side inside the running diff editor.
- Offline behaviour and TypeScript language features are unproven.
- Chromium is not WebView2/WebKitGTK; UI results do not prove the Tauri
  webviews. Ubuntu/WebKitGTK render is proven only by the CI screenshot.

## State of the application

The spike remains a **thin, additive shell**, not a product, and spec 10's
decision rule now points away from extending it:

- `apps/workbench` boots the VS Code workbench as a library in Custom Views
  mode, with Agents / File View / Architecture tabs and a review dock.
- The Rust shell exposes a read-only project filesystem and the overlay
  commands; the only disk write path is `Overlay::accept(path, reviewed_hash)`.
- `apps/desktop` is untouched, as required.
- Trust rules hold at the tested boundary: staged bytes stay in memory until
  Accept; the reviewed hash is enforced; rejected files leave no trace.
- The window is verified on Ubuntu/WebKitGTK and unverified on Windows
  release; terminal/LSP/DAP are absent. Idle memory is over budget, so the
  recommended path is Option C (VS Code extension shell) with this Rust core.

## Proof commands run

```bash
pnpm --filter workbench build:ui
PLAYWRIGHT_CHANNEL=chrome pnpm --filter workbench exec playwright test --reporter=list
# 6 passed (35.4s)

cargo test -p forge-workbench
# blocked locally: gdk-3.0.pc / webkit2gtk-4.1.pc missing (build script)
```

CI run 49245095727 (both jobs green):

```text
ubuntu-evidence  5m41s
cold_start_ms=2869 / 2885   forge_reported_ready_ms=1953 / 2060
idle_pss_mb=718.1 / 723.9   idle_rss_mb=931.2 / 937.1   process_count=3
winning_mode=none   build_seconds=197
browser-evidence  passed (production bundle, Playwright Chromium)
```

## Next actions

1. Re-run `ubuntu-evidence` twice to confirm PSS/cold-start variance and run
   `scripts/measure-windows.ps1 -Runs 3` on a clean Windows login for the record.
2. Adopt Option C per spec 10: VS Code extension shell, reusing the overlay /
   hash / review core. Do not spend the Check 2 time box on Option B.
3. Walk `docs/SPIKE_CHECKLIST.md` on Ubuntu 22.04/24.04 and Windows only to
   close residual Check 1/3 gaps.
