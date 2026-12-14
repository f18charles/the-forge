# Manual checklist

Walk items on each machine and record them with `pnpm record <id> pass|fail "note"`.
IDs match `docs/PLATFORM_MATRIX.md`. CI does not replace this checklist.

## Common

- [ ] `common.app-starts` — App starts and shows the Forge shell
- [ ] `common.open-project` — Open project; explorer shows files
- [ ] `common.file-ops` — Create, rename, delete files in the explorer
- [ ] `common.save` — Edit and save a file (Ctrl+S)
- [ ] `common.search` — Search files and text (Ctrl+P / Ctrl+Shift+F)
- [ ] `common.terminal-default` — Terminal opens the default shell profile
- [ ] `common.accept-reject` — Accept writes exact staged bytes; reject leaves disk untouched
- [ ] `common.forge-hidden` — .forge is hidden from explorer/quick open/search
- [ ] `common.conflict-card` — Conflict card appears and Stop all works

## Ubuntu-only

- [ ] `ubuntu.keyring` — Secret Service keyring available or clear fix shown
- [ ] `ubuntu.webkit-render` — WebKitGTK window renders (try FORGE_WEBKIT_COMPAT=1 if blank)
- [ ] `ubuntu.resize-x11` — Frameless resize edges work on X11
- [ ] `ubuntu.resize-wayland` — Frameless resize edges work on Wayland
- [ ] `ubuntu.shells` — bash/zsh/fish profiles detected

## Windows-only

- [ ] `windows.keyring` — Credential Manager keyring works
- [ ] `windows.webview2` — WebView2 runtime present; installed app starts twice
- [ ] `windows.snap-layout` — Known limit: custom maximize button has no Snap layouts
- [ ] `windows.resize-edges` — Frameless resize edges work
- [ ] `windows.shells` — PowerShell, pwsh, cmd, Git Bash, WSL detected
- [ ] `windows.paths` — Drive/UNC/long/reserved paths handled
- [ ] `windows.trash-reveal` — Delete uses Recycle Bin; reveal opens Explorer

