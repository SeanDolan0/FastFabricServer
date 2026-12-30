# FastFabricServer Progress

Base upstream commit: `horizon-rust/horizon` @ `50d13cbcdd0aa4aaa68302c60c0ecd958b2c7bdf` (Minecraft `26.4.1`, protocol `779`, DV `5141`, Java `25`).
Fork: `SeanDolan0/FastFabricServer` (`origin`). Never push or PR to `upstream`.

## Phase 0 — Environment & Repo Setup
- [x] Migrate repo to native Linux ext4 (`~/Projects/FastFabricServer`, excluding `horizon/target/`)
- [x] Verify pre-staged `26.4.1` server/client JARs, Fabric Loader `0.20.1` meta, Fabric API `0.170.1+26.4.1`, and 7 runtime JARs
- [x] Install JDK 25 (`jdk25-openjdk 25.0.5.1`) and `mold 3.0.0`
- [x] Fork `horizon-rust/horizon` to `SeanDolan0/FastFabricServer`, disable push on `upstream`, enable `core.hooksPath .githooks`
- [x] Create local `env.sh`

## Bootstrap (`chore/baseline-bootstrap`, PR #9, `1a716e65c2`)
- [x] Build baseline `horizon-prepare`, `horizon-server`, and headless `horizon-client` (`--profile fast`)
- [x] Run `horizon-prepare --prepare`, `sounds`, and `--check` for `26.4.1` (11 SHA-1-pinned Linux native JARs overlaid from `.local/mc-linux-libs/`)
- [x] Add `tools/smoke_dedicated.sh` and verify clean isolated boot (`Done (0.751s)!`) + `stop` exit 0, 0 orphans
- [x] Add scoped `java/fabric-bridge/` `.java` allowlist to `tools/check_public_tree.py`
- [x] Scope `tools/check_public_tree.py --pre-push` to new commits (avoid full-history fetches on blob-less clones; `0.07s`)
- [x] Add `env.sh.example` and `PROGRESS.md`

## Milestone M0 — Fabric Loader Bridge & Mod Metadata (**EXIT GATE GREEN**)
- [x] PR #1 (`75ed41c8b1`) — `crates/horizon-fabric-mods/` (`fabric.mod.json` schema 1, Fabric version predicates, recursive JiJ ≤ 4, loader classifier, dependency resolver)
- [x] PR #2 (`87649ab367`) — `crates/horizon-fabric/` runtime cache manager, JSON-lines IPC client, and JVM sidecar host
- [x] PR #8 (`89d30d5f4b`) — neutral `horizon_hooks::fabric::{ExternalSidecar, ConfigHandshakeSession}` extension point
- [x] PR #11 (`be3778c97f`) — standalone Java 25 `java/fabric-bridge/` (`launcher.jar` on `-cp`, `bridge.jar` unlocked into `KnotClassLoader`, stdout/stderr redirect, test mod w/ real Mixin + JiJ)
- [x] PR #12 (`8bdb3c16cf`) — `horizon_fabric::sidecar::register()` adapter + bounded `reassembled_queue`
- [x] PR #15 (`0e6b8f3028`) — wire Fabric sidecar startup/shutdown into headless dedicated server + `tools/e2e_m0_fabric.sh` (Case A `empty-mods`: `Done (0.875s)!` / 0 JVMs; Case B `test-mod`: `Done (1.032s)!` / banner / `preLaunch`+`main`+`server` / `nested_count=1` / 0 remap cache / 0 orphans; Case C: real Mixin mutation hook `0.28s`)

