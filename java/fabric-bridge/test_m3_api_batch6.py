#!/usr/bin/env python3
"""M3 Batch 6 E2E verification: 28 server-compatible Fabric API 0.170.1+26.4.1 modules together.

25 prior (already green) + Batch 6 (+3):
  fabric-resource-conditions-api-v1 (7.0.4+d014d2f6ed)
  fabric-particles-v1 (5.0.43+d014d2f6ed)
  fabric-game-rule-api-v1 (5.0.5+d014d2f6ed)

Deferred to Batch 7:
  fabric-entity-events-v1 (6.0.12+d014d2f6ed) — 13 server mixins (24 @Inject,
  4 @Redirect, @ModifyVariable/@ModifyArg) across LivingEntity/ServerPlayer/
  PlayerList/Mob/Player and command execution tasks.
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
    ("fabric-tag-api-v1", "2.1.21"),
    ("fabric-recipe-api-v1", "10.0.26"),
    ("fabric-events-interaction-v0", "5.3.24"),
    ("fabric-resource-conditions-api-v1", "7.0.4"),
    ("fabric-particles-v1", "5.0.43"),
    ("fabric-game-rule-api-v1", "5.0.5"),
)


def build_batch6_test_mod(
    java_bin: str,
    compile_jars: list[Path],
    out_jar: Path,
    workdir: Path,
) -> None:
    javac = str(Path(java_bin).with_name("javac"))
    src_dir = workdir / "m3-b6-src"
    cls_dir = workdir / "m3-b6-cls"
    (src_dir / "org/fastfabric/m3b6").mkdir(parents=True)
    cls_dir.mkdir(parents=True)

    (src_dir / "org/fastfabric/m3b6/Batch6TestMod.java").write_text(
        """package org.fastfabric.m3b6;

import java.util.ArrayList;
import java.util.List;
import net.fabricmc.api.DedicatedServerModInitializer;
import net.fabricmc.fabric.api.particle.v1.FabricBlockParticleOption;
import net.fabricmc.fabric.api.resource.conditions.v1.ResourceConditions;
import net.minecraft.core.BlockPos;
import net.minecraft.core.particles.BlockParticleOption;
import net.minecraft.server.commands.GameRuleCommand;
import net.minecraft.server.dedicated.DedicatedServer;
import net.minecraft.server.jsonrpc.methods.GameRulesService;
import net.minecraft.server.packs.repository.Pack;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.gamerules.GameRule;
import net.minecraft.world.level.gamerules.GameRuleCategory;
import net.minecraft.world.level.gamerules.GameRuleType;
import net.minecraft.world.level.gamerules.GameRules;

