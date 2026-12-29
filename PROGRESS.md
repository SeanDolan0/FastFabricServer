# FastFabricServer Progress

Base upstream commit: `horizon-rust/horizon` @ `50d13cbcdd0aa4aaa68302c60c0ecd958b2c7bdf` (Minecraft `26.4.1`, protocol `779`, DV `5141`, Java `25`).
Fork: `SeanDolan0/FastFabricServer` (`origin`). Never push or PR to `upstream`.

## Phase 0 — Environment & Repo Setup
- [x] Migrate repo to native Linux ext4 (`/home/seand/Projects/FastFabricServer`, excluding `horizon/target/`)
- [x] Verify pre-staged `26.4.1` server/client JARs, Fabric Loader `0.20.1` meta, Fabric API `0.170.1+26.4.1`, and 7 runtime JARs
- [x] Install JDK 25 (`jdk25-openjdk 25.0.5.1`) and `mold 3.0.0`
- [x] Fork `horizon-rust/horizon` to `SeanDolan0/FastFabricServer`, disable push on `upstream`, enable `core.hooksPath .githooks`
- [x] Create local `env.sh`

## Bootstrap (`chore/baseline-bootstrap`)
- [x] Build baseline `horizon-prepare`, `horizon-server`, and headless `horizon-client` (`--profile fast`)
- [ ] Run `horizon-prepare --prepare` and `--check` for `26.4.1` (blocked on 11 `natives-linux` JARs missing from Windows `.minecraft/libraries`)
- [ ] Add `tools/smoke_dedicated.sh` and verify clean isolated boot + `Done (` + `stop` exit 0 (script added, awaiting prepared resources)
- [x] Add scoped `java/fabric-bridge/` `.java` allowlist to `tools/check_public_tree.py`
- [x] Scope `tools/check_public_tree.py --pre-push` to new commits (avoid full-history fetches on blob-less clones)
- [x] Add `env.sh.example` and `PROGRESS.md`
- [ ] Open PR to `origin/main` and pass review

## Milestone M0 — Fabric Loader Bridge & Mod Metadata
- [x] `feat/m0-fabric-mods` (PR #1, `75ed41c8b1`) — pure-Rust `crates/horizon-fabric-mods/` (`fabric.mod.json` schema 1, Fabric version predicates, recursive JiJ ≤ 4, loader classifier, dependency resolver)
- [ ] `feat/m0-java-bridge` — standalone Java 25 `java/fabric-bridge/` (verified locally; waiting on `check_public_tree.py` allowlist)
- [x] `feat/m0-fabric-host` (PR #2, `87649ab367`) — Rust `crates/horizon-fabric/` (runtime manager, JVM sidecar process supervisor, IPC framing/client, clean shutdown)
- [ ] `feat/m0-wire-and-e2e` — wire headless dedicated server startup/shutdown + automated E2E verification

## Milestone M1 — Fabric Core Hooks & Registry/Networking Plumbings
- [x] `feat/m1-registry-store` (PR #3, `8f1a9c4f32`) — `RegistryStore`, `RegistryAttributes`, bijective raw IDs, snapshots
- [x] `feat/m1-protobuf-ipc` (PR #5, `f3efb47928`) — `proto/fabric_bridge.proto`, `prost` framing, re-entrancy guards
- [ ] Lifecycle, command, and event bridge hooks
- [ ] Mod content overlay integration (`crates/horizon-client/src/mod_content.rs`)
- [ ] Custom payload limits & codec registration (`custom_payload.rs`, `announced_channels.rs`)

## Milestone M2 — Fabric Handshake & Modded Client Compatibility
- [x] `feat/m2-fabric-wire` (PR #4, `f106f447a2`) — Fabric `26.4.1` wire codecs & `fabric:split` reassembler
- [x] `feat/m2-handshake-router` (PR #6, `cca5d17320`) — sans-IO config handshake state machine & `PayloadRegistrar`
- [x] `feat/m2-handshake-queue` (PR #7, `e762aff437`) — FIFO `reassembled_queue` & `PingResponse` tag cleanup
- [ ] Config-phase Fabric detection (`minecraft:register`, ping `0xFAB71C`) in `crates/horizon-client/src/lan/conn.rs`
- [ ] End-to-end Fabric API `0.170.1+26.4.1` server boot & client join verification

## Repository Guardrails Confirmed @ `50d13cbc`
- **Layers (`tools/layers.json`):** `horizon-client` is `engine` (cannot depend on `platform`/`horizon`). `horizon-game` is `platform` (may depend on `engine` + `platform`). `horizon-server` is `horizon` (may depend on `platform` + `horizon` only). Put `horizon-fabric-mods` and `horizon-fabric` in `platform`.
- **Addresses (`tools/addresses.json`):** `meta.fabricmc.net` and `maven.fabricmc.net` are not in `homes` or `vanilla` (`meta.fabricmc.net` is legacy-allowed only in `launcher/src/loaders.rs`). Keep Fabric download URLs configurable in `platform` crates.
- **Public tree (`tools/check_public_tree.py`):** `.jar`, `.class`, `.jfr`, `.hprof`, `.local/`, and Mojang files remain strictly banned. Only original `java/fabric-bridge/**/*.java` (excluding `/net/minecraft/` and `/com/mojang/`) are allowlisted.
