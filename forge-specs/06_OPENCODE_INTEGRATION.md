# 06 — Integration prompt for opencode

Give opencode this file plus the whole `forge-specs/` folder (00–05) as context. All generated code from DeepSeek chat should already be placed at the paths in the tree of `00_CONTEXT_AND_TREE.md`.

---

## Your job

You are integrating a project that was generated in five separate batches by a chat model. Files were written from the specs in `forge-specs/`, so they follow the same contract but may contain small mismatches, missing imports, version problems and compile errors. Make it build, run, and satisfy the trust rules. Do not redesign anything.

## Ground rules

1. `forge-specs/00_CONTEXT_AND_TREE.md` section 5 (protocol) and section 7 (trust rules) are the source of truth. If code and spec disagree, fix the code.
2. The protocol exists in three places that must stay identical: `crates/forge-protocol`, `apps/desktop/src/types/protocol.ts`, `docs/PROTOCOL.md`. Change all three together or none.
3. Work in this order and commit after each step passes: (a) missing files vs the tree, (b) Rust crates in dependency order, (c) Tauri shell, (d) UI, (e) end-to-end.
4. Prefer minimal edits. Do not add features. Record anything you could not fix in `docs/INTEGRATION_NOTES.md`.

## Steps

**A. Inventory.** Compare the repo with the tree. Create any missing file from its spec (even a minimal compile-ready version) and list what you created.

**B. Rust, in order:** `forge-protocol` → `forge-overlay` → `forge-audit` → `forge-context` → `forge-index` → `forge-term` → `forge-agents` → `forge-core` → `apps/desktop/src-tauri`. For each: `cargo check -p <crate>`, then `cargo clippy -p <crate> -- -D warnings`, then `cargo test -p <crate>`. Fix API mismatches between crates (renamed fields, missing re-exports, tree-sitter / tauri / portable-pty version differences). Unit tests listed in the specs must exist and pass.

**C. Verify the trust rules with tests (add them if missing):**
1. `ToolSet::new` requires a `ContextToken`, and `ContextToken` cannot be constructed outside `forge-context` (add a `compile_fail` doctest).
2. No code path other than `Overlay::accept` writes agent content to disk (grep for `fs::write`, `File::create`, `atomic_write` and justify each).
3. Accept with a stale or wrong hash fails and marks the file stale.
4. A staged edit that makes `api` import `db` produces a `NeedsUser` conflict and the runner suspends until `resolve_conflict` is called.
5. The audit chain verifies and detects tampering.
6. The API key never appears in logs, settings.json, events or the audit log (search for it in tests using a fake key).

**D. UI.** `pnpm install`, `pnpm --filter desktop build:ui` (must pass `tsc --noEmit`), then `pnpm ui` and check the mock bridge flow in a browser: open Architect session, click Review →, edit the pending file, see **Changes** diff, Accept one file, Reject the other, resolve the conflict card, change settings, open the terminal drawer, reorder context files. Fix runtime errors. Compare visually with `design_reference.html` (colors, spacing, layout) and fix obvious deviations.

**E. End-to-end.** `pnpm dev` (Tauri). Open a real test project, confirm templates are copied into `.forge/`, create a session with a real API key from settings, and run a small task ("add a health check endpoint"). Confirm: context card appears first; edits appear only as pending files and nothing is written to disk until Accept; Accept writes exactly the reviewed content; a layering violation pauses the agent with a conflict card; the status bar counters update.

**F. Packaging checks.** Generate icons with `pnpm --filter desktop tauri icon <png>`. Run `pnpm --filter desktop build` on Ubuntu (needs `libwebkit2gtk-4.1-dev build-essential libssl-dev libayatana-appindicator3-dev librsvg2-dev`) and on Windows. Test that Monaco loads offline (no network) and that the terminal works on both OSes. Add a GitHub Actions workflow `.github/workflows/ci.yml` running `cargo test --workspace` and `pnpm build:ui` on ubuntu-latest and windows-latest.

## Known v1 gaps (do NOT silently "fix"; list them in `docs/INTEGRATION_NOTES.md` and ask)

- No command to save arbitrary non-pending files; the editor is read-only for those.
- Context files cannot be added or disabled from the UI (only reordered and edited).
- `@ file`, `/ command`, `Plan mode` chips are visual only.
- Price table is hard-coded for DeepSeek models; other models report $0.

## Report back

When done, write `docs/INTEGRATION_NOTES.md` with: what was changed, what tests were added, what still fails, and the exact commands to run the app on Ubuntu and on Windows.
