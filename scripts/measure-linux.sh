#!/usr/bin/env bash
# Measure cold start and idle RAM for the workbench spike (Linux).
#
# Usage: scripts/measure-linux.sh <exe> <workspace> [idle-seconds]
#
# The number to compare with the 500 MB limit is `idle_pss_mb`, the summed PSS
# (proportional set size) of the app and every descendant (WebKitWebProcess,
# WebKitNetworkProcess, ...). PSS charges shared pages once across processes,
# so summing it does not double-count shared memory. RSS is printed for
# reference only; summing RSS over WebKit children does double-count.
set -euo pipefail

EXE=${1:?usage: measure-linux.sh <exe> <workspace> [idle-seconds]}
WORKSPACE=${2:?workspace path required}
IDLE=${3:-60}
READY_TIMEOUT=${READY_TIMEOUT:-120}

if [ ! -x "$EXE" ]; then
  echo "not executable: $EXE" >&2
  exit 2
fi
if [ ! -d "$WORKSPACE" ]; then
  echo "not a directory: $WORKSPACE" >&2
  exit 2
fi

export FORGE_WORKSPACE="$WORKSPACE"
LOG=$(mktemp)
APP=""

cleanup() {
  if [ -n "$APP" ]; then
    kill "$APP" 2>/dev/null || true
    sleep 0.5
    kill -9 "$APP" 2>/dev/null || true
  fi
  rm -f "$LOG"
}
trap cleanup EXIT

"$EXE" >"$LOG" 2>&1 &
APP=$!
START_MS=$(date +%s%3N)

READY_MS=""
READY_WALL_MS=""
DEADLINE_MS=$((START_MS + READY_TIMEOUT * 1000))
while :; do
  if grep -q 'FORGE_READY' "$LOG" 2>/dev/null; then
    READY_MS=$(grep -o 'FORGE_READY [0-9]*' "$LOG" | head -1 | awk '{print $2}')
    READY_WALL_MS=$(( $(date +%s%3N) - START_MS ))
    break
  fi
  if ! kill -0 "$APP" 2>/dev/null; then
    echo "FORGE_READY never appeared: app exited" >&2
    sed -n '1,200p' "$LOG" >&2 || true
    exit 1
  fi
  if [ "$(date +%s%3N)" -ge "$DEADLINE_MS" ]; then
    echo "FORGE_READY never appeared within ${READY_TIMEOUT}s" >&2
    sed -n '1,200p' "$LOG" >&2 || true
    exit 1
  fi
  sleep 0.25
done

sleep "$IDLE"

if [ -n "${FORGE_SCREENSHOT:-}" ]; then
  mkdir -p "$(dirname "$FORGE_SCREENSHOT")"
  if import -window root "$FORGE_SCREENSHOT" 2>/dev/null; then
    echo "screenshot=$FORGE_SCREENSHOT"
  else
    echo "screenshot=failed:$FORGE_SCREENSHOT"
  fi
fi

descendants() {
  local parent=$1
  local child
  for child in $(pgrep -P "$parent" 2>/dev/null || true); do
    echo "$child"
    descendants "$child"
  done
}

# Re-check that the measured app is still the one we launched.
if ! kill -0 "$APP" 2>/dev/null; then
  echo "app exited during the idle window" >&2
  sed -n '1,200p' "$LOG" >&2 || true
  exit 1
fi

PIDS="$APP $(descendants "$APP" | tr '\n' ' ')"
PSS_KB=0
RSS_KB=0
PROCESS_LINES=""
for pid in $PIDS; do
  [ -r "/proc/$pid/status" ] || continue
  COMM=$(awk '/^Name:/ {print $2}' "/proc/$pid/status")
  RSS=$(awk '/^VmRSS:/ {print $2}' "/proc/$pid/status")
  PSS=$(awk '/^Pss:/ {print $2}' "/proc/$pid/smaps_rollup" 2>/dev/null || true)
  RSS=${RSS:-0}
  PSS=${PSS:-0}
  PSS_KB=$((PSS_KB + PSS))
  RSS_KB=$((RSS_KB + RSS))
  PROCESS_LINES="${PROCESS_LINES}${pid}:${COMM}:pss=${PSS}kb:rss=${RSS}kb "
done

echo "cold_start_ms=$READY_WALL_MS"
echo "forge_reported_ready_ms=$READY_MS"
echo "idle_pss_mb=$(awk "BEGIN {printf \"%.1f\", $PSS_KB/1024}")"
echo "idle_rss_mb=$(awk "BEGIN {printf \"%.1f\", $RSS_KB/1024}")"
echo "process_count=$(echo "$PIDS" | wc -w)"
echo "processes=$PROCESS_LINES"
echo "wall_s_including_idle=$(( ( $(date +%s%3N) - START_MS ) / 1000 ))"
echo "idle_seconds=$IDLE"
echo "exe=$EXE"
echo "workspace=$WORKSPACE"