public final class Batch6TestMod implements DedicatedServerModInitializer {
    @Override
    public void onInitializeServer() {
        List<String> checks = new ArrayList<>();

        // 1. fabric-resource-conditions-api-v1
        if (ResourceConditions.alwaysTrue() == null || ResourceConditions.CONDITIONS_KEY == null) {
            throw new AssertionError("ResourceConditions constants null");
        }
        Pack.ResourcesSupplier supplier = new Pack.ResourcesSupplier() {
            @Override
            public net.minecraft.server.packs.PackMetadataResources openMetadata(
                    net.minecraft.server.packs.PackLocationInfo info) {
                return new net.minecraft.server.packs.PackMetadataResources() {
                    @Override
                    public <T> T getMetadataSection(
                            net.minecraft.server.packs.metadata.MetadataSectionType<T> type) {
                        return null;
                    }

                    @Override
                    public void close() {}
                };
            }

            @Override
            public java.util.stream.Stream<net.minecraft.server.packs.PackResources> openResources(
                    net.minecraft.server.packs.PackLocationInfo info, Pack.Metadata metadata) {
                return java.util.stream.Stream.empty();
            }
        };
        Pack.Metadata meta = Pack.readPackMetadata(
                new net.minecraft.server.packs.PackLocationInfo(
                        "test", net.minecraft.network.chat.Component.literal("Test"),
                        net.minecraft.server.packs.repository.PackSource.DEFAULT, java.util.Optional.empty()),
                supplier);
        if (meta == null) {
            throw new AssertionError("Pack.readPackMetadata returned null");
        }
        checks.add("resource-conditions-api-v1");

        // 2. fabric-particles-v1
        BlockParticleOption opt = new BlockParticleOption(null, new BlockState(new Block()));
        if (!((Object) opt instanceof FabricBlockParticleOption fbpo)) {
            throw new AssertionError("BlockParticleOption missing FabricBlockParticleOption");
        }
        if (fbpo.getBlockPos() != null) {
            throw new AssertionError("expected null initial BlockPos");
        }
        if (BlockParticleOption.streamCodec(null) == null) {
            throw new AssertionError("BlockParticleOption.streamCodec null");
        }
        net.minecraft.util.ParticleUtils.spawnSmashAttackParticles(null, new BlockPos(0, 64, 0), 1);
        checks.add("particles-v1");

        // 3. fabric-game-rule-api-v1
        GameRule<Boolean> rule = new GameRule<>(GameRuleCategory.MISC, GameRuleType.BOOL, Boolean.class, Boolean.TRUE);
        GameRules rules = new GameRules();
        rules.set(rule, Boolean.FALSE, new DedicatedServer());
        if (!Boolean.FALSE.equals(rules.get(rule))) {
            throw new AssertionError("GameRules set/get mismatch");
        }
        com.mojang.brigadier.CommandDispatcher<net.minecraft.commands.CommandSourceStack> disp =
                new com.mojang.brigadier.CommandDispatcher<>();
        GameRuleCommand.register(disp, rules);
        GameRulesService.GameRuleUpdate<Boolean> upd = new GameRulesService.GameRuleUpdate<>(rule, Boolean.TRUE);
        if (upd.valueType() != GameRuleType.BOOL) {
            throw new AssertionError("GameRuleUpdate valueType mismatch");
        }
        checks.add("game-rule-api-v1");

        System.out.println("M3_BATCH6_OK:" + String.join(",", checks));
    }
}
""",
        encoding="utf-8",
    )

    cp = os.pathsep.join(str(j) for j in compile_jars)
    src_files = [str(p) for p in src_dir.rglob("*.java")]
    subprocess.run(
        [javac, "--release", "25", "-cp", cp, "-d", str(cls_dir), *src_files],
        check=True,
    )

    fmj = {
        "schemaVersion": 1,
        "id": "m3-batch6-test",
        "version": "1.0.0",
        "name": "M3 Batch 6 Verification Mod",
        "environment": "*",
        "entrypoints": {"server": ["org.fastfabric.m3b6.Batch6TestMod"]},
        "depends": {
            "fabricloader": ">=0.20.0",
            "java": ">=25",
            "minecraft": "26.4.1",
            **{mod_id: "*" for mod_id, _ in MODULES},
        },
    }
    with zipfile.ZipFile(out_jar, "w") as zf:
        zf.writestr("fabric.mod.json", json.dumps(fmj, indent=2))
        for p in sorted(cls_dir.rglob("*.class")):
            zf.write(p, p.relative_to(cls_dir).as_posix())


def run_batch6_test() -> int:
    runtime_dir = find_runtime_dir()
    fabric_api_jar = find_fabric_api_jar()
    parent_mc_libs, brigadier_jar = find_libs()
    java_bin = find_java()

    with tempfile.TemporaryDirectory(prefix="ffs-m3-b6-") as tmp:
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
        with zipfile.ZipFile(fabric_api_jar) as outer:
            names = outer.namelist()
            for mod_id, _ver in MODULES:
                prefix = f"META-INF/jars/{mod_id}-"
                entry = next(n for n in names if n.startswith(prefix) and n.endswith(".jar"))
                dest = mods_dir / Path(entry).name
                dest.write_bytes(outer.read(entry))
                extracted.append(dest)

        launcher_jar = build_dir / "launcher.jar"
        bridge_jar = build_dir / "bridge.jar"
        runtime_jars = sorted(runtime_dir.glob("*.jar"))

        compile_jars = [*runtime_jars, *parent_mc_libs, brigadier_jar, bridge_jar, *extracted]
        build_batch6_test_mod(java_bin, compile_jars, mods_dir / "m3-batch6-test.jar", workdir)

        dfu_jar = next(p for p in parent_mc_libs if p.name.startswith("datafixerupper-"))
        cp_jars = [*runtime_jars, *(p for p in parent_mc_libs if p != dfu_jar), launcher_jar]
        knot_libs = os.pathsep.join([str(brigadier_jar), str(dfu_jar)])
        assert all(p.name != "bridge.jar" for p in cp_jars)
        assert all(p != brigadier_jar and p != dfu_jar for p in cp_jars)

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
                "M3_BATCH6_OK:resource-conditions-api-v1,particles-v1,game-rule-api-v1" in m
                for m in stdout_logs
            ), f"Missing Batch 6 proof line in stdout logs: {stdout_logs}"

            stop = session.call("shutdown", {"reason": "stop", "timeout_ms": 5000})
            assert stop.get("ok") is True and stop["result"]["clean"] is True, stop
            rc = session.close()
            assert rc == 0, f"Expected exit code 0, got {rc}"
            assert_no_remap_cache(game_dir, mods_dir)
        finally:
            session.kill_if_running()

    print(
        f"PASS: M3 Batch 6 ({len(MODULES)}/38 server Fabric API 0.170.1+26.4.1 modules: "
        "25 prior + resource-conditions-api-v1 + particles-v1 + game-rule-api-v1 + zero remap cache)"
    )
    return 0


if __name__ == "__main__":
    sys.exit(run_batch6_test())
