# Integration notes

This file records what the integration pass changed, what it added, what it could not
verify or fix, and how to run the app.

## What was created

The repository was compared with the authoritative tree in `00_CONTEXT_AND_TREE.md`.

Created:

- `crates/forge-audit/Cargo.toml` — the manifest was missing entirely, so the crate could not
  build. It declares the dependencies from batch 01.
- `crates/forge-context/src/gate.rs` — the generated file contained the contents of
  `tests/gate.rs` instead of the gate implementation. A real gate was written:
  `ContextToken` (private fields, `pub(crate)` constructor), `ContextBundle`, `ContextGate::pass`,
  `status` and `reorder`.
- `crates/forge-context/tests/gate.rs` — the gate tests were recovered from the misplaced file.
- `apps/desktop/src-tauri/icons/*` — generated with `pnpm --filter desktop tauri icon`
  from a generated 1024×1024 PNG. `tauri-build` refuses to compile without `icons/icon.ico`.
- `apps/desktop/src/vite-env.d.ts` — `/// <reference types="vite/client" />`, required for the
  `?worker` imports in `src/lib/monaco.ts`.
- `.github/workflows/ci.yml` — `cargo test --workspace` and `pnpm --filter desktop build:ui` on
  `ubuntu-latest` and `windows-latest`.
- `docs/PROTOCOL.md` and `docs/ARCHITECTURE.md` — both were empty or near-empty; both were
  written from the spec. The protocol copy matches `protocol.ts` and `forge-protocol`.

## What was changed

- `keyring` in `forge-core` was pinned to version 2 with feature names that only exist in
  version 3. It now uses `keyring = "3"` with `apple-native`, `windows-native` and
  `sync-secret-service`.
- `forge-agents` was missing the `globset` dependency used by `tools/search.rs` and
  `tools/write_file.rs`.
- `openai_compat.rs` referenced a `final_usage` field that did not exist and an unused
  `usage_emitted` flag. Usage is already emitted as a `StreamChunk::Usage`; the dead branch was
  removed.
- `runner.rs`: `spawn` consumed `self` while the runner is stored in an `Arc`. It now takes
  `self: Arc<Self>`. A moved `UsageInfo` was cloned before the second use.
- `core.rs`: `conflict_waiters` is shared through an `Arc<Mutex<...>>` so the conflict factory can
  clone it. Two `MutexGuard`-across-return problems were fixed by binding results to locals.
- `core.rs`: `snapshot` was `async` while holding a `MutexGuard`, which made the returned future
  non-`Send` and broke the Tauri command. It is now a synchronous method; callers were updated.
- `forge-index`: `check_staged` only resolved imports against staged paths, so an import of an
  existing file never resolved and the architecture tests failed. `ProjectIndex::known_paths` was
  added and the index's known set is now merged with staged paths.
- `forge-term`: `ProcHandle::error_count` was written but never read; the reader thread now
  updates `ProcessInfo.errorCount` and emits `processUpdated`. Small clippy fixes (`new` without
  `Default`, `while let` loop, unnecessary `mut`, map iteration) were applied.
