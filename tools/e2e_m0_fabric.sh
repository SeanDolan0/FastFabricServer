#!/usr/bin/env bash
set -euo pipefail

# End-to-end M0 Fabric integration test against the real headless dedicated server binary:
#   Case A: Empty mods/ -> zero JVM spawned, reaches "Done (", clean stop, exit 0, 0 orphans.
#   Case B: mods/m0-test-mod.jar -> boots Fabric Loader 0.20.1 on MC 26.4.1 with zero remap cache,
#           fires preLaunch/main/server, loads nested JiJ (nested_count=1), reaches "Done (",
#           clean stop, exit 0, zero orphan java processes.
#   Case C: Real JVM Mixin verification hook (call_test_hook mutated=true) via horizon-fabric test.

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN="${HORIZON_CLIENT_BIN:-$REPO_ROOT/target/fast/horizon-client}"
RESOURCES="${HORIZON_RESOURCES:-$REPO_ROOT/.local/horizon-client/26.4.1}"
RUNTIME_DIR="${FFS_FABRIC_RUNTIME_DIR:-${FABRIC_TEST_DIR:-}/runtime}"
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
if [[ -z "$RUNTIME_DIR" || ! -d "$RUNTIME_DIR" ]]; then
  echo "error: Fabric runtime dir not found (set FFS_FABRIC_RUNTIME_DIR or FABRIC_TEST_DIR): $RUNTIME_DIR" >&2
  exit 1
fi

WORK="$(mktemp -d -t ffs-e2e-m0-XXXXXX)"
BRIDGE_OUT="$WORK/bridge"
cleanup_all() {
  if [[ "${KEEP_E2E_DIR:-0}" -ne 1 ]]; then
    rm -rf "$WORK"
  else
    echo "kept e2e dir: $WORK" >&2
  fi
}
trap cleanup_all EXIT INT TERM

echo "=== Build java/fabric-bridge (with test mod) into $BRIDGE_OUT ==="
"$REPO_ROOT/java/fabric-bridge/build.sh" --with-test-mod --out "$BRIDGE_OUT"

run_case() {
  local name="$1"
  local with_mod="$2"
  local scratch="$WORK/$name"
  local server_dir="$scratch/server"
  local log="$scratch/server.log"
  local fifo="$scratch/stdin.fifo"
  mkdir -p "$server_dir/mods" \
    "$scratch/horizon-home" \
    "$scratch/launcher-home" \
    "$scratch/xdg-data" \
    "$scratch/xdg-config"
  mkfifo "$fifo"

  if [[ "$with_mod" -eq 1 ]]; then
    cp "$BRIDGE_OUT/mods/m0-test-mod.jar" "$server_dir/mods/m0-test-mod.jar"
  fi

  local port
  port="$(python3 - <<'PY'
import socket
with socket.socket() as s:
    s.bind(("127.0.0.1", 0))
    print(s.getsockname()[1])
PY
)"

  cat > "$server_dir/eula.txt" <<'EOF'
eula=true
EOF
  cat > "$server_dir/server.properties" <<EOF
