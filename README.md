# Forge

Forge is a cross-platform desktop IDE and AI-agent harness for software architects and engineers (Windows and Ubuntu). You design software, watch AI agents build it in real time, and can intervene at any moment. Built around **trust and architecture**, not blind code generation.

## The three trust rules

1. **Context gate.** Before an agent can read, search, write, or run commands, it must first load the project's context files (`AGENTS.md`, `skills.md`, `ARCHITECTURE.md`, `conventions.md`) in a user-defined order. This is enforced by the engine, not by prompting.
2. **Overlay only.** Agents never write to disk. Every edit goes to an in-memory overlay. You review **every changed file** — new or modified — in a diff view and accept or reject **each file individually**. Only accepted files are written to disk, and only against the exact hash you reviewed.
3. **Architecture asks first.** If a proposal violates a project architecture rule, the agent pauses, shows its recommended flow, and waits for your decision. Nothing proceeds until you decide.

Every action is appended to a tamper-evident, hash-chained audit log.

## Prerequisites

- Rust stable (`rustup`)
- Node 20+ and pnpm
- Tauri system deps on Ubuntu:
  `sudo apt install libwebkit2gtk-4.1-dev build-essential libssl-dev libayatana-appindicator3-dev librsvg2-dev`

## Frameless window

The main window is frameless (`decorations: false`) with custom controls and resize handles.
If the native frame is preferred on a platform, start the app with:

```bash
FORGE_NATIVE_FRAME=1 pnpm dev
```

## Run

```bash
pnpm install
pnpm dev            # full desktop app (Tauri + UI)
pnpm ui             # browser-only UI with mock bridge
cargo test --workspace