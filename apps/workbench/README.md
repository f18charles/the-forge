# Forge Workbench (spike)

Throwaway shell that boots the VS Code workbench (`monaco-vscode-api`,
Custom Views mode) inside Tauri. See `docs/SPIKE_REPORT.md`.

## Run (Windows or Linux)

```bash
pnpm install

# tell the shell which folder to open
# PowerShell:
$env:FORGE_WORKSPACE = "D:\FCO\Coding\the-forge"
# bash:
# export FORGE_WORKSPACE="$HOME/src/the-forge"

pnpm --filter workbench dev        # Tauri window, Vite on :5174
pnpm --filter workbench dev:ui     # browser-only, no fs bridge (Tauri commands missing)
pnpm --filter workbench build:ui   # typecheck + production bundle

# browser-engine evidence (mocked Tauri invoke, no window):
PLAYWRIGHT_CHANNEL=chrome pnpm --filter workbench test:ui
```

See `docs/SPIKE_REPORT.md` and `docs/SPIKE_11_REPORT.md` for the current
evidence state. Chromium is not WebView2/WebKitGTK.

The shell prints `FORGE_READY <ms>` to stdout when the editor is up; the
measurement scripts wait for it.

## Layout

- `src/workbench.ts` — service overrides, `attachPart` wiring, workers, diff opening.
- `src/fileProvider.ts` — read-only `file:` provider (Tauri commands) and
  `forge-staged:` provider (overlay).
- `src/App.tsx` — top bar, Agents / File View / Architecture tabs, review dock.
- `src-tauri/` — additive Rust shell; `dev_stage_file` is behind the `spike` feature.
- `tests/` — Playwright specs plus `mock-tauri.ts`, an in-page IPC mock with the
  same command semantics as `src-tauri/src/commands.rs`.

## Trust rules

`file:` writes throw. Staged bytes reach disk only through
`Overlay::accept(path, reviewed_hash)`; `overlay_flow.rs` tests prove staging,
hash invalidation and accept.
