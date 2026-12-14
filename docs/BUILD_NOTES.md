# Forge build notes — spec 13 (P2) and spec 14 (cross-OS workflow)

## Decisions

- **Option B confirmed** (spec 13 decision log): VS Code workbench via
  `monaco-vscode-api` inside Tauri. Option C rejected. Spec 12 dropped.
- **No size, RAM or startup limits.** The old `ubuntu-evidence` CI job and its
  Xvfb measurement gate were removed in W0. The measurement scripts remain in
  `scripts/` for reference only.
- **Styling out of scope**: workbench default dark theme plus plain Forge
  panels.
- **Trust boundary**: user-initiated file operations live in
  `forge-core::userfs`; agent tools never depend on it and still write only
  through the overlay.
- **Cross-OS scripts** (spec 14) are Node scripts in `scripts/*.mjs`; only
  prerequisite installation is OS-specific (`setup-ubuntu.sh`,
  `setup-windows.ps1`).

## Known issues / notes

- Watch this file evolve per work package (W0–W9 and spec 14 sections 1–7).
- W9 (retiring `apps/desktop`) is proposal-only until the user approves; no
  files are deleted in this phase.