- `forge-audit`, `forge-index`, `forge-context`, `forge-protocol`: clippy-only fixes
  (`collapsible_if`, `manual_div_ceil`, `trim_split_whitespace`, unused variable, dead-code
  allowance on the index's private `FileEntry`, `large_enum_variant` allowance on `CoreEvent`).
- Runner behaviour: a `discuss` decision used to resume the loop. It now finalizes what was
  already staged, writes a tool reply into the session history (so the next prompt does not replay
  an orphaned tool call), and leaves the session in `waitingForUser`, per trust rule 5.
- Runner `keep` rejected the wrong string: architecture evidence is `path:line`, so the overlay
  lookup always failed. The line suffix is now stripped before `reject`.
- `write_file` now appends the `Staged` audit entry before the architecture check, so a staging that
  raises a conflict is still audited.
- `forge-core` keeps a conflict map for the open project, fills it from `conflictRaised` and
  `conflictUpdated`, and `resolve_conflict` updates and returns that real record instead of a
  fabricated one. `snapshot` now returns those conflicts.
- `forge-desktop` no longer emits the `forge://resync` event, which was not part of the protocol.
  Bus lag is logged only.
- `CreateSessionArgs.role` is now the `Role` enum instead of a `String`.
- `StatusBar`: the branch item no longer opens the terminal drawer.
- `forge-core::settings`: `save_settings` was split into `save_settings` and
  `save_settings_to(path, settings)` so the "no key in settings.json" rule can be tested against
  a temporary path instead of the real user config directory.
- UI compile fixes:
  - `store/useAppStore.ts`: exported `AppState`, added `stopSession` and `setActiveTerminal`
    actions (both referenced by components but missing).
  - `components/layout/StatusBar.tsx` and `TerminalDrawer.tsx` were empty files; both were
    written from the batch 04 spec (status ribbon with counters, model, tokens and cost; xterm.js
    drawer with fit addon, tabs, new-shell button and `ResizeObserver`).
  - `components/files/FileToolBar.tsx` renamed to `FileToolbar.tsx` to match the import and avoid
    a case-only duplicate detected by `tsc`.
  - `DiffPane.tsx`: removed the invalid `tabSize` option from `IDiffEditorConstructionOptions`.
  - `bridge/mock.ts`: removed an unused import.
- `package.json` scripts unchanged. `pnpm-workspace.yaml` allows the esbuild install script
  (pnpm 12 rewrote the key to `allowBuilds: { esbuild: true }`), which Vite needs. CI pins pnpm 12.
- `pnpm-lock.yaml` and `Cargo.lock` are committed for reproducible installs.

## Tests added

- `crates/forge-context/src/gate.rs`: `compile_fail` doctest proving `ContextToken` cannot be
  constructed outside the crate (trust rule 1).
- `crates/forge-agents/tests/trust_rules.rs`:
  - `architecture_violation_suspends_until_resolved` — a staged edit that makes `api` import `db`
    produces a `NeedsUser` conflict; the provider is not called again while suspended; the staged
    file never reaches disk; resolving with `approve` resumes the loop.
  - `discuss_keeps_the_run_suspended` — `discuss` leaves the session in `waitingForUser` and does
    not call the provider again.
  - `keep_rejects_the_staged_file` — `keep` rejects the staged file whose evidence is `path:line`.
- `crates/forge-core/tests/settings_secret.rs`:
  - `api_key_never_written_to_settings_file` — `save_settings_to` writes `apiKeySet: false` and
    no key.
  - `settings_serialization_has_no_key_field` — no `apiKey` field exists in the serialized
    settings.

Existing tests that already covered trust rules: `forge-overlay/tests/overlay_flow.rs`
(12 tests, including accept with a stale or wrong hash and disk-change detection) and
`forge-audit` inline tests (chain verifies, tampering detected, reopen continues the chain).

## Writes to disk — justification

`grep` for `fs::write`, `File::create` and `atomic_write` found these call sites:

- `forge-overlay/src/overlay.rs:148` — `Overlay::accept`, the only writer of agent content.
- `forge-audit/src/log.rs` — the audit log itself.
- `forge-context/src/loader.rs` and `manifest.rs` — user edits to context files and the manifest,
  triggered by explicit UI commands, not by agents.
- `forge-core/src/project.rs` — copying project templates and writing the project `.gitignore`
  when a project is opened.
- `forge-core/src/settings.rs` — the settings file.
- `forge-overlay/src/fsio.rs:69` — temp file inside `atomic_write`, used by `accept`.

No agent tool writes outside the overlay.

## Verification status

- `cargo test --workspace` — passes (24 test targets, including doctests).
- `cargo clippy --workspace --all-targets -- -D warnings` — passes.
- `pnpm --filter desktop build:ui` — passes (`tsc --noEmit` and `vite build`).
- `pnpm --filter desktop build` on Windows — produces
  `target/release/bundle/nsis/Forge_0.1.0_x64-setup.exe`.
- `pnpm ui` serves on `http://localhost:1420`.

## What could not be verified or fixed

1. **Visual comparison with `design_reference.html`** — that file is not in the repository or in
   the spec folder. The check from step D could not be performed.
2. **Browser click-through of the mock flow** — no browser automation is available in this
   environment. The UI compiles and serves, but the Review → edit → Changes → Accept/Reject →
   conflict → settings → terminal → reorder flow was not exercised in a browser.
3. **End-to-end run with a real API key** (step E) — requires interactive Tauri, a real project
   and a provider key. Not performed.
4. **Ubuntu build and packaging** — not run; only Windows was built. The CI workflow covers both
   platforms once pushed.
5. **Monaco offline loading and terminal behaviour on both OSes** — not exercised at runtime.
6. **Snapshot conflicts are only complete while the core is open.** The map is filled from events;
   conflicts raised before the project was opened are not restored from disk.
7. **Shell approval does not re-run the command.** The approval conflict is raised and resolved,
   but the runner only returns "approved by user, continue" to the model; it does not execute the
   approved command itself. The model must retry the tool call with `approved: true`. This is a
   behaviour gap against the intent of trust rule 6 and needs a design decision.
8. **`forge-agents` has no unit tests for providers, prompt parsing or the store.** None were
   listed in the batch specs beyond the invariants above.
9. **Deferred minor findings:** `stopSession` cannot interrupt a run that is suspended on a
   conflict; the gate's `status()` token count omits the `=== name ===` headers that `pass()`
   counts; `provider`, `theme` and `editor.defaultView` are `String` in Rust while the TypeScript
   union is narrower; the terminal drawer shows only the active process and drops output produced
   before it mounts; `acceptFile` requires a cached diff.

## Known v1 gaps (from the integration prompt; left as specified)

- There is no command to save arbitrary non-pending files; the editor is read-only for them.
- Context files cannot be added or disabled from the UI (only reordered and edited).
- The `@ file`, `/ command` and `Plan mode` chips are visual only.
- The price table is hard-coded for DeepSeek models; other models report $0.

## How to run

Ubuntu — install the Tauri dependencies once:

```bash
sudo apt install libwebkit2gtk-4.1-dev build-essential libssl-dev \
  libayatana-appindicator3-dev librsvg2-dev
pnpm install
cargo test --workspace
pnpm dev            # desktop app
pnpm ui             # browser UI with the mock bridge
pnpm build          # deb/appimage bundles
```

Windows (PowerShell):

```powershell
pnpm install
cargo test --workspace
pnpm dev
pnpm ui
pnpm build          # NSIS installer under target\release\bundle\nsis
```

---

# Design v2 and remaining fixes (spec 07)

Branch `integration/forge-build`. Applies the approved v2 design and closes the open
engineering items in priority order.

## UI (Part A)

- **Line endings:** `.gitattributes` with `* text=auto eol=lf` and binary rules for images.
- **Top bar / menus:** `MenuBar.tsx` + `Menu.tsx` implement File, Edit, View, Agent and Help.
  Menus open on click, switch on hover, close on Escape or an outside click. File has open
  project and settings; Edit uses `document.execCommand` and disables unavailable commands;
  View switches tabs and the terminal; Agent creates a session, stops all, and shows the audit
  log path; Help shows About and Keyboard shortcuts modals. The project name moved to the window
  title (`{projectName} — Forge`). The branch lives only in the status bar.
- **Frameless window:** `decorations: false`, custom minimize/maximize/close controls behind
  `isDecorated()`, a drag spacer with double-click maximize, and `ResizeHandles.tsx` with eight
  resize hit areas. `FORGE_NATIVE_FRAME=1` turns the native frame back on. New window permissions
  are listed in `capabilities/default.json`.
- **File View modes:** modified files open in Changes and remember the Edit/Changes choice per
  file; new files show a green `NEW FILE` pill, green line wash and gutter bar; deleted files show
  `DELETED`, a red wash and read-only content; plain files show no toggle and no stats. Kind comes
  from `lib/fileKind.ts` and `selectFileKind`. The settings label is now
  “Open modified files in”.
- **Runtime fixes found by the screenshot pass:** `EditorPane` declared a hook after an early
  return, which crashed on first open; hooks are now unconditional. The center column and main tab
  area lacked `min-h-0`, which pushed the terminal drawer off screen.
- **Screenshots:** `docs/screenshots/agents.png`, `files-modified.png`, `files-new.png`,
  `architecture.png`, `settings.png`, `terminal.png` at 1440×900, captured from the running mock
  UI through headless Chrome.

## Engineering items (Part B)

- **B1 stop:** `SessionRunner::cancel` notifies a `Notify`; the conflict wait is a `select!`
  against it. Stopping rejects the offending file, marks the conflict `kept`, emits
  `conflictUpdated`, audits `conflictResolved` with `{decision:"keep",reason:"stopped"}`, and
  leaves the session idle. Tests: stop while suspended, stop an idle session.
- **B2 shell approval:** an approved shell command runs through
  `TermManager::run_to_completion` (120 s, 64 KB tail) and the output is the tool result; the
  command is recorded in `approved_commands` so it is never asked twice. Keep returns
  “user denied this command” and runs nothing. Tests cover run, no re-approval and denial.
- **B3 CI:** matrix Ubuntu + Windows, Rust stable, Node 20, pnpm 12, Linux Tauri deps with
  `patchelf`, tests, clippy, UI build, UI tests, platform bundles and artifact upload.
- **B5 minors:** gate `status()` and `pass()` token counts now share the same formatting and a
  test asserts equality; `provider` and `theme` are Rust enums that serialize to the same JSON and
  fall back to defaults for unknown values; the terminal bus keeps a 200 KB ring buffer per
  process and replays it into a newly mounted xterm; the Accept button shows
  “Loading diff…” until the reviewed diff is loaded.

## Not verified

- **Ubuntu runtime** (B3.2): no Ubuntu or WSL desktop is available in this environment. The CI
  workflow builds and tests on `ubuntu-latest`; frameless dragging, resizing and maximize on
  Linux still need a manual pass. If they misbehave, run with `FORGE_NATIVE_FRAME=1`.
- **Windows frameless behaviour** (drag, snap, resize from every edge): not exercised by hand in
  this headless session. The code paths compile and the controls are gated on `isDecorated()`.
- **Real end-to-end run** (B4): no DeepSeek API key is available here, so the throwaway-project
  run was not performed and there are no real token or cost numbers to report. The mocked flow,
  the trust-rule tests and the packaged build are the available evidence.
- **A4 mock behaviours:** checked in code (session create activates, Enter/Shift+Enter, Ctrl+`,
  context item opens Architecture, Settings → Context files opens Architecture) and partially in
  the headless screenshot pass. Not exercised by hand.


## Provider layer live check (spec 09, step 8)

Status: **not executed in this environment.** No real API key was available, and the
check spends money, so it is an ignored test that must be run on purpose.

How to run one tiny task against the real API (`deepseek-flash`), once with thinking
off and once with `high`:

```powershell
$env:DEEPSEEK_API_KEY = "sk-..."
cargo test -p forge-agents --test live_deepseek -- --ignored --nocapture
```

What it does:

- Sends one request with a `read_file` tool spec and `max_tokens = 32`.
- `live_deepseek_flash_without_reasoning` uses `{"thinking":{"type":"disabled"}}`.
- `live_deepseek_flash_with_high_reasoning` uses
  `{"thinking":{"type":"enabled"},"reasoning_effort":"high"}`.
- Prints the usage line, whether a `reasoning_content` chunk arrived, and the text.
- Fails if the model returns no text.

Verified facts (checked 2026-12-14 against api-docs.deepseek.com):

- Accepted model IDs: `deepseek-flash`, `deepseek-v4-pro`.
- Thinking mode is on by default; `{"thinking":{"type":"enabled|disabled"}}` toggles it,
  `reasoning_effort` accepts `low`, `high`, `max`.
- With the `tools` parameter present, every previous assistant `reasoning_content` must
  be sent back or follow-up requests fail with HTTP 400.

## Local mock coverage

`crates/forge-agents/tests/provider_mock.rs` emulates DeepSeek with `wiremock`:

- 400 when a tool follow-up drops `reasoning_content`, success when it is echoed.
- 401 (auth), 404 (unknown model), 429 + `Retry-After` then success (exactly one retry).
- Malformed and comment SSE lines, parallel tool calls, omitted usage.
- Full runner loop (tool call, tool result, final answer) for `openai` and `anthropic`
  kinds.
