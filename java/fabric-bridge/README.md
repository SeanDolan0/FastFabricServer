# FastFabricServer Java 25 Fabric Bridge (M0)

Standalone Fabric Loader `0.20.1` + Sponge Mixin `0.17.5+mixin.0.8.7` bridge for
unobfuscated Minecraft `26.4.1` (`official` namespace, no intermediary, no TinyRemapper,
no Mojang bytes, no Gradle).

## Artifacts

`./build.sh` compiles with `javac --release 25` into `${FFS_JAVA_BUILD_DIR:-/tmp/ffs-java-bridge-build}`
(never inside git) and produces two strictly separated JARs:

- **`launcher.jar`** (MUST be on `-cp`):
  - `LoaderMain`: saves the real stdout file descriptor, redirects `System.out`, `System.err`,
    Fabric `Log`, and `java.util.logging` into JSON `log` events, and serves line-delimited
    JSON IPC (`boot`, `ping`, `call_test_hook`, `shutdown`).
  - `HorizonGameProvider`: custom `GameProvider` (`-Dfabric.skipMcProvider=true`) that keeps
    `bridge.jar` out of the parent classpath and unlocks it into `KnotClassLoader`.
- **`bridge.jar`** (MUST stay OFF `-cp`):
  - `FabricHost`: Knot-loaded facade with zero compile-time dependency on `launcher.jar`.
  - `BridgeTestTarget`: Mixin target class (`echo(String)` returns `"bridge:" + input` unless mutated).

## Build & Test

```bash
source /path/to/env.sh
./build.sh --with-test-mod
python3 ./test_m0.py
```

`test_m0.py` builds everything into a temporary directory, verifies `bridge.jar` is absent
from `-cp`, boots with the Jar-in-Jar + Sponge Mixin test mod, checks empty-mods unmutated
behavior, checks the `-cp` isolation guard, verifies zero remap cache creation, and confirms
clean exit `0`.
