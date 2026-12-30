#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

WITH_TEST_MOD=0
OUT_DIR="${FFS_JAVA_BUILD_DIR:-/tmp/ffs-java-bridge-build}"
RUNTIME_DIR="${FFS_FABRIC_RUNTIME_DIR:-}"
MC_LIBS_DIR="${FFS_MC_LIBS_DIR:-}"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --with-test-mod)
      WITH_TEST_MOD=1
      shift
      ;;
    --out)
      OUT_DIR="$2"
      shift 2
      ;;
    --runtime-dir)
      RUNTIME_DIR="$2"
      shift 2
      ;;
    --mc-libs-dir)
      MC_LIBS_DIR="$2"
      shift 2
      ;;
    -h|--help)
      cat <<EOF
Usage: build.sh [--out <dir>] [--runtime-dir <dir>] [--mc-libs-dir <dir>] [--with-test-mod]

Compiles the Java 25 Fabric bridge into two separate JARs:
  <out>/launcher.jar  (placed on -cp)
  <out>/bridge.jar    (MUST stay off -cp; unlocked into KnotClassLoader; includes clean-room facade)

With --with-test-mod, also builds the M0 E2E fixture mod into:
  <out>/mods/m0-test-mod.jar (embedding META-INF/jars/nested-lib.jar)
EOF
      exit 0
      ;;
    *)
      echo "Unknown argument: $1" >&2
      exit 2
      ;;
  esac
done

if [[ -z "$MC_LIBS_DIR" && -n "${MC_DIR:-}" && -d "${MC_DIR}/libraries" ]]; then
  MC_LIBS_DIR="${MC_DIR}/libraries"
fi

DFU_JAR="${FFS_DFU_JAR:-}"
BRIGADIER_JAR="${FFS_BRIGADIER_JAR:-}"
if [[ -z "$DFU_JAR" && -n "$MC_LIBS_DIR" ]]; then
  DFU_JAR="$(find "$MC_LIBS_DIR/com/mojang/datafixerupper" -name 'datafixerupper-11.0.22.jar' -print -quit 2>/dev/null || true)"
fi
if [[ -z "$BRIGADIER_JAR" && -n "$MC_LIBS_DIR" ]]; then
  BRIGADIER_JAR="$(find "$MC_LIBS_DIR/com/mojang/brigadier" -name 'brigadier-1.3.11.jar' -print -quit 2>/dev/null || true)"
fi

if [[ -z "$RUNTIME_DIR" ]]; then
  if [[ -n "${FABRIC_TEST_DIR:-}" && -d "${FABRIC_TEST_DIR}/runtime" ]]; then
    RUNTIME_DIR="${FABRIC_TEST_DIR}/runtime"
  elif [[ -n "${FFS_ROOT:-}" && -d "${FFS_ROOT}/.local/fabric-test/runtime" ]]; then
    RUNTIME_DIR="${FFS_ROOT}/.local/fabric-test/runtime"
  else
    CANDIDATE="$(cd "$SCRIPT_DIR/../../.." && pwd)/.local/fabric-test/runtime"
    if [[ -d "$CANDIDATE" ]]; then
      RUNTIME_DIR="$CANDIDATE"
    fi
  fi
fi

if [[ -z "$RUNTIME_DIR" || ! -d "$RUNTIME_DIR" ]]; then
  echo "ERROR: Fabric runtime JAR directory not found. Set FFS_FABRIC_RUNTIME_DIR or pass --runtime-dir." >&2
  exit 1
fi

JAVAC="${JAVA_HOME:+$JAVA_HOME/bin/}javac"
JAR_TOOL="${JAVA_HOME:+$JAVA_HOME/bin/}jar"

if ! command -v "$JAVAC" >/dev/null 2>&1; then
  echo "ERROR: javac not found (JAVA_HOME=${JAVA_HOME:-unset})." >&2
  exit 1
fi

