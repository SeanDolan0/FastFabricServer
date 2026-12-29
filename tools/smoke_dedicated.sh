#!/usr/bin/env bash
set -euo pipefail

# Isolated headless dedicated server smoke test.
# Boots horizon-client --dedicated --nogui inside a fresh mktemp -d scratch dir,
# waits for "Done (", sends "stop", verifies exit code 0 and zero orphan processes.

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN="${HORIZON_CLIENT_BIN:-$REPO_ROOT/target/fast/horizon-client}"
RESOURCES="${HORIZON_RESOURCES:-$REPO_ROOT/.local/horizon-client/26.4.1}"
TIMEOUT_SECS="${SMOKE_TIMEOUT_SECS:-180}"
STOP_TIMEOUT_SECS="${SMOKE_STOP_TIMEOUT_SECS:-30}"

if [[ ! -x "$BIN" ]]; then
  echo "error: horizon-client binary not found or not executable: $BIN" >&2
  exit 1
fi
if [[ ! -d "$RESOURCES" ]]; then
  echo "error: resources directory not found: $RESOURCES" >&2
  exit 1
fi

SCRATCH="$(mktemp -d -t ffs-smoke-dedicated-XXXXXX)"
SERVER_DIR="$SCRATCH/server"
LOG="$SCRATCH/server.log"
FIFO="$SCRATCH/stdin.fifo"
mkdir -p "$SERVER_DIR" \
  "$SCRATCH/horizon-home" \
  "$SCRATCH/launcher-home" \
  "$SCRATCH/xdg-data" \
  "$SCRATCH/xdg-config"
mkfifo "$FIFO"

SERVER_PID=""
FIFO_FD_OPEN=0

cleanup() {
  local rc=$?
  if [[ "$FIFO_FD_OPEN" -eq 1 ]]; then
    exec 3>&- || true
    FIFO_FD_OPEN=0
  fi
  if [[ -n "$SERVER_PID" ]] && kill -0 "$SERVER_PID" 2>/dev/null; then
    echo "cleanup: stopping lingering server pid $SERVER_PID" >&2
    kill -TERM "$SERVER_PID" 2>/dev/null || true
    for _ in $(seq 1 20); do
      kill -0 "$SERVER_PID" 2>/dev/null || break
      sleep 0.25
    done
    kill -KILL "$SERVER_PID" 2>/dev/null || true
    wait "$SERVER_PID" 2>/dev/null || true
  fi
  if [[ "$rc" -ne 0 && -f "$LOG" ]]; then
    echo "=== LAST 60 LOG LINES ($LOG) ===" >&2
    tail -n 60 "$LOG" >&2 || true
  fi
  if [[ "${KEEP_SMOKE_DIR:-0}" -ne 1 ]]; then
    rm -rf "$SCRATCH"
  else
    echo "kept scratch dir: $SCRATCH" >&2
  fi
  exit "$rc"
}
trap cleanup EXIT INT TERM

PORT="$(python3 - <<'PY'
import socket
with socket.socket() as s:
    s.bind(("127.0.0.1", 0))
    print(s.getsockname()[1])
PY
)"

cat > "$SERVER_DIR/eula.txt" <<'EOF'
eula=true
EOF

cat > "$SERVER_DIR/server.properties" <<EOF
server-ip=127.0.0.1
server-port=$PORT
online-mode=false
level-type=minecraft:flat
spawn-protection=0
view-distance=2
simulation-distance=2
EOF

echo "smoke: bin=$BIN"
echo "smoke: resources=$RESOURCES"
echo "smoke: scratch=$SCRATCH port=$PORT"

(
  cd "$SERVER_DIR"
  env \
    HORIZON_HOME="$SCRATCH/horizon-home" \
    HORIZON_LAUNCHER_HOME="$SCRATCH/launcher-home" \
    XDG_DATA_HOME="$SCRATCH/xdg-data" \
    XDG_CONFIG_HOME="$SCRATCH/xdg-config" \
    HORIZON_NO_AUDIO=1 \
    HORIZON_LAUNCHER_NO_SELF_UPDATE=1 \
    "$BIN" --resources "$RESOURCES" --game-dir "$SERVER_DIR" --dedicated --nogui \
    <"$FIFO" >"$LOG" 2>&1
) &
SERVER_PID=$!

# Keep stdin FIFO open for writing so the server doesn't see premature EOF.
exec 3>"$FIFO"
FIFO_FD_OPEN=1

DONE_LINE=""
START_TS="$(date +%s)"
while true; do
  if ! kill -0 "$SERVER_PID" 2>/dev/null; then
    wait "$SERVER_PID" || true
    echo "error: server exited before reaching 'Done ('" >&2
    exit 1
  fi
  if DONE_LINE="$(grep -m1 'Done (' "$LOG" 2>/dev/null)"; then
    break
  fi
  NOW_TS="$(date +%s)"
  if (( NOW_TS - START_TS >= TIMEOUT_SECS )); then
    echo "error: timed out after ${TIMEOUT_SECS}s waiting for 'Done ('" >&2
    exit 1
  fi
  sleep 0.5
done

echo "smoke: reached $DONE_LINE"

echo "stop" >&3
exec 3>&-
FIFO_FD_OPEN=0

STOP_TS="$(date +%s)"
while kill -0 "$SERVER_PID" 2>/dev/null; do
  NOW_TS="$(date +%s)"
  if (( NOW_TS - STOP_TS >= STOP_TIMEOUT_SECS )); then
    echo "error: server did not stop within ${STOP_TIMEOUT_SECS}s after 'stop'" >&2
    exit 1
  fi
  sleep 0.25
done

set +e
wait "$SERVER_PID"
EXIT_CODE=$?
set -e
SERVER_PID=""

if [[ "$EXIT_CODE" -ne 0 ]]; then
  echo "error: server exited with code $EXIT_CODE (expected 0)" >&2
  exit 1
fi

# Verify no lingering child processes from this scratch dir remain.
ORPHANS="$(pgrep -af -- "$SCRATCH" || true)"
if [[ -n "$ORPHANS" ]]; then
  echo "error: orphan processes remain for $SCRATCH:" >&2
  echo "$ORPHANS" >&2
  exit 1
fi

echo "smoke: PASS (exit=0, orphans=0)"
