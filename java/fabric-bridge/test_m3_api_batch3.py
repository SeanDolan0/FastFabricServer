#!/usr/bin/env python3
"""M3 Batch 3 E2E verification: 19 server-compatible Fabric API 0.170.1+26.4.1 modules together.

16 prior (already green) + Batch 3 (+3):
  fabric-advancement-api-v1 (1.0.12+d014d2f6ed)
  fabric-creative-tab-api-v1 (5.0.33+d014d2f6ed)
  fabric-loot-api-v3 (4.0.20+d014d2f6ed)

Deferred to follow-up PR:
  fabric-tag-api-v1 (targets anonymous inner MappedRegistry$2/$3/$TagSet$2 with synthetic val$tags).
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
    ("fabric-advancement-api-v1", "1.0.12"),
    ("fabric-creative-tab-api-v1", "5.0.33"),
    ("fabric-loot-api-v3", "4.0.20"),
)


def build_batch3_test_mod(
    java_bin: str,
    compile_jars: list[Path],
    out_jar: Path,
    workdir: Path,
) -> None:
    javac = str(Path(java_bin).with_name("javac"))
    jar_tool = str(Path(java_bin).with_name("jar"))
    src_dir = workdir / "m3-b3-src"
    cls_dir = workdir / "m3-b3-cls"
    (src_dir / "org/fastfabric/m3b3").mkdir(parents=True)
    cls_dir.mkdir(parents=True)

    (src_dir / "org/fastfabric/m3b3/Batch3TestMod.java").write_text(
        """package org.fastfabric.m3b3;

import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CompletableFuture;
import net.fabricmc.api.DedicatedServerModInitializer;
import net.fabricmc.fabric.api.advancement.v1.FabricAdvancementBuilder;
import net.fabricmc.fabric.api.loot.v3.FabricLootPoolBuilder;
import net.fabricmc.fabric.api.loot.v3.FabricLootTableBuilder;
import net.minecraft.advancements.Advancement;
import net.minecraft.resources.Identifier;
import net.minecraft.resources.ResourceManagerRegistryLoadTask;
import net.minecraft.server.ReloadableServerRegistries;
import net.minecraft.server.packs.PackType;
import net.minecraft.server.packs.resources.MultiPackResourceManager;
import net.minecraft.world.item.CreativeModeTab;
import net.minecraft.world.item.CreativeModeTabs;
import net.minecraft.world.level.storage.loot.LootPool;
import net.minecraft.world.level.storage.loot.LootTable;

public final class Batch3TestMod implements DedicatedServerModInitializer {
    @Override
    public void onInitializeServer() {
        List<String> checks = new ArrayList<>();

        // 1. fabric-advancement-api-v1 (FabricAdvancementBuilder injected onto Advancement.Builder)
        Advancement.Builder advBuilder = new Advancement.Builder();
        if (!((Object) advBuilder instanceof FabricAdvancementBuilder)) {
            throw new AssertionError("Advancement.Builder missing injected FabricAdvancementBuilder");
        }
        advBuilder.build(Identifier.fromNamespaceAndPath("ffs_b3", "test_adv"));
        checks.add("adv");

        // 2. fabric-creative-tab-api-v1 (CreativeModeTab + CreativeModeTabs Mixins)
        CreativeModeTab tab = new CreativeModeTab();
        CreativeModeTabs.validate();
        CreativeModeTabs.buildAllTabContents();
        if (tab.getDisplayItems() == null) {
            throw new AssertionError("CreativeModeTab.getDisplayItems() was null");
        }
        checks.add("tab");

        // 3. fabric-loot-api-v3 (FabricLootTableBuilder + FabricLootPoolBuilder injections)
        LootPool.Builder poolBuilder = LootPool.lootPool();
        if (!((Object) poolBuilder instanceof FabricLootPoolBuilder)) {
            throw new AssertionError("LootPool.Builder missing injected FabricLootPoolBuilder");
        }
        LootTable.Builder tableBuilder = LootTable.lootTable().withPool(poolBuilder);
        if (!((Object) tableBuilder instanceof FabricLootTableBuilder)) {
            throw new AssertionError("LootTable.Builder missing injected FabricLootTableBuilder");
        }
        tableBuilder.build();
        checks.add("loot");

        // 4. Shared ReloadableServerRegistries + ResourceManagerRegistryLoadTask Mixins
        MultiPackResourceManager rm = new MultiPackResourceManager(PackType.SERVER_DATA, List.of());
        CompletableFuture<?> reloaded = ReloadableServerRegistries.reload(null, List.of(), rm, Runnable::run);
        reloaded.join();
        new ResourceManagerRegistryLoadTask();
        rm.close();
        checks.add("reload");

        System.out.println("M3_BATCH3_19_OK:" + String.join(",", checks));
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
                "id": "ffs_m3_batch3_test",
                "version": "1.0.0",
                "name": "FFS M3 Batch 3 Test Mod",
                "environment": "*",
                "entrypoints": {"server": ["org.fastfabric.m3b3.Batch3TestMod"]},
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

    with tempfile.TemporaryDirectory(prefix="ffs-m3-b3-") as tmp:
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
        build_batch3_test_mod(java_bin, compile_jars, mods_dir / "m3-batch3-test.jar", workdir)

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
                "M3_BATCH3_19_OK:adv,tab,loot,reload" in m
                for m in stdout_logs
            ), f"Missing Batch 3 proof line in stdout logs: {stdout_logs}"

            stop = session.call("shutdown", {"reason": "stop", "timeout_ms": 5000})
            assert stop.get("ok") is True and stop["result"]["clean"] is True, stop
            rc = session.close()
            assert rc == 0, f"Expected exit code 0, got {rc}"
            assert_no_remap_cache(game_dir, mods_dir)
        finally:
            session.kill_if_running()

    print("PASS: M3 Batch 3 (19/38 server Fabric API 0.170.1+26.4.1 modules: 16 prior + advancement-api-v1 + creative-tab-api-v1 + loot-api-v3 + zero remap cache)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
