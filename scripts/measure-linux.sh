#!/usr/bin/env bash
# Measure cold start and idle RAM for the workbench spike (Linux).
# Usage: scripts/measure-linux.sh <exe> <workspace> [idle-seconds]
set -euo pipefail

EXE=${1:?usage: measure-linux.sh <exe> <workspace> [idle-seconds]}
WORKSPACE=${2:?workspace path required}
IDLE=${3:-60}

export FORGE_WORKSPACE="$WORKSPACE"
LOG=$(mktemp)

"$EXE" >"$LOG" 2>&1 &
APP=$!
START=$SECONDS

READY_MS=""
for _ in $(seq 1 480); do
  sleep 0.25
  if grep -q 'FORGE_READY' "$LOG"; then
    READY_MS=$(grep -o 'FORGE_READY [0-9]*' "$LOG" | head -1 | awk '{print $2}')
    break
  fi
done

if [ -z "$READY_MS" ]; then
  echo "FORGE_READY never appeared within 120 s" >&2
  kill "$APP" 2>/dev/null || true
  exit 1
fi

sleep "$IDLE"

descendants() {
  local parent=$1
  local child
  for child in $(pgrep -P "$parent" 2>/dev/null || true); do
    echo "$child"
    descendants "$child"
  done
}

PIDS="$APP $(descendants "$APP" | tr '\n' ' ')"
TOTAL_KB=0
for pid in $PIDS; do
  if [ -r "/proc/$pid/status" ]; then
    KB=$(awk '/^VmRSS:/ {print $2}' "/proc/$pid/status")
    TOTAL_KB=$((TOTAL_KB + ${KB:-0}))
  fi
done

echo "cold_start_ms=$READY_MS"
echo "idle_ram_mb=$(awk "BEGIN {printf \"%.1f\", $TOTAL_KB/1024}")"
echo "wall_s_including_idle=$((SECONDS - START))"

kill "$APP" 2>/dev/null || true
rm -f "$LOG"
