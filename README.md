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
## Switching machines (Ubuntu ↔ Windows 11)

The same repeatable routine is used every time you move between machines
(spec 14 §6). The switch itself is a test: a fresh checkout on the other OS
must set up, build, run and pass the checklist with no hand-holding.

1. **On the machine you are leaving:** run `pnpm check:os`, commit, then
   **push** (`git push`; the agent environment cannot push for you). Note
   unverified items with `pnpm switch:out`, which prints unpushed commits,
   dirty files and the matrix rows unverified on the other OS.
2. **On the other machine:** clone/pull, run the setup script
   (`bash scripts/setup-ubuntu.sh` or
   `pwsh -ExecutionPolicy Bypass -File scripts\setup-windows.ps1`), then:

   ```bash
   pnpm doctor        # toolchain + OS prerequisites, exact fix per failure
   pnpm install
   pnpm check:os      # same checks as CI, records the auto row
   pnpm dev
   ```

   Walk `docs/MANUAL_CHECKLIST.md` for the items marked `⬜` for this OS and
   record each result: `pnpm record <item> pass "note"` or
   `pnpm record <item> fail "note"`.
3. **Fix OS-specific failures on the current OS**, add a regression test,
   commit, and let `docs/PLATFORM_MATRIX.md` show the other OS as `⬜` again for
   those items.

Useful environment switches: `FORGE_NATIVE_FRAME=1` (native window frame) and
`FORGE_WEBKIT_COMPAT=1` (sets the WebKitGTK compositing/dmabuf workarounds
before the window starts).
