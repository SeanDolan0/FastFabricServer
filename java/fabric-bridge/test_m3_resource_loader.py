#!/usr/bin/env python3
"""M3 Keystone E2E verification: 16 server-compatible Fabric API 0.170.1+26.4.1 modules together.

14 prior (already green) + Keystone (+2):
  fabric-resource-loader-v1 (3.1.9+d014d2f6ed)
  fabric-resource-loader-v0 (3.3.37+4fc5413fed)
"""

from __future__ import annotations

import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import zipfile

from test_m0 import BridgeSession, assert_no_remap_cache, find_java, find_runtime_dir
from test_m1_stage4_networking import find_fabric_api_jar, find_libs

SCRIPT_DIR = Path(__file__).resolve().parent

MODULES = (
    ("fabric-api-base", "2.2.0"),
    ("fabric-command-api-v2", "4.0.6"),
    ("fabric-lifecycle-events-v1", "4.1.16"),
    ("fabric-networking-api-v1", "6.4.11"),
    ("fabric-registry-sync-v0", "8.1.17"),
    ("fabric-message-api-v1", "7.1.5"),
    ("fabric-mod-protocol-api-v1", "1.0.7"),
    ("fabric-rendering-fluids-v1", "7.0.3"),
    ("fabric-convention-tags-v2", "4.12.6"),
    ("fabric-api-lookup-api-v1", "2.0.32"),
    ("fabric-permission-api-v1", "2.0.7"),
    ("fabric-crash-report-info-v1", "1.0.12"),
    ("fabric-debug-api-v1", "1.0.13"),
    ("fabric-block-getter-api-v2", "2.0.16"),
    ("fabric-resource-loader-v1", "3.1.9"),
    ("fabric-resource-loader-v0", "3.3.37"),
)


def build_resource_loader_test_mod(
    java_bin: str,
    compile_jars: list[Path],
    out_jar: Path,
    workdir: Path,
) -> None:
    javac = str(Path(java_bin).with_name("javac"))
    jar_tool = str(Path(java_bin).with_name("jar"))
    src_dir = workdir / "m3-rl-src"
    cls_dir = workdir / "m3-rl-cls"
    (src_dir / "org/fastfabric/m3rl").mkdir(parents=True)
    cls_dir.mkdir(parents=True)

    (src_dir / "org/fastfabric/m3rl/ResourceLoaderTestMod.java").write_text(
        """package org.fastfabric.m3rl;

import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.Executor;
import net.fabricmc.api.DedicatedServerModInitializer;
import net.fabricmc.fabric.api.resource.v1.DataResourceStore;
import net.fabricmc.fabric.api.resource.v1.FabricResource;
import net.fabricmc.fabric.api.resource.v1.ResourceLoader;
import net.minecraft.gametest.framework.GameTestServer;
import net.minecraft.locale.Language;
import net.minecraft.network.protocol.configuration.ServerboundSelectKnownPacks;
import net.minecraft.resources.Identifier;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.ReloadableServerResources;
import net.minecraft.server.ServerFunctionLibrary;
import net.minecraft.server.commands.DataPackCommand;
import net.minecraft.server.dedicated.DedicatedServer;
import net.minecraft.server.dedicated.DedicatedServerProperties;
import net.minecraft.server.network.config.SynchronizeRegistriesTask;
import net.minecraft.server.packs.PackType;
import net.minecraft.server.packs.repository.PackRepository;
import net.minecraft.server.packs.resources.MultiPackResourceManager;
import net.minecraft.server.packs.resources.PreparableReloadListener;
import net.minecraft.server.packs.resources.Resource;
import net.minecraft.server.packs.resources.ResourceManager;
import net.minecraft.server.packs.resources.SimpleReloadInstance;
import net.minecraft.world.level.WorldDataConfiguration;

public final class ResourceLoaderTestMod implements DedicatedServerModInitializer {
    @Override
    public void onInitializeServer() {
        List<String> checks = new ArrayList<>();

        // 1. Verify classTweaker interface injections from fabric-resource-loader-v1.
        DedicatedServer server = new DedicatedServer();
        if (!((Object) server instanceof DataResourceStore)) {
            throw new AssertionError("MinecraftServer missing injected DataResourceStore interface");
        }
        Resource res = new Resource(null, () -> null);
        if (!((Object) res instanceof FabricResource)) {
            throw new AssertionError("Resource missing injected FabricResource interface");
        }
        checks.add("ct");

        // 2. Register a real SERVER_DATA reloader via ResourceLoader v1 and verify it fires during loadResources.
        boolean[] reloaderFired = { false };
        Identifier rlId = Identifier.fromNamespaceAndPath("ffs_m3_rl", "probe_reloader");
        ResourceLoader loader = ResourceLoader.get(PackType.SERVER_DATA);
        loader.registerReloadListener(rlId, new PreparableReloadListener() {
            @Override
            public CompletableFuture<Void> reload(
                    SharedState currentReload,
                    Executor taskExecutor,
                    PreparationBarrier preparationBarrier,
                    Executor reloadExecutor) {
                reloaderFired[0] = true;
                return preparationBarrier.wait(null);
            }
        });
        checks.add("rl_v1");

        // 3. Verify all Mixin-targeted classes load & transform cleanly.
        PackRepository repo = new PackRepository();
        MinecraftServer.configurePackRepository(repo, WorldDataConfiguration.DEFAULT, false, true);
        MultiPackResourceManager rm = new MultiPackResourceManager(PackType.SERVER_DATA, List.of());
        ReloadableServerResources.loadResources(
                rm,
                null,
                List.of(),
                null,
                null,
                null,
                Runnable::run,
                Runnable::run).join();
        if (!reloaderFired[0]) {
            throw new AssertionError("Registered SERVER_DATA reloader did not fire during ReloadableServerResources.loadResources");
        }
        new DedicatedServerProperties();
        GameTestServer.create();
        new ServerFunctionLibrary();
        if (Language.getInstance() == null) {
            throw new AssertionError("Language.getInstance() was null");
        }
        if (ServerboundSelectKnownPacks.STREAM_CODEC == null) {
            throw new AssertionError("ServerboundSelectKnownPacks.STREAM_CODEC was null");
        }
        if (DataPackCommand.ENABLED_SUGGESTIONS == null) {
            throw new AssertionError("DataPackCommand.ENABLED_SUGGESTIONS was null");
        }
        new SynchronizeRegistriesTask(List.of(), null);
        rm.close();
        checks.add("mixins");

        server.runServer();
        server.stopServer();

        System.out.println("M3_RESOURCE_LOADER_16_OK:" + String.join(",", checks));
    }
}
""",
        encoding="utf-8",
    )

    cp = os.pathsep.join(str(p) for p in compile_jars)
    srcs = [str(p) for p in sorted(src_dir.rglob("*.java"))]
    subprocess.run(
        [javac, "--release", "25", "-encoding", "UTF-8", "-Xlint:all", "-cp", cp, "-d", str(cls_dir), *srcs],
        check=True,
    )

    depends = {
        "fabricloader": ">=0.20.0",
        "java": ">=25",
        "minecraft": "26.4.1",
    }
    for mod_id, ver in MODULES:
        depends[mod_id] = f">={ver}"

    (cls_dir / "fabric.mod.json").write_text(
        json.dumps(
            {
                "schemaVersion": 1,
                "id": "ffs_m3_rl_test",
                "version": "1.0.0",
                "name": "FFS M3 Resource Loader Test Mod",
                "environment": "*",
                "entrypoints": {"server": ["org.fastfabric.m3rl.ResourceLoaderTestMod"]},
                "depends": depends,
            }
        ),
        encoding="utf-8",
    )
    subprocess.run([jar_tool, "--create", "--file", str(out_jar), "-C", str(cls_dir), "."], check=True)


