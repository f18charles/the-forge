#!/usr/bin/env bash
# One-command Ubuntu prerequisites for Forge.
# Usage: bash scripts/setup-ubuntu.sh
set -euo pipefail

if [ "$(id -u)" -eq 0 ]; then SUDO=""; else SUDO="sudo"; fi

echo "==> Installing Tauri / build dependencies (apt)"
$SUDO apt-get update
$SUDO apt-get install -y \
  build-essential curl wget file libssl-dev libwebkit2gtk-4.1-dev \
  libayatana-appindicator3-dev librsvg2-dev patchelf libsecret-1-dev \
  gnome-keyring pkg-config git ca-certificates

if ! command -v rustup >/dev/null 2>&1; then
  echo "==> Installing Rust via rustup"
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs |
    sh -s -- -y --profile default --component rustfmt clippy
  # shellcheck disable=SC1091
  source "$HOME/.cargo/env"
else
  rustup component add rustfmt clippy
fi

NODE_MAJOR=$(node -v 2>/dev/null | sed -E 's/^v([0-9]+).*/\1/' || true)
if [ -z "$NODE_MAJOR" ] || [ "$NODE_MAJOR" -lt 20 ]; then
  echo "==> Installing Node 24 via nvm"
  if [ ! -s "$HOME/.nvm/nvm.sh" ]; then
    curl -fsSL https://raw.githubusercontent.com/nvm-sh/nvm/v0.40.1/install.sh | bash
  fi
  # shellcheck disable=SC1091
  source "$HOME/.nvm/nvm.sh"
  nvm install 24
  nvm use 24
else
  echo "==> Node $(node -v) already present"
fi

if ! command -v pnpm >/dev/null 2>&1 || [ "$(pnpm -v)" != "12.23.0" ]; then
  echo "==> Enabling pnpm 12.23.0 via corepack"
  $SUDO corepack enable || corepack enable
  corepack prepare pnpm@12.23.0 --activate || pnpm install --global pnpm@12.23.0
fi

echo "==> Done. Next: pnpm install && pnpm doctor"