server-ip=127.0.0.1
server-port=$port
online-mode=false
level-type=minecraft:flat
spawn-protection=0
view-distance=2
simulation-distance=2
EOF

  echo "=== Case $name (with_mod=$with_mod, port=$port) ==="
  (
    cd "$server_dir"
    exec env \
      HORIZON_HOME="$scratch/horizon-home" \
      HORIZON_LAUNCHER_HOME="$scratch/launcher-home" \
      XDG_DATA_HOME="$scratch/xdg-data" \
      XDG_CONFIG_HOME="$scratch/xdg-config" \
      HORIZON_NO_AUDIO=1 \
      HORIZON_LAUNCHER_NO_SELF_UPDATE=1 \
      FFS_JAVA_BRIDGE_DIR="$BRIDGE_OUT" \
      FFS_FABRIC_RUNTIME_DIR="$RUNTIME_DIR" \
      JAVA_HOME="${JAVA_HOME:-}" \
      "$BIN" --resources "$RESOURCES" --game-dir "$server_dir" --dedicated --nogui \
      <"$fifo" >"$log" 2>&1
  ) &
  local server_pid=$!

  exec 3>"$fifo"
  local start_ts now_ts done_line=""
  start_ts="$(date +%s)"
  while true; do
    if ! kill -0 "$server_pid" 2>/dev/null; then
      exec 3>&- || true
      wait "$server_pid" || true
      echo "error [$name]: server exited before 'Done ('" >&2
      tail -n 60 "$log" >&2 || true
      exit 1
    fi
    if done_line="$(grep -m1 'Done (' "$log" 2>/dev/null)"; then
      break
    fi
    now_ts="$(date +%s)"
    if (( now_ts - start_ts >= TIMEOUT_SECS )); then
      exec 3>&- || true
      kill -TERM "$server_pid" 2>/dev/null || true
      echo "error [$name]: timed out waiting for 'Done ('" >&2
      tail -n 60 "$log" >&2 || true
      exit 1
    fi
    sleep 0.25
  done
  echo "[$name] reached: $done_line"

  # Check whether a Fabric JVM child is running right now (before stop).
  local java_children
  java_children="$(pgrep -P "$server_pid" -a java || true)"
  if [[ "$with_mod" -eq 0 && -n "$java_children" ]]; then
    echo "error [$name]: expected ZERO java child processes for empty mods/, found:" >&2
    echo "$java_children" >&2
    exec 3>&- || true
    kill -TERM "$server_pid" 2>/dev/null || true
    exit 1
  fi
  if [[ "$with_mod" -eq 1 && -z "$java_children" ]]; then
    echo "error [$name]: expected running Fabric java child process, found none" >&2
    tail -n 60 "$log" >&2 || true
    exec 3>&- || true
    kill -TERM "$server_pid" 2>/dev/null || true
    exit 1
  fi

  echo "stop" >&3
  exec 3>&-

  local stop_ts
  stop_ts="$(date +%s)"
  while kill -0 "$server_pid" 2>/dev/null; do
    now_ts="$(date +%s)"
    if (( now_ts - stop_ts >= STOP_TIMEOUT_SECS )); then
      kill -KILL "$server_pid" 2>/dev/null || true
      echo "error [$name]: did not stop within ${STOP_TIMEOUT_SECS}s" >&2
      tail -n 60 "$log" >&2 || true
      exit 1
    fi
    sleep 0.2
  done

  local exit_code=0
  wait "$server_pid" || exit_code=$?
  if [[ "$exit_code" -ne 0 ]]; then
    echo "error [$name]: server exited with $exit_code (expected 0)" >&2
    tail -n 60 "$log" >&2 || true
    exit 1
  fi

  local orphans
  orphans="$(pgrep -af -- "$scratch" || true)"
  if [[ -n "$orphans" ]]; then
    echo "error [$name]: orphan processes remain:" >&2
    echo "$orphans" >&2
    exit 1
  fi

  if [[ "$with_mod" -eq 0 ]]; then
    if grep -q '\[Fabric' "$log"; then
      echo "error [$name]: unexpected Fabric activity on empty mods/" >&2
      grep '\[Fabric' "$log" >&2 || true
      exit 1
    fi
    echo "[$name] PASS: 0 JVMs spawned, exit=0, orphans=0"
  else
    grep -q 'Loading Minecraft 26.4.1 with Fabric Loader 0.20.1' "$log" || {
      echo "error [$name]: missing Fabric Loader banner" >&2
      cat "$log" >&2
      exit 1
    }
    grep -q '\[Fabric/mod\] loaded ffs_m0_testmod .* (nested_count=1)' "$log" || {
      echo "error [$name]: missing nested_count=1 mod_loaded event" >&2
      grep '\[Fabric' "$log" >&2 || true
      exit 1
    }
    for stage in preLaunch main server; do
      grep -q "\[Fabric/entrypoint\] $stage ffs_m0_testmod " "$log" || {
        echo "error [$name]: missing $stage entrypoint event" >&2
        grep '\[Fabric' "$log" >&2 || true
        exit 1
      }
    done
    if find "$server_dir" -path '*remappedJars*' -o -name '*intermediary*' | grep -q .; then
      echo "error [$name]: unexpected remap cache created!" >&2
      find "$server_dir" -path '*remappedJars*' -o -name '*intermediary*' >&2
      exit 1
    fi
    echo "[$name] PASS: banner, preLaunch/main/server, nested_count=1, 0 remap cache, exit=0, orphans=0"
  fi
}

run_case "empty-mods" 0
run_case "test-mod" 1

echo "=== Case C: real JVM Mixin mutation hook via horizon-fabric ==="
(
  cd "$REPO_ROOT"
  FFS_JAVA_BRIDGE_DIR="$BRIDGE_OUT" \
  FFS_FABRIC_RUNTIME_DIR="$RUNTIME_DIR" \
  CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-4}" \
  cargo test --locked -p horizon-fabric real_jvm_bridge_end_to_end_when_configured -- --nocapture
)

echo "=== E2E M0 FABRIC: ALL CASES PASSED ==="
