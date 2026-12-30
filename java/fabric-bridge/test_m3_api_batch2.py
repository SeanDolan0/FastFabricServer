#!/usr/bin/env python3
"""M3 Batch 2 E2E verification: 14 server-compatible Fabric API 0.170.1+26.4.1 modules together.

Core 5 + Batch 1 (11 already green) + Batch 2 (+3):
  fabric-crash-report-info-v1, fabric-debug-api-v1, fabric-block-getter-api-v2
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
)


def build_batch2_test_mod(
    java_bin: str,
    compile_jars: list[Path],
    out_jar: Path,
    workdir: Path,
) -> None:
    javac = str(Path(java_bin).with_name("javac"))
    jar_tool = str(Path(java_bin).with_name("jar"))
    src_dir = workdir / "m3-b2-src"
    cls_dir = workdir / "m3-b2-cls"
    (src_dir / "org/fastfabric/m3b2").mkdir(parents=True)
    cls_dir.mkdir(parents=True)

    (src_dir / "org/fastfabric/m3b2/Batch2TestMod.java").write_text(
        """package org.fastfabric.m3b2;

import java.util.ArrayList;
import java.util.List;
import java.util.UUID;
import net.fabricmc.api.DedicatedServerModInitializer;
import net.fabricmc.fabric.api.blockgetter.v2.FabricBlockGetter;
import net.fabricmc.fabric.api.blockgetter.v2.RenderDataBlockEntity;
import net.fabricmc.fabric.api.event.registry.FabricRegistry;
import net.fabricmc.fabric.api.permission.v1.PermissionContextOwner;
import net.fabricmc.fabric.api.tag.FabricTagKey;
import net.minecraft.CrashReport;
import net.minecraft.SystemReport;
import net.minecraft.commands.CommandSourceStack;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.network.chat.Component;
import net.minecraft.resources.Identifier;
import net.minecraft.server.dedicated.DedicatedServer;
import net.minecraft.server.dedicated.ServerWatchdog;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.tags.TagKey;
import net.minecraft.util.debug.DebugSubscription;
import net.minecraft.util.debug.DebugValueSource;
import net.minecraft.util.debug.ServerDebugSubscribers;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.item.Item;
import net.minecraft.world.level.block.entity.BlockEntity;

public final class Batch2TestMod implements DedicatedServerModInitializer {
    @Override
    public void onInitializeServer() {
        List<String> checks = new ArrayList<>();

        // Core + Batch 1 sanity
        if (!(BuiltInRegistries.ITEM instanceof FabricRegistry)) {
            throw new AssertionError("Missing FabricRegistry");
        }
        TagKey<Item> tag = TagKey.create(BuiltInRegistries.ITEM_KEY, Identifier.fromNamespaceAndPath("c", "gems"));
        if (!((Object) tag instanceof FabricTagKey)) {
            throw new AssertionError("Missing FabricTagKey");
        }
        checks.add("b1");

        // Batch 2 #1: fabric-crash-report-info-v1 (SystemReportMixin + ServerWatchdogMixin)
        SystemReport sysReport = new SystemReport();
        String modsDetail = sysReport.getEntries().get("Fabric Mods");
        if (modsDetail == null || !modsDetail.contains("fabric-crash-report-info-v1")) {
            throw new AssertionError("Expected SystemReport 'Fabric Mods' entry containing fabric-crash-report-info-v1, got: " + modsDetail);
        }
        CrashReport watchdog = ServerWatchdog.createWatchdogCrashReport("watchdog-probe", Thread.currentThread().threadId());
        if (watchdog.getSystemReport().getEntries().get("Thread Dump") == null) {
            throw new AssertionError("Expected ServerWatchdog Thread Dump");
        }
        checks.add("crash");

        // Batch 2 #2: fabric-debug-api-v1 (ServerDebugSubscribersMixin + EntityMixin/Mob)
        DedicatedServer server = new DedicatedServer();
        server.runServer();
        ServerLevel overworld = server.getLevels().values().iterator().next();
        ServerPlayer player = new ServerPlayer(server, overworld, UUID.randomUUID(), "B2Tester");
        ServerDebugSubscribers subscribers = new ServerDebugSubscribers();
        // Returns false in non-dev runtime (proving WrapOperation applied cleanly without error).
        boolean perms = subscribers.hasRequiredPermissions(player);
        Mob mob = new Mob(null, overworld);
        mob.registerDebugValues(overworld, new DebugValueSource.Registration() {
            @Override
            public <T> void register(DebugSubscription<T> subscription, DebugValueSource.ValueGetter<T> getter) {}
        });
        if (!((Object) mob instanceof PermissionContextOwner)) {
            throw new AssertionError("Mob missing inherited PermissionContextOwner");
        }
        CommandSourceStack source = new CommandSourceStack(server, overworld, player, Component.literal("B2Tester"));
        if (!(source instanceof PermissionContextOwner)) {
            throw new AssertionError("CommandSourceStack missing PermissionContextOwner");
        }
        checks.add("debug=" + perms);

        // Batch 2 #3: fabric-block-getter-api-v2 (FabricBlockGetter + RenderDataBlockEntity)
        if (!((Object) overworld instanceof FabricBlockGetter)) {
            throw new AssertionError("ServerLevel missing injected FabricBlockGetter interface");
        }
        BlockEntity be = new BlockEntity();
        if (!((Object) be instanceof RenderDataBlockEntity)) {
            throw new AssertionError("BlockEntity missing injected RenderDataBlockEntity interface");
        }
        checks.add("blockgetter");

        server.stopServer();
        System.out.println("M3_BATCH2_14_OK:" + String.join(",", checks));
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
                "id": "ffs_m3_batch2_test",
                "version": "1.0.0",
                "name": "FFS M3 Batch 2 Test Mod",
                "environment": "*",
                "entrypoints": {"server": ["org.fastfabric.m3b2.Batch2TestMod"]},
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

    with tempfile.TemporaryDirectory(prefix="ffs-m3-b2-") as tmp:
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
        build_batch2_test_mod(java_bin, compile_jars, mods_dir / "m3-batch2-test.jar", workdir)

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
                "M3_BATCH2_14_OK:b1,crash,debug=false,blockgetter" in m
                for m in stdout_logs
            ), f"Missing Batch 2 proof line in stdout logs: {stdout_logs}"

            stop = session.call("shutdown", {"reason": "stop", "timeout_ms": 5000})
            assert stop.get("ok") is True and stop["result"]["clean"] is True, stop
            rc = session.close()
            assert rc == 0, f"Expected exit code 0, got {rc}"
            assert_no_remap_cache(game_dir, mods_dir)
        finally:
            session.kill_if_running()

    print("PASS: M3 Batch 2 (14/38 server Fabric API 0.170.1+26.4.1 modules: 11 prior + crash-report-info-v1 + debug-api-v1 + block-getter-api-v2 + zero remap cache)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