## Milestone M1 — Fabric Core Hooks, Registry, Protobuf IPC & 5/5 Core API Modules (**EXIT GATE GREEN**)
- [x] PR #3 (`8f1a9c4f32`) — `RegistryStore`, `RegistryAttributes`, bijective raw IDs, snapshots (`OPTIONAL` = wire bit `0`)
- [x] PR #5 (`f3efb47928`) — `proto/fabric_bridge.proto`, `prost` framing (`MAX_FRAME_BYTES = 16 MiB`), re-entrancy guards
- [x] PR #14 (`c3591d0943`) — clean-room SPDX-tagged `official`-named `net.minecraft.*` façade + real `fabric-api-base 2.2.0`
- [x] PR #16 (`5040f5e401`) — real `fabric-command-api-v2 4.0.6` (`classTweaker v1 official`, Brigadier mixins, `/modcmd` execution)
- [x] PR #20 (`47b5f885dd`) — real `fabric-lifecycle-events-v1 4.1.16` (16/16 mixins, `EntityLoadData`, `javac -g` `@Local`, 13/13 lifecycle events)
- [x] PR #21 (`dc3ce1ec77`) — real `fabric-networking-api-v1 6.4.11` (27/27 mixins, interface injections, `PayloadTypeRegistry`, `ServerPlayNetworking`/`ServerConfigurationNetworking`)
- [x] PR #22 (`cacc67944b`) — real `fabric-registry-sync-v0 8.1.17` (all **5/5 core Fabric API `0.170.1+26.4.1` modules** green together, `FabricRegistry` injection, `SYNCHRONIZED_REGISTRIES`/`NETWORKABLE_REGISTRIES`, `ffs_m1:ruby` bijection, `RegistryAttributeHolder` `SYNCED`+`OPTIONAL`, zero remap cache)
- [x] PR #23 (`4d1bae8329`) — zero-dependency Java 25 `ProtoIpc.java` matching `proto/fabric_bridge.proto` byte-for-byte vs `protoc 36.2` on 20/20 `Envelope` variants

## Milestone M2 — Fabric Handshake & Modded Client Compatibility (**LIVE TCP VERIFIED**)
- [x] PR #4 (`f106f447a2`) — Fabric `26.4.1` wire codecs & bounded `fabric:split` reassembler (`SAFE_S2C_SPLIT_SIZE = 1 MiB`, `SAFE_C2S_SPLIT_SIZE = 32 KiB - 1`)
- [x] PR #6 (`cca5d17320`) — sans-IO `FabricHandshakeState` & `PayloadRegistrar`
- [x] PR #7 (`e762aff437`) — FIFO `reassembled_queue` & `PingResponse` tag cleanup
- [x] PR #10 (`9110b76d38`) — `horizon-protocol` Fabric handshake channel phase/direction/size guards
- [x] PR #18 (`5594c9db33`) — zero-dep Python 3 protocol-`779` client `tools/e2e_m2_protocol.py` (5/5 mock self-tests incl. split > `MAX_FRAME` & zlib)
- [x] PR #24 (`91d335839b`) — live wiring into `crates/horizon-client/src/lan/` (`announced_channels.rs` `8_192`/`128`, `config_payloads.rs`, `conn.rs`)
- [x] Live TCP E2E (`chore/m2-live-e2e-and-progress`): fixed MC `26.4.1` deferred compression timing (enable after `LoginAcknowledged`) + informational config packet IDs in `tools/e2e_m2_protocol.py`; verified live against rebuilt `target/fast/horizon-client`:
  - `empty-mods` / `vanilla`: `finished=True ping=False versions=[] channels=[]` (0 JVMs, exit 0, 0 orphans)
  - `m0-test-mod.jar` / `fabric` (`--allow-empty-sync`): `finished=True ping=True versions=[1] channels=['c:register', 'c:version', 'fabric:registry/sync', 'fabric:registry/sync/complete']` (1 JVM, exit 0, 0 orphans)
  - `m0-test-mod.jar` / `vanilla`: `finished=True ping=True versions=[1] channels=['c:register', 'c:version', 'fabric:registry/sync', 'fabric:registry/sync/complete']` (1 JVM, exit 0, 0 orphans)

