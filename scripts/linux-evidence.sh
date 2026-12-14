#!/usr/bin/env bash
# Ubuntu evidence run (spec 11, item 2).
#
# Run inside `xvfb-run` (see .github/workflows/workbench-spike.yml). Probes the
# release binary with the known WebKitGTK workarounds, records which one is
# needed, then runs the full 60 s idle measurement and a root-window screenshot.
#
# Usage: scripts/linux-evidence.sh [output-dir]
#   FORGE_WORKSPACE   project folder to open (default: repo root)
#   FORGE_BIN         workbench binary (default: target/release/forge-workbench)
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
OUT=${1:-"$ROOT/artifacts/linux-evidence"}
EXE=${FORGE_BIN:-"$ROOT/apps/workbench/src-tauri/target/release/forge-workbench"}
WORKSPACE=${FORGE_WORKSPACE:-"$ROOT"}
mkdir -p "$OUT"

if [ ! -x "$EXE" ]; then
  echo "workbench binary not found: $EXE" >&2
  exit 1
fi

echo "exe=$EXE"
echo "workspace=$WORKSPACE"
echo "display=${DISPLAY:-unset}"

probe() {
  local mode=$1
  shift
  if env READY_TIMEOUT=75 "$@" \
    bash "$ROOT/scripts/measure-linux.sh" "$EXE" "$WORKSPACE" 3 \
    >"$OUT/probe-$mode.log" 2>&1; then
    cat "$OUT/probe-$mode.log"
    echo "mode=$mode"
    return 0
  fi
  echo "mode=$mode failed; see probe-$mode.log" >&2
  tail -20 "$OUT/probe-$mode.log" >&2 || true
  return 1
}

WINNING_MODE=""
WINNING_ENV=()
if probe none; then
  WINNING_MODE=none
elif probe dmabuf WEBKIT_DISABLE_DMABUF_RENDERER=1; then
  WINNING_MODE=dmabuf
  WINNING_ENV=(WEBKIT_DISABLE_DMABUF_RENDERER=1)
elif probe compositing WEBKIT_DISABLE_COMPOSITING_MODE=1; then
  WINNING_MODE=compositing
  WINNING_ENV=(WEBKIT_DISABLE_COMPOSITING_MODE=1)
elif probe both WEBKIT_DISABLE_DMABUF_RENDERER=1 WEBKIT_DISABLE_COMPOSITING_MODE=1; then
  WINNING_MODE=both
  WINNING_ENV=(WEBKIT_DISABLE_DMABUF_RENDERER=1 WEBKIT_DISABLE_COMPOSITING_MODE=1)
else
  echo "the release binary never reached FORGE_READY in any WebKitGTK mode" >&2
  exit 1
fi

echo "winning_mode=$WINNING_MODE" | tee "$OUT/webkit-workaround.txt"

env "${WINNING_ENV[@]}" \
  FORGE_SCREENSHOT="$OUT/workbench.png" \
  bash "$ROOT/scripts/measure-linux.sh" "$EXE" "$WORKSPACE" 60 \
  | tee "$OUT/measurement.txt"

echo "workaround_used=$WINNING_MODE" >>"$OUT/measurement.txt"
