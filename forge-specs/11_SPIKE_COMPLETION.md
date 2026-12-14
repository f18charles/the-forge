# 11 — Spike completion (finish the go/no-go evidence)

Branch: continue `spike/workbench`. The report so far is **inconclusive**: nothing is measured, Ubuntu has not run, Check 2 is missing, and Check 3's UI behaviors have not run in a window. Per spec 10, "GO WITH CONDITIONS" is only for limits that are narrowly missed; relabel the verdict in `docs/SPIKE_REPORT.md` as **INCONCLUSIVE — evidence pending** until the items below are done. Time box: **one more week**, in this priority order. Skip Check 4 (LSP/DAP) entirely until the decision is made.

Rules unchanged: no styling work, no new features, `apps/desktop` untouched, trust rules intact.

## 1. Production measurements on Windows (decides the limits)
- Build a **release** bundle (`tauri build`), not dev mode. Run the NSIS-installed app or the release exe.
- Update `scripts/measure-windows.ps1` to report, after 60 s idle with a mid-sized project open: `cold_start_ms` (launch → `FORGE_READY`), total **private working set** of the app and all `msedgewebview2.exe` children (private bytes avoids double-counting shared memory), and plain working set for comparison.
- Record installer size and build time. Run the measurement three times and report all three values.
- Investigate the WebView2 `0x800700AA` (ERROR_BUSY) seen with the raw binary: kill stray `msedgewebview2.exe` processes, test on a fresh login or a clean Windows user, and confirm the **installed release build** starts reliably on first and second launch. A startup failure in release builds is a blocker, not a footnote.

## 2. Ubuntu evidence without a desktop machine (CI)
Add a CI job on `ubuntu-latest` that: installs the Tauri deps plus `xvfb`; builds the workbench release binary; runs it under `xvfb-run`; waits up to 60 s for `FORGE_READY`; waits 60 s idle; runs `scripts/measure-linux.sh`; takes a screenshot of the virtual display (`xdotool`/ImageMagick `import -window root`); uploads logs, numbers and screenshot as artifacts. If the window stays blank, try `WEBKIT_DISABLE_COMPOSITING_MODE=1` and `WEBKIT_DISABLE_DMABUF_RENDERER=1` and record which are needed.
- `measure-linux.sh` must report **PSS** (from `/proc/<pid>/smaps_rollup`, summed over the app and `WebKitWebProcess`/`WebKitNetworkProcess` children) as the number compared with the 500 MB limit, plus RSS for reference.
- Check the `@vscode/diff` worker (`worker.js?esm`) loads under WebKitGTK; record the result.
- Also upload the `.deb`/AppImage so the user can run `docs/SPIKE_CHECKLIST.md` by hand later.

## 3. Prove Check 3 and Check 1 behaviors in a real browser engine
Add Playwright (Chromium, headless) tests against the Vite dev/preview server with a mocked Tauri `invoke`/event layer backed by the real command semantics (or a tiny Node stub). Automate: workbench visible, Ctrl+P and Ctrl+Shift+P open, panel tabs render, Agents/File View/Architecture tab switching keeps open editors, pending list shows a staged file, clicking it opens the diff editor, Accept/Reject buttons call the right commands, an edited staged side makes the old-hash accept show the `hashMismatch` error. Save screenshots to `docs/spike-screenshots/`. (Chromium is not WebView2/WebKitGTK; say so in the report.)

## 4. Check 2 — terminal
First attempt: terminal service backed by `forge-term` through `termOpen/termInput/termResize/termClose` and `terminalOutput`. If it does not work within 2 days, build the fallback: a custom view in the panel hosting the existing xterm component with the same commands, and make sure output arriving before mount is replayed. Prove: PowerShell on Windows and bash on Ubuntu (CI can run a scripted `echo` through the pty), resize, `Ctrl+C`, two tabs.

## 5. Report
Update `docs/SPIKE_REPORT.md`: table of all measurements (Windows release, Ubuntu CI) against the limits (≤ 500 MB, ≤ 4 s; fail threshold +30%), status per check per OS, the workarounds list (keep the six), the remaining risks, and a verdict using the decision rule from spec 10 (GO / GO WITH CONDITIONS / NO-GO). If the machine cannot measure something, say so rather than estimating.

Push the branch if permission allows; otherwise list the exact commands for the user.