## Milestone M3 — Hardening, Protobuf Live IPC, Batch Ring, Fabric API Expansion & Benchmarking
- [x] PR #13 (`c830265b48`) — deterministic sidecar restart circuit breaker (`Closed`/`Open`/`HalfOpen`, sliding window, capped backoff)
- [x] PR #17 (`e1f836e945`) — `SupervisedHost` crash-restart supervisor composing `FabricHost` + `CircuitBreaker`
- [x] PR #19 (`47b26cd259`) — zero-dep `tools/bench_mspt_rss.py` startup, process-tree RSS, and shutdown benchmark harness
- [x] PR #25 (`5378fa515d`) — fix MC `26.4.1` deferred compression & informational config packets in `tools/e2e_m2_protocol.py` + live TCP verification
- [x] PR #26 (`52ef5cb4a0`) — `crates/horizon-fabric-mods/src/report.rs` Mixin/classTweaker compatibility analyzer
- [x] PR #27 (`4885b288fc`) — Java 25 `-Dhorizon.fabric.ipc=proto` binary Protobuf mode & live `RegistryQueryRequest` handler
- [x] PR #28 (`169e9267ee`) — Rust `IpcTransport::{Json,Proto}`, `ProtoIpcClient`, `FabricHost::query_registries`, `FFS_FABRIC_IPC=proto|json`
- [x] PR #29 (`d61cec5a96`) — Panama FFM-compatible binary SPSC `FFSRING1` batch ring buffer (`crates/horizon-fabric/src/batch_ring.rs`)
- [x] PR #30 (`c017290418`) — zero-dep `horizon-fabric-compat` CLI binary
- [x] PR #31 (`52751c217f`) — forward `FFS_FABRIC_EXTRA_CP`/`FFS_FABRIC_KNOT_LIBS` + live Rust↔Java 25 Protobuf registry E2E test
- [x] PR #32 (`3601c146bc`) — file-backed `FFSRING1` `RingFile` + real cross-process Rust↔Java 25 Panama FFM `MemorySegment` interop test
- [x] PR #33 (`59b8add5bf`) — Fabric API `0.170.1+26.4.1` Batch 1 (**11/38 server modules green**)
- [x] PR #34 (`adbec11536`) — Fabric API `0.170.1+26.4.1` Batch 2 (**14/38 server modules green**)
- [x] PR #35 (`3c191d86fd`) — keystone `fabric-resource-loader-v1`/`v0` (**16/38 server modules green**, unblocking 6+ downstream modules)
- [x] Live `FFS_FABRIC_IPC=proto` TCP Proof (`chore/m3-live-proto-tcp-and-progress`) against rebuilt `target/fast/horizon-client` (251M) — **5/5 PASSED** (13s, all exit 0, 0 orphans):
  1. `empty-mods` / `vanilla`: `finished=True ping=False versions=[] channels=[]` (0 JVMs)
  2. `m0-test-mod` / `fabric` (`--allow-empty-sync`): `finished=True ping=True versions=[1] channels=['c:register', 'c:version', 'fabric:registry/sync', 'fabric:registry/sync/complete']` (1 JVM)
  3. `m0-test-mod` / `vanilla`: `finished=True ping=True versions=[1] channels=[...]` (1 JVM)
  4. 5 core Fabric API modules + non-`OPTIONAL` `ffs_m1:ruby_req` / `vanilla`: **`rejected as expected (this server requires Fabric mods for registries: minecraft:item)`** over real TCP!
  5. 5 core Fabric API modules + non-`OPTIONAL` `ffs_m1:ruby_req` / `fabric`: **`finished=True ping=True versions=[1] channels=[...] registries=['minecraft:item'] splits=0 sync_complete=True`** over real TCP!
- [x] PR #36 (`d168208627`) — integrate `CircuitBreaker` + `HealthSnapshot` into `FabricSidecar`
- [x] PR #37 (`5afacaf0f1`) — record PRs #25–#35, Vanilla `26.4.1` benchmarks, and 5/5 live `FFS_FABRIC_IPC=proto` TCP proof
- [x] PR #38 (`9ac0a35602`) — Fabric API `0.170.1+26.4.1` Batch 3 (`advancement-api-v1`, `creative-tab-api-v1`, `loot-api-v3`; **19/38 server modules green**)
- [x] PR #39 (`c1d8677f78`) — default `FabricSidecarOptions` / `FFS_FABRIC_IPC` to **`IpcTransport::Proto`** (keeping `json` fallback)
- [x] PR #40 (`f54ac35fc8`) — Fabric API `0.170.1+26.4.1` Batch 4 (`menu-api-v1`, `dimensions-v1`, `serialization-api-v1`; **22/38 (58%) server modules green across 13 suites**)
- [ ] Fabric API `0.170.1+26.4.1` Batch 5+ (`tag-api-v1`, `events-interaction-v0`, `entity-events-v1`, `recipe-api-v1` → 26+/38 server modules)
- [ ] Real third-party server mod testing (Lithium / FerriteCore / Carpet / etc.)
- [ ] Live MSPT & multi-player benchmarks vs vanilla / Fabric+Lithium

