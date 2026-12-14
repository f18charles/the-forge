# 14 — Cross-OS workflow: develop on one OS, verify on the other

Goal: the user moves between machines (now **Ubuntu**, later **Windows 11**). Whatever is built is **tested on the OS it was built on**, then **verified on the other OS at the next switch**, using the same repeatable procedure. The switch itself is a test: a fresh checkout on the other OS must set up, build, run and pass the checklist with no hand-holding. Run this spec **right after W0 of `13_BUILD_P2.md`**, before W1. No size or performance limits apply.

Rules: scripts that run every day must be **cross-platform Node scripts** (`scripts/*.mjs`), not separate `.sh`/`.ps1` pairs. Only prerequisite installation is OS-specific. Do not use bash-only or PowerShell-only syntax in `package.json` scripts. One commit per section; keep CI compile/test/clippy/bundle jobs on both OSes (no measurement jobs).

---

## 1. Repo hygiene for machine switching
- `.gitattributes`: `* text=auto eol=lf`; binary patterns for images/icons. Commit `Cargo.lock` and `pnpm-lock.yaml`.
- `rust-toolchain.toml` (stable) and `.nvmrc` plus `"engines"` and `"packageManager"` (pnpm version) in the root `package.json`, so both machines use the same toolchain.
- `.editorconfig` (LF, UTF-8, final newline).
- Case-sensitivity guard: a script `scripts/check-case.mjs` (run in CI and by `pnpm check`) that fails if two tracked paths differ only by case, or if any import path differs in case from the real file name (use `git ls-files` + a TypeScript path check). This catches Windows-works/Linux-fails mistakes.

## 2. One-command setup and doctor
- `scripts/setup-ubuntu.sh` (apt: `build-essential curl wget file libssl-dev libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev patchelf libsecret-1-dev gnome-keyring`, then Rust via rustup, Node via nvm or the distro, pnpm via corepack) and `scripts/setup-windows.ps1` (winget: Rust (rustup + MSVC build tools), Node LTS, Git, pnpm via corepack; check WebView2 runtime; note about Git Bash).
- `pnpm doctor` → `scripts/doctor.mjs` (cross-platform): prints OS, versions of rustc/cargo/node/pnpm/git, checks they satisfy the pinned versions, checks OS prerequisites (on Linux: `pkg-config --exists webkit2gtk-4.1`, a running Secret Service/keyring; on Windows: WebView2 present, MSVC linker), and ends with a clear PASS/FAIL list and the exact fix command for each failure.

## 3. One test entry point, same on both OSes
- `pnpm check` → `scripts/check.mjs`: runs, in order, `check-case`, `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, TypeScript `tsc --noEmit`, UI unit tests, Playwright browser tests (headless Chromium). Prints a summary and exits non-zero on any failure.
- `pnpm check:os` → also writes the result into the platform matrix (section 5) for the current OS, commit hash and date.
- Platform-conditional Rust tests use `#[cfg(windows)]` / `#[cfg(unix)]`; shared behavior is tested on both. Required cross-OS tests: `safe_join` with `\`, `..`, drive letters (`C:\`), UNC paths and mixed separators; case-insensitive vs case-sensitive file systems; CRLF vs LF in context files and staged diffs (hashes must not change because of line endings: normalize or hash exact bytes consistently, and document which); trash fallback; shell profile detection (fake file systems for both OS layouts); path display (always `/` in the protocol).

## 4. OS-specific risks to handle explicitly
| Area | Windows 11 | Ubuntu |
|---|---|---|
| Keychain (`keyring`) | Credential Manager | Secret Service needs a running keyring (gnome-keyring/KWallet) and a D-Bus session. If unavailable, show a clear error with the fix and offer an encrypted-file fallback only if the user opts in |
| Webview | WebView2 (check version, `0x800700AA` busy-folder issue) | WebKitGTK 4.1; if the window is blank try `WEBKIT_DISABLE_DMABUF_RENDERER=1` / `WEBKIT_DISABLE_COMPOSITING_MODE=1`; X11 vs Wayland differences |
| Frameless window | Snap layouts on the maximize button are lost; test resize edges | Resize handles are custom; test on X11 and Wayland; keep the `FORGE_NATIVE_FRAME=1` switch |
| Shells / terminals | PowerShell, pwsh, cmd, Git Bash, WSL | bash, zsh, fish |
| Paths | drive letters, `\`, long paths, reserved names (`CON`, `NUL`), case-insensitive | case-sensitive |
| Trash/reveal | Recycle Bin, Explorer | gio/trash spec, `xdg-open` |
| File watching | ReadDirectoryChangesW | inotify limits (`fs.inotify.max_user_watches`); doctor warns |
| Installers | NSIS `.exe` | `.deb`, AppImage |
Implement each row's handling and add a test or a doctor check for it.

## 5. Platform matrix (the shared memory between machines)
- `docs/PLATFORM_MATRIX.md`, generated/updated by `scripts/record-platform.mjs`. Table: rows = features/checklist items; columns = Ubuntu and Windows 11; cell = `✅ <commit> <date>`, `❌ <commit> <date> <note>`, or `⬜ not yet verified`. A feature built on one OS starts as ⬜ on the other.
- `pnpm check:os` updates the automated rows; the manual rows are updated by `pnpm record <item> pass|fail "note"`.
- `docs/MANUAL_CHECKLIST.md`: short, grouped list — **Common** (app starts, open project, file ops, save, search, terminal opens default profile, accept/reject a staged file writes exact content, `.forge` is hidden, conflict card appears and Stop all works), **Ubuntu-only**, **Windows-only** (items from section 4). Each item has an ID used by `pnpm record`.

## 6. The switch routine (document in README, test it once for real)
1. On the machine you are leaving: `pnpm check:os`, commit, **push** (the agent environment cannot push; the user does `git push`), note unverified items.
2. On the other machine: clone/pull, run the setup script, `pnpm doctor`, `pnpm install`, `pnpm check:os`, `pnpm dev`, then walk the manual checklist items marked ⬜ for this OS, recording results with `pnpm record`.
3. Fix OS-specific failures on the current OS, add a regression test, commit, and let the matrix show the other OS as ⬜ again for those items.
Add `pnpm switch:out` (prints unpushed commits, dirty files, and which matrix rows are unverified on the other OS) to support step 1.

## 7. CI
Keep jobs on `ubuntu-latest` and `windows-latest`: install deps (reuse the setup scripts where possible), `pnpm check` (Playwright included), Tauri bundle build, upload bundles. No Xvfb measurement, no RAM/start gating. CI results do not replace the manual checklist; they only keep the unverified OS from rotting between switches.

## Acceptance
`pnpm doctor`, `pnpm check`, `pnpm check:os`, `pnpm record`, `pnpm switch:out` work on the current OS; `docs/PLATFORM_MATRIX.md` and `docs/MANUAL_CHECKLIST.md` exist and are populated; CI green on both OSes; a README section "Switching machines" matches section 6. Report what could not be verified because only one OS was available.
