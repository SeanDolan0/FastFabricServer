#!/usr/bin/env python3
"""M3 Batch 4 E2E verification: 22 server-compatible Fabric API 0.170.1+26.4.1 modules together.

19 prior (already green) + Batch 4 (+3):
  fabric-menu-api-v1 (2.0.51+d014d2f6ed)
  fabric-dimensions-v1 (5.1.30+d014d2f6ed)
  fabric-serialization-api-v1 (2.0.14+d014d2f6ed)

Deferred to dedicated follow-up PR:
  fabric-events-interaction-v0 (pulls in 27+ new MC classes: AbstractHorse, SignBlockEntity,
  DamageSource, PlayerTeam, ServerboundInteractPacket, BlockBehaviour$BlockStateBase, etc.).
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
    ("fabric-menu-api-v1", "2.0.51"),
    ("fabric-dimensions-v1", "5.1.30"),
    ("fabric-serialization-api-v1", "2.0.14"),
)


def build_batch4_test_mod(
    java_bin: str,
    compile_jars: list[Path],
    out_jar: Path,
    workdir: Path,
) -> None:
    javac = str(Path(java_bin).with_name("javac"))
    jar_tool = str(Path(java_bin).with_name("jar"))
    src_dir = workdir / "m3-b4-src"
    cls_dir = workdir / "m3-b4-cls"
    (src_dir / "org/fastfabric/m3b4").mkdir(parents=True)
    cls_dir.mkdir(parents=True)

    (src_dir / "org/fastfabric/m3b4/Batch4TestMod.java").write_text(
        """package org.fastfabric.m3b4;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Map;
import java.util.UUID;
import net.fabricmc.api.DedicatedServerModInitializer;
import net.fabricmc.fabric.api.menu.v1.FabricMenuProvider;
import net.fabricmc.fabric.api.serialization.v1.value.FabricValueInput;
import net.fabricmc.fabric.api.serialization.v1.value.FabricValueOutput;
import net.minecraft.core.RegistryAccess;
import net.minecraft.nbt.CompoundTag;
import net.minecraft.network.chat.Component;
import net.minecraft.server.dedicated.DedicatedServer;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.util.datafix.schemas.V2832;
import net.minecraft.world.SimpleMenuProvider;
import net.minecraft.world.level.dimension.DimensionType;
import net.minecraft.world.level.levelgen.WorldDimensions;
import net.minecraft.world.level.storage.TagValueInput;
import net.minecraft.world.level.storage.TagValueOutput;

public final class Batch4TestMod implements DedicatedServerModInitializer {
    @Override
    public void onInitializeServer() {
        List<String> checks = new ArrayList<>();

        // 1. fabric-menu-api-v1 (FabricMenuProvider injected onto MenuProvider + ServerPlayerMixin)
        SimpleMenuProvider provider = new SimpleMenuProvider((id, inv, p) -> null, Component.literal("Menu"));
        if (!((Object) provider instanceof FabricMenuProvider)) {
            throw new AssertionError("SimpleMenuProvider missing injected FabricMenuProvider");
        }
        DedicatedServer server = new DedicatedServer();
        server.runServer();
        ServerLevel overworld = server.getLevels().values().iterator().next();
        ServerPlayer player = new ServerPlayer(server, overworld, UUID.randomUUID(), "B4Tester");
        player.openMenu(provider);
        checks.add("menu");

        // 2. fabric-dimensions-v1 (WorldDimensions, V2832, DimensionType, ImmutableRegistryAccess)
        new DimensionType();
        new V2832().registerTypes();
        WorldDimensions dims = new WorldDimensions(Map.of());
        dims.bake(null);
        RegistryAccess.empty();
        checks.add("dim");

        // 3. fabric-serialization-api-v1 (FabricValueInput/Output + byte[]/long[] round-trip)
        TagValueOutput out = new TagValueOutput();
        if (!((Object) out instanceof FabricValueOutput)) {
            throw new AssertionError("TagValueOutput missing injected FabricValueOutput");
        }
        byte[] expectedBytes = new byte[] { 1, 2, 3, 4 };
        long[] expectedLongs = new long[] { 10L, 20L, 30L };
        ((FabricValueOutput) out).putByteArray("bytes", expectedBytes);
        ((FabricValueOutput) out).putLongArray("longs", expectedLongs);
        CompoundTag built = out.buildResult();
        TagValueInput in = new TagValueInput(built);
        if (!((Object) in instanceof FabricValueInput)) {
            throw new AssertionError("TagValueInput missing injected FabricValueInput");
        }
        FabricValueInput fvi = (FabricValueInput) in;
        if (!fvi.contains("bytes") || !Arrays.equals(fvi.getOptionalByteArray("bytes").orElseThrow(), expectedBytes)) {
            throw new AssertionError("byte[] round-trip failed");
        }
        if (!Arrays.equals(fvi.getOptionalLongArray("longs").orElseThrow(), expectedLongs)) {
            throw new AssertionError("long[] round-trip failed");
        }
        checks.add("ser");

        server.stopServer();
        System.out.println("M3_BATCH4_22_OK:" + String.join(",", checks));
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
                "id": "ffs_m3_batch4_test",
                "version": "1.0.0",
                "name": "FFS M3 Batch 4 Test Mod",
                "environment": "*",
                "entrypoints": {"server": ["org.fastfabric.m3b4.Batch4TestMod"]},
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

    with tempfile.TemporaryDirectory(prefix="ffs-m3-b4-") as tmp:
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
        build_batch4_test_mod(java_bin, compile_jars, mods_dir / "m3-batch4-test.jar", workdir)

        dfu_jar = next(p for p in parent_mc_libs if p.name.startswith("datafixerupper-"))
        cp_jars = [*runtime_jars, *(p for p in parent_mc_libs if p != dfu_jar), launcher_jar]
        knot_libs = os.pathsep.join([str(brigadier_jar), str(dfu_jar)])
        session = BridgeSession(
            java_bin,
            cp_jars,
            bridge_jar,
            mods_dir,
            game_dir,
            extra_jvm_args=[f"-Dhorizon.fabric.knotLibs={knot_libs}"],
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
                "M3_BATCH4_22_OK:menu,dim,ser" in m
                for m in stdout_logs
            ), f"Missing Batch 4 proof line in stdout logs: {stdout_logs}"

            stop = session.call("shutdown", {"reason": "stop", "timeout_ms": 5000})
            assert stop.get("ok") is True and stop["result"]["clean"] is True, stop
            rc = session.close()
            assert rc == 0, f"Expected exit code 0, got {rc}"
            assert_no_remap_cache(game_dir, mods_dir)
        finally:
            session.kill_if_running()

    print("PASS: M3 Batch 4 (22/38 server Fabric API 0.170.1+26.4.1 modules: 19 prior + menu-api-v1 + dimensions-v1 + serialization-api-v1 + zero remap cache)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