## Apples-to-Apples Baseline Benchmarks (`tools/bench_mspt_rss.py`, `--repeat 2 --steady-secs 3.0`)
| Config | Runs | Startup (ms) | Steady RSS (MiB) | Peak RSS (MiB) | Child Procs | Shutdown (ms) | Orphans |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Horizon (empty mods/) | 2 | 912.8 | 401.0 | 497.7 | 0 | 113.7 | 0 |
| Horizon (+ M0 Fabric test mod) | 2 | 1126.0 | 508.8 | 589.2 | 1 | 139.1 | 0 |
| Horizon (+ M0 Fabric mod, `proto`) | 2 | 1166.1 | 545.4 | 641.8 | 1 | 163.9 | 0 |
| **Horizon (+ 5 core Fabric API + `ruby_req`, `proto`)** | 2 | **1531.5** | **613.6** | **691.6** | 1 | **138.8** | 0 |
| Vanilla 26.4.1 server.jar | 2 | 7704.9 | 966.0 | 991.7 | 1 | 465.1 | 0 |

- **Horizon (+ M0 Fabric JVM) vs Vanilla `26.4.1`:** **6.8× faster startup** (`1126.0` vs `7704.9 ms`), **47.3% lower steady RSS** (`508.8` vs `966.0 MiB`), **40.6% lower peak RSS** (`589.2` vs `991.7 MiB`), **3.3× faster shutdown** (`139.1` vs `465.1 ms`).
- **Horizon (+ 5 core Fabric API + `ruby_req`, binary Protobuf) vs Vanilla `26.4.1`:** **5.0× faster startup** (`1531.5` vs `7704.9 ms`), **36.5% lower steady RSS** (`613.6` vs `966.0 MiB`), **30.3% lower peak RSS** (`691.6` vs `991.7 MiB`), **3.4× faster shutdown** (`138.8` vs `465.1 ms`).
- **Sidecar JVM delta (median, M0 vs empty):** startup **+213.2 ms**, steady RSS **+107.8 MiB**, peak RSS **+91.5 MiB**, shutdown **+25.4 ms**.
- **Incremental cost of 5 core Fabric API + live `RegistryQuery` over M0 (`proto`):** startup **+365.4 ms**, steady RSS **+68.2 MiB**, peak RSS **+49.8 MiB**.

## Repository Guardrails Confirmed @ `50d13cbc`
- **Layers (`tools/layers.json`):** `horizon-client` is `engine` (cannot depend on `platform`/`horizon`). `horizon-game` is `platform` (may depend on `engine` + `platform`). `horizon-server` is `horizon` (may depend on `platform` + `horizon` only). Put `horizon-fabric-mods` and `horizon-fabric` in `platform`.
- **Addresses (`tools/addresses.json`):** `meta.fabricmc.net` and `maven.fabricmc.net` are not in `homes` or `vanilla` (`meta.fabricmc.net` is legacy-allowed only in `launcher/src/loaders.rs`). Keep Fabric download URLs configurable in `platform` crates.
- **Public tree (`tools/check_public_tree.py`):** `.jar`, `.class`, `.jfr`, `.hprof`, `.local/`, `/com/mojang/`, and Mojang files remain strictly banned. Only original `java/fabric-bridge/**/*.java` (with `/net/minecraft/` allowed strictly under clean-room `java/fabric-bridge/facade/net/minecraft/`) are allowlisted.
