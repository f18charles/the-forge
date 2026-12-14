# Spike manual checklist (Ubuntu and Windows)

Run after `pnpm install` and a debug build of the shell:

```bash
cargo build -p forge-workbench
export FORGE_WORKSPACE=/path/to/a/project        # Windows: $env:FORGE_WORKSPACE
./target/debug/forge-workbench                   # or apps/workbench/src-tauri/target/debug/
```

Measurement (release build; see docs/SPIKE_REPORT.md for the limits):

```bash
# Ubuntu, inside Xvfb:
xvfb-run -a scripts/measure-linux.sh target/release/forge-workbench . 60
# or the full probe + screenshot:
xvfb-run -a dbus-run-session -- scripts/linux-evidence.sh artifacts/local
# Windows PowerShell (3 runs):
powershell -ExecutionPolicy Bypass -File scripts/measure-windows.ps1 `
  -Exe target/release/forge-workbench.exe -Workspace D:\path\to\project -Runs 3
```

Browser-engine UI evidence (no Tauri window):

```bash
pnpm --filter workbench build:ui
PLAYWRIGHT_CHANNEL=chrome pnpm --filter workbench test:ui   # local Chrome
pnpm --filter workbench test:ui                            # CI: bundled Chromium
```

## Check 1 — boot and editor

- [ ] Window opens; top bar shows FORGE WORKBENCH and three tabs.
- [ ] `FORGE_READY <ms>` appears on stdout; note the number.
- [ ] File View tab: explorer lists the workspace (no `node_modules`).
- [ ] Click a `.ts` file: editor opens, syntax colors visible.
- [ ] Ctrl+P finds a file; Ctrl+Shift+P opens the command palette.
- [ ] Panel shows Problems and Output tabs.
- [ ] Switch to Agents, back to File View: the open file is still there.
- [ ] Disconnect the network, reload: everything still works (no remote fetch).
- [ ] DevTools console has no extension-host startup error.
- [ ] Idle 60 s, run `scripts/measure-linux.sh` and record
      `cold_start_ms` / `idle_pss_mb` (limit) / `idle_rss_mb`.
- [ ] Installer: `pnpm --filter workbench build` → record `.deb`/AppImage size
      and build time.

The old idle RAM / cold-start limits were dropped by the spec 13 decision; measurements are recorded for reference only.

## Check 2 — terminal (not implemented yet — do not expect a terminal tab)

Expected to fail today. When the backend lands:

- [ ] Open the panel terminal; a bash prompt appears.
- [ ] Type a command; output streams.
- [ ] Resize the panel; the pty resizes (`stty size`).
- [ ] Ctrl+C interrupts a long command.
- [ ] Open a second terminal tab; both stay independent.
- [ ] Output printed before the panel was opened is still visible.

## Check 3 — overlay review

- [ ] Click **Stage demo file**: `src/spike-demo.ts` appears in the dock.
- [ ] `ls src/spike-demo.ts` on disk fails (nothing written before Accept).
- [ ] Open the diff from the dock: left is empty (new file), right is staged.
- [ ] Edit the staged side, save. Accept with the old hash (or let the dock's
      1.5 s refresh race it) → error banner mentions `hashMismatch` /
      “changed since review”.
- [ ] Accept again from a fresh list: file appears on disk with exactly the
      reviewed bytes.
- [ ] Stage a modified file (edit an existing file's staged content): the diff
      shows original vs staged.
- [ ] Reject: the entry disappears, disk unchanged.
- [ ] New file and deleted file both open a sensible diff.

## Logs to attach to the report

- `cold_start_ms`, `idle_pss_mb` (Windows: `idle_private_mb`), process count.
- Installer sizes and build times.
- Console errors (DevTools) and the OS/webview versions.