def main() -> int:
    runtime_dir = find_runtime_dir()
    fabric_api_jar = find_fabric_api_jar()
    parent_mc_libs, brigadier_jar = find_libs()
    java_bin = find_java()

    with tempfile.TemporaryDirectory(prefix="ffs-m3-rl-") as tmp:
        workdir = Path(tmp)
        build_dir = workdir / "build"
        mods_dir = workdir / "mods"
        game_dir = workdir / "game"
        mods_dir.mkdir()
        game_dir.mkdir()

        subprocess.run(
            [
                "bash",
                str(SCRIPT_DIR / "build.sh"),
                "--out",
                str(build_dir),
                "--runtime-dir",
                str(runtime_dir),
            ],
            check=True,
        )

        extracted: list[Path] = []
        with zipfile.ZipFile(fabric_api_jar) as z:
            names = z.namelist()
            for mod_id, _ver in MODULES:
                prefix = f"META-INF/jars/{mod_id}-"
                entry = next(n for n in names if n.startswith(prefix) and n.endswith(".jar"))
                dest = mods_dir / Path(entry).name
                dest.write_bytes(z.read(entry))
                extracted.append(dest)

        launcher_jar = build_dir / "launcher.jar"
        bridge_jar = build_dir / "bridge.jar"
        runtime_jars = sorted(runtime_dir.glob("*.jar"))

        compile_jars = [*runtime_jars, *parent_mc_libs, brigadier_jar, bridge_jar, *extracted]
        build_resource_loader_test_mod(java_bin, compile_jars, mods_dir / "m3-rl-test.jar", workdir)

        cp_jars = [*runtime_jars, *parent_mc_libs, launcher_jar]
        session = BridgeSession(
            java_bin,
            cp_jars,
            bridge_jar,
            mods_dir,
            game_dir,
            extra_jvm_args=[f"-Dhorizon.fabric.knotLibs={brigadier_jar}"],
        )
        try:
            ready = session.wait_event("ready")
            assert ready["params"]["protocol"] == 1, ready

            boot = session.call(
                "boot",
                {
                    "mc_version": "26.4.1",
                    "java_version": 25,
                    "mods_dir": str(mods_dir),
                    "bridge_jar": str(bridge_jar),
                    "game_dir": str(game_dir),
                    "side": "server",
                    "runtime_mapping_namespace": "official",
                },
            )
            assert boot.get("ok") is True, f"boot failed: {boot}; events={session.events}"
            mods_by_id = {m["id"]: m for m in boot["result"]["mods"]}
            for mod_id, ver_prefix in MODULES:
                assert mod_id in mods_by_id, f"Missing {mod_id}: {mods_by_id}"
                assert mods_by_id[mod_id]["version"].startswith(ver_prefix), mods_by_id[mod_id]

            stdout_logs = [
                e["params"]["message"]
                for e in session.events
                if e["event"] == "log" and e["params"]["stream"] == "stdout"
            ]
            assert any(
                "M3_RESOURCE_LOADER_16_OK:ct,rl_v1,mixins" in m
                for m in stdout_logs
            ), f"Missing Resource Loader proof line in stdout logs: {stdout_logs}"

            stop = session.call("shutdown", {"reason": "stop", "timeout_ms": 5000})
            assert stop.get("ok") is True and stop["result"]["clean"] is True, stop
            rc = session.close()
            assert rc == 0, f"Expected exit code 0, got {rc}"
            assert_no_remap_cache(game_dir, mods_dir)
        finally:
            session.kill_if_running()

    print("PASS: M3 Keystone (16/38 server Fabric API 0.170.1+26.4.1 modules: 14 prior + resource-loader-v1 + resource-loader-v0 + zero remap cache)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
