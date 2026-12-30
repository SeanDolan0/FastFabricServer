#!/usr/bin/env python3
"""M1 Stage 5 E2E verification: ALL 5 CORE Fabric API 0.170.1+26.4.1 modules together."""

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


def build_stage5_test_mod(
    java_bin: str,
    compile_jars: list[Path],
    out_jar: Path,
    workdir: Path,
) -> None:
    javac = str(Path(java_bin).with_name("javac"))
    jar_tool = str(Path(java_bin).with_name("jar"))
    src_dir = workdir / "m1-reg-src"
    cls_dir = workdir / "m1-reg-cls"
    (src_dir / "org/fastfabric/m1reg").mkdir(parents=True)
    cls_dir.mkdir(parents=True)

    (src_dir / "org/fastfabric/m1reg/RegistrySyncTestMod.java").write_text(
        """package org.fastfabric.m1reg;

import com.mojang.brigadier.exceptions.CommandSyntaxException;
import java.lang.reflect.Modifier;
import java.util.ArrayList;
import java.util.List;
import java.util.UUID;
import net.fabricmc.api.DedicatedServerModInitializer;
import net.fabricmc.fabric.api.command.v2.CommandRegistrationCallback;
import net.fabricmc.fabric.api.event.lifecycle.v1.ServerLifecycleEvents;
import net.fabricmc.fabric.api.event.registry.FabricRegistry;
import net.fabricmc.fabric.api.event.registry.RegistryAttribute;
import net.fabricmc.fabric.api.event.registry.RegistryAttributeHolder;
import net.minecraft.commands.CommandSourceStack;
import net.minecraft.commands.Commands;
import net.minecraft.core.Registry;
import net.minecraft.core.RegistrySynchronization;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.network.chat.Component;
import net.minecraft.resources.Identifier;
import net.minecraft.resources.RegistryDataLoader;
import net.minecraft.server.dedicated.DedicatedServer;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.world.item.Item;

public final class RegistrySyncTestMod implements DedicatedServerModInitializer {
    @Override
    public void onInitializeServer() {
        ClassLoader self = RegistrySyncTestMod.class.getClassLoader();
        checkOwner("Registry", Registry.class.getClassLoader(), self);
        checkOwner("BuiltInRegistries", BuiltInRegistries.class.getClassLoader(), self);
        checkOwner("RegistryDataLoader", RegistryDataLoader.class.getClassLoader(), self);
        checkOwner("RegistrySynchronization", RegistrySynchronization.class.getClassLoader(), self);

        // Verify classtweaker interface injection applied to Registry.
        if (!(BuiltInRegistries.ITEM instanceof FabricRegistry)) {
            throw new AssertionError("BuiltInRegistries.ITEM missing injected FabricRegistry interface");
        }

        // Verify classtweaker made SYNCHRONIZED_REGISTRIES & NETWORKABLE_REGISTRIES public + mutable.
        checkPublicMutable(RegistryDataLoader.class, "SYNCHRONIZED_REGISTRIES");
        checkPublicMutable(RegistrySynchronization.class, "NETWORKABLE_REGISTRIES");

        // Register a custom modded Item and check raw-ID bijection.
        Identifier rubyId = Identifier.fromNamespaceAndPath("ffs_m1", "ruby");
        Item ruby = new Item("item.ffs_m1.ruby");
        Registry.register(BuiltInRegistries.ITEM, rubyId, ruby);
        int rawId = BuiltInRegistries.ITEM.getId(ruby);
        if (rawId < 0 || BuiltInRegistries.ITEM.byId(rawId) != ruby) {
            throw new AssertionError("ITEM raw-ID bijection failed: " + rawId);
        }

        // Check Fabric RegistryAttributeHolder reports SYNCED on BuiltInRegistries.ITEM
        // and supports adding OPTIONAL.
        RegistryAttributeHolder holder = RegistryAttributeHolder.get(BuiltInRegistries.ITEM);
        if (!holder.hasAttribute(RegistryAttribute.SYNCED)) {
            throw new AssertionError("Expected BuiltInRegistries.ITEM to have RegistryAttribute.SYNCED");
        }
        holder.addAttribute(RegistryAttribute.OPTIONAL);
        if (!holder.hasAttribute(RegistryAttribute.OPTIONAL)) {
            throw new AssertionError("Expected OPTIONAL attribute after addAttribute");
        }

        // Verify lifecycle + command + registry integration together.
        List<String> events = new ArrayList<>();
        ServerLifecycleEvents.SERVER_STARTED.register(s -> events.add("SERVER_STARTED"));
        CommandRegistrationCallback.EVENT.register((dispatcher, buildContext, selection) ->
                dispatcher.register(Commands.literal("modcmd").executes(ctx -> {
                    events.add("MODCMD_42");
                    return 42;
                })));

        DedicatedServer server = new DedicatedServer();
        server.runServer();
        ServerLevel overworld = server.getLevels().values().iterator().next();
        ServerPlayer player = new ServerPlayer(server, overworld, UUID.randomUUID(), "RegTester");
        CommandSourceStack source = new CommandSourceStack(server, overworld, player, Component.literal("RegTester"));
        try {
            int res = server.getCommands().getDispatcher().execute("modcmd", source);
            if (res != 42) {
                throw new AssertionError("Expected /modcmd result 42, got " + res);
            }
        } catch (CommandSyntaxException e) {
            throw new RuntimeException("Failed to execute /modcmd", e);
        }
        server.stopServer();

        System.out.println("M1_STAGE5_ALL5_OK:item=" + rubyId + ":rawId=" + rawId
                + ":synced=true:optional=true:events=" + String.join(",", events));
    }

    private static void checkPublicMutable(Class<?> cls, String name) {
        try {
            int mods = cls.getField(name).getModifiers();
            if (!Modifier.isPublic(mods)) {
                throw new AssertionError(cls.getName() + "." + name + " is not public");
            }
            if (Modifier.isFinal(mods)) {
                throw new AssertionError(cls.getName() + "." + name + " is still final (not mutable)");
            }
        } catch (NoSuchFieldException e) {
            throw new AssertionError("classtweaker did not expose " + cls.getName() + "." + name, e);
        }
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
                "id": "ffs_m1_reg_test",
                "version": "1.0.0",
                "name": "FFS M1 Registry Sync Test Mod",
                "environment": "*",
                "entrypoints": {"server": ["org.fastfabric.m1reg.RegistrySyncTestMod"]},
                "depends": {
                    "fabricloader": ">=0.20.0",
                    "fabric-api-base": ">=2.2.0",
                    "fabric-command-api-v2": ">=4.0.6",
                    "fabric-lifecycle-events-v1": ">=4.1.16",
                    "fabric-networking-api-v1": ">=6.4.11",
                    "fabric-registry-sync-v0": ">=8.1.17",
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

    with tempfile.TemporaryDirectory(prefix="ffs-m1-reg-") as tmp:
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
            "META-INF/jars/fabric-networking-api-v1-",
            "META-INF/jars/fabric-registry-sync-v0-",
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
        build_stage5_test_mod(java_bin, compile_jars, mods_dir / "m1-reg-test.jar", workdir)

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
                ("fabric-networking-api-v1", "6.4.11"),
                ("fabric-registry-sync-v0", "8.1.17"),
            ):
                assert mod_id in mods_by_id, mods_by_id
                assert mods_by_id[mod_id]["version"].startswith(ver_prefix), mods_by_id[mod_id]

            stdout_logs = [
                e["params"]["message"]
                for e in session.events
                if e["event"] == "log" and e["params"]["stream"] == "stdout"
            ]
            assert any(
                "M1_STAGE5_ALL5_OK:item=ffs_m1:ruby:rawId=0:synced=true:optional=true:events=SERVER_STARTED,MODCMD_42" in m
                for m in stdout_logs
            ), f"Missing M1 Stage 5 proof line in stdout logs: {stdout_logs}"

            stop = session.call("shutdown", {"reason": "stop", "timeout_ms": 5000})
            assert stop.get("ok") is True and stop["result"]["clean"] is True, stop
            rc = session.close()
            assert rc == 0, f"Expected exit code 0, got {rc}"
            assert_no_remap_cache(game_dir, mods_dir)
        finally:
            session.kill_if_running()

    print("PASS: M1 Stage 5 (ALL 5 CORE FABRIC API MODULES: base + command-api-v2 + lifecycle-events-v1 + networking-api-v1 + registry-sync-v0 + FabricRegistry + SYNCED/OPTIONAL + /modcmd + SERVER_STARTED + zero remap cache)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