RUNTIME_CP=""
for j in "$RUNTIME_DIR"/*.jar; do
  [[ -f "$j" ]] || continue
  if [[ -z "$RUNTIME_CP" ]]; then
    RUNTIME_CP="$j"
  else
    RUNTIME_CP="${RUNTIME_CP}:$j"
  fi
done

if [[ -z "$RUNTIME_CP" ]]; then
  echo "ERROR: No runtime JARs found in $RUNTIME_DIR" >&2
  exit 1
fi

rm -rf "$OUT_DIR"
mkdir -p "$OUT_DIR/classes/launcher" "$OUT_DIR/classes/bridge"

# 1. Compile launcher.jar (runs on -cp; zero dependency on bridge.jar)
mapfile -t LAUNCHER_SRCS < <(find "$SCRIPT_DIR/launcher" -name '*.java' | sort)
"$JAVAC" --release 25 -encoding UTF-8 -Xlint:all -cp "$RUNTIME_CP" \
  -d "$OUT_DIR/classes/launcher" "${LAUNCHER_SRCS[@]}"
cp -r "$SCRIPT_DIR/launcher/META-INF" "$OUT_DIR/classes/launcher/"
"$JAR_TOOL" --create --file "$OUT_DIR/launcher.jar" -C "$OUT_DIR/classes/launcher" .

# 2. Compile bridge.jar (MUST stay off -cp; zero dependency on launcher.jar)
# Includes clean-room official-named net.minecraft.* facade classes.
if [[ -z "$DFU_JAR" || ! -f "$DFU_JAR" ]]; then
  echo "ERROR: datafixerupper-11.0.22.jar not found. Set MC_DIR, FFS_MC_LIBS_DIR, or FFS_DFU_JAR." >&2
  exit 1
fi
if [[ -z "$BRIGADIER_JAR" || ! -f "$BRIGADIER_JAR" ]]; then
  echo "ERROR: brigadier-1.3.11.jar not found. Set MC_DIR, FFS_MC_LIBS_DIR, or FFS_BRIGADIER_JAR." >&2
  exit 1
fi
FACADE_CP="${RUNTIME_CP}:$DFU_JAR:$BRIGADIER_JAR"

# Add open-source MC runtime libraries required by networking/registry facades when present.
if [[ -n "$MC_LIBS_DIR" && -d "$MC_LIBS_DIR" ]]; then
  for rel in \
    "com/mojang/authlib/13.0.85/authlib-13.0.85.jar" \
    "com/google/guava/guava/33.8.0-jre/guava-33.8.0-jre.jar" \
    "com/google/code/gson/gson/2.15.0/gson-2.15.0.jar" \
    "it/unimi/dsi/fastutil/8.5.19/fastutil-8.5.19.jar" \
    "io/netty/netty-buffer/4.2.19.Final/netty-buffer-4.2.19.Final.jar" \
    "io/netty/netty-codec-base/4.2.19.Final/netty-codec-base-4.2.19.Final.jar" \
    "io/netty/netty-common/4.2.19.Final/netty-common-4.2.19.Final.jar" \
    "io/netty/netty-handler/4.2.19.Final/netty-handler-4.2.19.Final.jar" \
    "io/netty/netty-resolver/4.2.19.Final/netty-resolver-4.2.19.Final.jar" \
    "io/netty/netty-transport/4.2.19.Final/netty-transport-4.2.19.Final.jar" \
    "org/slf4j/slf4j-api/2.0.20/slf4j-api-2.0.20.jar" \
    "org/jspecify/jspecify/1.0.1/jspecify-1.0.1.jar"; do
    jar_path="$MC_LIBS_DIR/$rel"
    if [[ ! -f "$jar_path" ]]; then
      echo "ERROR: Required open-source MC library missing: $jar_path" >&2
      exit 1
    fi
    FACADE_CP="${FACADE_CP}:$jar_path"
  done
fi

mapfile -t BRIDGE_SRCS < <(find "$SCRIPT_DIR/bridge" "$SCRIPT_DIR/facade" -name '*.java' | sort)
"$JAVAC" --release 25 -encoding UTF-8 -g -Xlint:all -cp "$FACADE_CP" \
  -d "$OUT_DIR/classes/bridge" "${BRIDGE_SRCS[@]}"
"$JAR_TOOL" --create --file "$OUT_DIR/bridge.jar" -C "$OUT_DIR/classes/bridge" .

echo "Built: $OUT_DIR/launcher.jar"
echo "Built: $OUT_DIR/bridge.jar"

# 3. Optional M0 test mod with Jar-in-Jar nested library and Mixin
if [[ "$WITH_TEST_MOD" -eq 1 ]]; then
  mkdir -p "$OUT_DIR/classes/nested-lib" "$OUT_DIR/classes/test-mod" "$OUT_DIR/mods"

  mapfile -t NESTED_SRCS < <(find "$SCRIPT_DIR/test-mod/nested-lib" -name '*.java' | sort)
  "$JAVAC" --release 25 -encoding UTF-8 -Xlint:all \
    -d "$OUT_DIR/classes/nested-lib" "${NESTED_SRCS[@]}"
  cp "$SCRIPT_DIR/test-mod/nested-lib/fabric.mod.json" "$OUT_DIR/classes/nested-lib/"
  "$JAR_TOOL" --create --file "$OUT_DIR/nested-lib.jar" -C "$OUT_DIR/classes/nested-lib" .

  mapfile -t MOD_SRCS < <(find "$SCRIPT_DIR/test-mod/mod" -name '*.java' | sort)
  "$JAVAC" --release 25 -encoding UTF-8 -Xlint:all \
    -cp "${RUNTIME_CP}:$OUT_DIR/bridge.jar:$OUT_DIR/nested-lib.jar" \
    -d "$OUT_DIR/classes/test-mod" "${MOD_SRCS[@]}"
  cp "$SCRIPT_DIR/test-mod/mod/fabric.mod.json" "$OUT_DIR/classes/test-mod/"
  cp "$SCRIPT_DIR/test-mod/mod/testmod.mixins.json" "$OUT_DIR/classes/test-mod/"
  mkdir -p "$OUT_DIR/classes/test-mod/META-INF/jars"
  cp "$OUT_DIR/nested-lib.jar" "$OUT_DIR/classes/test-mod/META-INF/jars/nested-lib.jar"
  "$JAR_TOOL" --create --file "$OUT_DIR/mods/m0-test-mod.jar" -C "$OUT_DIR/classes/test-mod" .

  echo "Built: $OUT_DIR/mods/m0-test-mod.jar"
fi
