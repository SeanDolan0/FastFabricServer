#!/usr/bin/env python3
"""M1 Stage 3 E2E verification: fabric-api-base + fabric-command-api-v2 + fabric-lifecycle-events-v1."""

from __future__ import annotations

import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import zipfile

from test_m0 import BridgeSession, assert_no_remap_cache, find_java, find_runtime_dir
from test_m1_stage2_cmd import find_fabric_api_jar, find_libs

SCRIPT_DIR = Path(__file__).resolve().parent


def build_stage3_test_mod(
    java_bin: str,
    compile_jars: list[Path],
    out_jar: Path,
    workdir: Path,
) -> None:
    javac = str(Path(java_bin).with_name("javac"))
    jar_tool = str(Path(java_bin).with_name("jar"))
    src_dir = workdir / "m1-lc-src"
    cls_dir = workdir / "m1-lc-cls"
    (src_dir / "org/fastfabric/m1lc").mkdir(parents=True)
    cls_dir.mkdir(parents=True)

    (src_dir / "org/fastfabric/m1lc/LifecycleTestMod.java").write_text(
        """package org.fastfabric.m1lc;

import com.mojang.brigadier.exceptions.CommandSyntaxException;
import java.lang.reflect.Modifier;
import java.util.ArrayList;
import java.util.List;
import java.util.UUID;
import net.fabricmc.api.DedicatedServerModInitializer;
import net.fabricmc.fabric.api.command.v2.CommandRegistrationCallback;
import net.fabricmc.fabric.api.event.lifecycle.v1.EntityLoadData;
import net.fabricmc.fabric.api.event.lifecycle.v1.ServerLevelEvents;
import net.fabricmc.fabric.api.event.lifecycle.v1.ServerLifecycleEvents;
import net.fabricmc.fabric.api.event.lifecycle.v1.ServerTickEvents;
import net.minecraft.commands.CommandSourceStack;
import net.minecraft.commands.Commands;
import net.minecraft.network.chat.Component;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.dedicated.DedicatedServer;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.world.entity.Entity;

public final class LifecycleTestMod implements DedicatedServerModInitializer {
    @Override
    public void onInitializeServer() {
        ClassLoader self = LifecycleTestMod.class.getClassLoader();
        checkOwner("MinecraftServer", MinecraftServer.class.getClassLoader(), self);
        checkOwner("DedicatedServer", DedicatedServer.class.getClassLoader(), self);
        checkOwner("Entity", Entity.class.getClassLoader(), self);

        // Verify classtweaker transitive-inject-interface applied to Entity.
        Entity entity = new Entity(null, null);
        if (!(entity instanceof EntityLoadData)) {
            throw new AssertionError("Entity missing injected EntityLoadData interface");
        }

        // Verify classtweaker made MinecraftServer$ReloadableResources public.
        try {
            Class<?> rr = Class.forName(
                    "net.minecraft.server.MinecraftServer$ReloadableResources", false, self);
            if (!Modifier.isPublic(rr.getModifiers())) {
                throw new AssertionError("MinecraftServer$ReloadableResources is not public");
            }
        } catch (ClassNotFoundException e) {
            throw new AssertionError("Missing MinecraftServer$ReloadableResources", e);
        }

        List<String> events = new ArrayList<>();
        ServerLifecycleEvents.SERVER_STARTING.register(s -> events.add("SERVER_STARTING"));
        ServerLevelEvents.LOAD.register((s, lvl) -> events.add("LEVEL_LOAD"));
        ServerLifecycleEvents.SERVER_STARTED.register(s -> events.add("SERVER_STARTED"));
        ServerTickEvents.START_SERVER_TICK.register(s -> events.add("START_SERVER_TICK"));
        ServerTickEvents.START_LEVEL_TICK.register(lvl -> events.add("START_LEVEL_TICK"));
        ServerTickEvents.END_LEVEL_TICK.register(lvl -> events.add("END_LEVEL_TICK"));
        ServerTickEvents.END_SERVER_TICK.register(s -> events.add("END_SERVER_TICK"));
        ServerLifecycleEvents.SERVER_STOPPING.register(s -> events.add("SERVER_STOPPING"));
        ServerLifecycleEvents.BEFORE_SAVE.register((s, flush, force) -> events.add("BEFORE_SAVE"));
        ServerLifecycleEvents.AFTER_SAVE.register((s, flush, force) -> events.add("AFTER_SAVE"));
        ServerLevelEvents.UNLOAD.register((s, lvl) -> events.add("LEVEL_UNLOAD"));
        ServerLifecycleEvents.SERVER_STOPPED.register(s -> events.add("SERVER_STOPPED"));

        CommandRegistrationCallback.EVENT.register((dispatcher, buildContext, selection) ->
                dispatcher.register(Commands.literal("modcmd").executes(ctx -> {
                    events.add("MODCMD_42");
                    return 42;
                })));

        DedicatedServer server = new DedicatedServer();
        server.runServer();
        ServerLevel overworld = server.getLevels().values().iterator().next();
        ServerPlayer player = new ServerPlayer(server, overworld, UUID.randomUUID(), "LcTester");
        CommandSourceStack source = new CommandSourceStack(server, overworld, player, Component.literal("LcTester"));
        try {
            int res = server.getCommands().getDispatcher().execute("modcmd", source);
            if (res != 42) {
                throw new AssertionError("Expected /modcmd result 42, got " + res);
            }
        } catch (CommandSyntaxException e) {
            throw new RuntimeException("Failed to run /modcmd", e);
        }
        server.tickServer(() -> true);
        server.stopServer();

        System.out.println("M1_STAGE3_EVENTS:" + String.join(",", events));
    }

    private static void checkOwner(String name, ClassLoader actual, ClassLoader expected) {
        if (actual != expected) {
            throw new AssertionError(name + " loaded by " + actual + " instead of " + expected);
        }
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

    (cls_dir / "fabric.mod.json").write_text(
        json.dumps(
            {
                "schemaVersion": 1,
                "id": "ffs_m1_lifecycle_test",
                "version": "1.0.0",
                "name": "FFS M1 Lifecycle Events Test Mod",
                "environment": "*",
                "entrypoints": {"server": ["org.fastfabric.m1lc.LifecycleTestMod"]},
                "depends": {
                    "fabricloader": ">=0.20.0",
                    "fabric-api-base": ">=2.2.0",
                    "fabric-command-api-v2": ">=4.0.6",
                    "fabric-lifecycle-events-v1": ">=4.1.16",
                    "java": ">=25",
                    "minecraft": "26.4.1",
                },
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

    with tempfile.TemporaryDirectory(prefix="ffs-m1-lc-") as tmp:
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

        prefixes = (
            "META-INF/jars/fabric-api-base-",
            "META-INF/jars/fabric-command-api-v2-",
            "META-INF/jars/fabric-lifecycle-events-v1-",
        )
        extracted: list[Path] = []
        with zipfile.ZipFile(fabric_api_jar) as z:
            for prefix in prefixes:
                entry = next(n for n in z.namelist() if n.startswith(prefix) and n.endswith(".jar"))
                dest = mods_dir / Path(entry).name
                dest.write_bytes(z.read(entry))
                extracted.append(dest)

        launcher_jar = build_dir / "launcher.jar"
        bridge_jar = build_dir / "bridge.jar"
        runtime_jars = sorted(runtime_dir.glob("*.jar"))

        compile_jars = [*runtime_jars, *parent_mc_libs, brigadier_jar, bridge_jar, *extracted]
        build_stage3_test_mod(java_bin, compile_jars, mods_dir / "m1-lc-test.jar", workdir)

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
            for mod_id, ver_prefix in (
                ("fabric-api-base", "2.2.0"),
                ("fabric-command-api-v2", "4.0.6"),
                ("fabric-lifecycle-events-v1", "4.1.16"),
            ):
                assert mod_id in mods_by_id, mods_by_id
                assert mods_by_id[mod_id]["version"].startswith(ver_prefix), mods_by_id[mod_id]

            stdout_logs = [
                e["params"]["message"]
                for e in session.events
                if e["event"] == "log" and e["params"]["stream"] == "stdout"
            ]
            event_lines = [m for m in stdout_logs if m.startswith("M1_STAGE3_EVENTS:")]
            assert event_lines, f"Missing M1_STAGE3_EVENTS line in stdout logs: {stdout_logs}"
            fired = event_lines[0].split(":", 1)[1].split(",")
            expected = [
                "SERVER_STARTING",
                "LEVEL_LOAD",
                "SERVER_STARTED",
                "MODCMD_42",
                "START_SERVER_TICK",
                "START_LEVEL_TICK",
                "END_LEVEL_TICK",
                "END_SERVER_TICK",
                "SERVER_STOPPING",
                "BEFORE_SAVE",
                "AFTER_SAVE",
                "LEVEL_UNLOAD",
                "SERVER_STOPPED",
            ]
            assert fired == expected, f"Unexpected lifecycle event sequence:\n  got:      {fired}\n  expected: {expected}"

            stop = session.call("shutdown", {"reason": "stop", "timeout_ms": 5000})
            assert stop.get("ok") is True and stop["result"]["clean"] is True, stop
            rc = session.close()
            assert rc == 0, f"Expected exit code 0, got {rc}"
            assert_no_remap_cache(game_dir, mods_dir)
        finally:
            session.kill_if_running()

    print("PASS: M1 Stage 3 (real fabric-api-base 2.2.0 + fabric-command-api-v2 4.0.6 + fabric-lifecycle-events-v1 4.1.16 + 13 lifecycle events in exact order + /modcmd + classtweaker + zero remap cache)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
