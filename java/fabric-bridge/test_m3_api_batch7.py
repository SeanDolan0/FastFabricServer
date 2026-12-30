#!/usr/bin/env python3
"""M3 Batch 7 E2E verification: 29 server-compatible Fabric API 0.170.1+26.4.1 modules together.

28 prior (already green) + Batch 7 (+1):
  fabric-entity-events-v1 (6.0.12+d014d2f6ed) — unlocks data-attachment-api-v1

Deferred to dedicated worldgen PR:
  fabric-biome-api-v1 (20.2.12+d014d2f6ed) — pulls in 44 new MC worldgen/climate/
  densityfunction/biome/noise classes.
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
    ("fabric-entity-events-v1", "6.0.12"),
)


def build_batch7_test_mod(
    java_bin: str,
    compile_jars: list[Path],
    out_jar: Path,
    workdir: Path,
) -> None:
    javac = str(Path(java_bin).with_name("javac"))
    src_dir = workdir / "m3-b7-src"
    cls_dir = workdir / "m3-b7-cls"
    (src_dir / "org/fastfabric/m3b7").mkdir(parents=True)
    cls_dir.mkdir(parents=True)

    (src_dir / "org/fastfabric/m3b7/Batch7TestMod.java").write_text(
        """package org.fastfabric.m3b7;

import java.util.UUID;
import java.util.concurrent.atomic.AtomicBoolean;
import net.fabricmc.api.DedicatedServerModInitializer;
import net.fabricmc.fabric.api.entity.event.v1.ServerLivingEntityEvents;
import net.fabricmc.fabric.api.entity.event.v1.effect.FabricMobEffect;
import net.minecraft.commands.execution.CommandQueueEntry;
import net.minecraft.core.BlockPos;
import net.minecraft.core.registries.Registries;
import net.minecraft.resources.Identifier;
import net.minecraft.resources.ResourceKey;
import net.minecraft.server.dedicated.DedicatedServer;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.server.players.PlayerList;
import net.minecraft.world.damagesource.DamageSource;
import net.minecraft.world.effect.MobEffect;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.level.portal.TeleportTransition;
import net.minecraft.world.phys.Vec3;

public final class Batch7TestMod implements DedicatedServerModInitializer {
    @Override
    public void onInitializeServer() {
        // 1. MobEffect classtweaker interface injection
        MobEffect effect = new MobEffect(0xFF0000);
        if (!((Object) effect instanceof FabricMobEffect)) {
            throw new AssertionError("MobEffect missing FabricMobEffect");
        }

        // 2. ServerLivingEntityEvents.AFTER_DAMAGE live firing through LivingEntityMixin
        AtomicBoolean sawDamage = new AtomicBoolean(false);
        ServerLivingEntityEvents.AFTER_DAMAGE.register((entity, source, base, taken, blocked) -> {
            sawDamage.set(true);
        });

        DedicatedServer srv = new DedicatedServer();
        ServerLevel level = new ServerLevel(
                srv, ResourceKey.create(Registries.createRegistryKey("dimension"), Identifier.parse("minecraft:overworld")));
        ServerPlayer sp = new ServerPlayer(srv, level, UUID.randomUUID(), "Batch7");
        sp.hurtServer(level, new DamageSource(), 1.0f);
        if (!sawDamage.get()) {
            throw new AssertionError("AFTER_DAMAGE event did not fire");
        }

        // 3. Sleep, teleport, Mob.convertTo, PlayerList.respawn/remove, CommandQueueEntry mixin load
        sp.startSleeping(new BlockPos(0, 64, 0));
        sp.stopSleeping();
        sp.teleport(new TeleportTransition(level, Vec3.ZERO, Vec3.ZERO, 0.0f, 0.0f));
        new Mob(null, level).convertTo(null, null, null, null);
        PlayerList pl = new PlayerList(srv);
        pl.respawn(sp, false, Entity.RemovalReason.DISCARDED);
        pl.remove(sp);
        new CommandQueueEntry<>(null, (ctx, frame) -> {}).execute(null);

        System.out.println("M3_BATCH7_OK:entity-events-v1");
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
        "id": "m3-batch7-test",
        "version": "1.0.0",
        "name": "M3 Batch 7 Verification Mod",
        "environment": "*",
        "entrypoints": {"server": ["org.fastfabric.m3b7.Batch7TestMod"]},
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


def run_batch7_test() -> int:
    runtime_dir = find_runtime_dir()
    fabric_api_jar = find_fabric_api_jar()
    parent_mc_libs, brigadier_jar = find_libs()
    java_bin = find_java()

    with tempfile.TemporaryDirectory(prefix="ffs-m3-b7-") as tmp:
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
        build_batch7_test_mod(java_bin, compile_jars, mods_dir / "m3-batch7-test.jar", workdir)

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
                "M3_BATCH7_OK:entity-events-v1" in m
                for m in stdout_logs
            ), f"Missing Batch 7 proof line in stdout logs: {stdout_logs}"

            stop = session.call("shutdown", {"reason": "stop", "timeout_ms": 5000})
            assert stop.get("ok") is True and stop["result"]["clean"] is True, stop
            rc = session.close()
            assert rc == 0, f"Expected exit code 0, got {rc}"
            assert_no_remap_cache(game_dir, mods_dir)
        finally:
            session.kill_if_running()

    print(
        f"PASS: M3 Batch 7 ({len(MODULES)}/38 server Fabric API 0.170.1+26.4.1 modules: "
        "28 prior + entity-events-v1 + AFTER_DAMAGE live firing + zero remap cache)"
    )
    return 0


if __name__ == "__main__":
    sys.exit(run_batch7_test())
