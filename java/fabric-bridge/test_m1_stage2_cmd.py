#!/usr/bin/env python3
"""M1 Stage 2 E2E verification: real fabric-api-base 2.2.0 + fabric-command-api-v2 4.0.6."""

from __future__ import annotations

import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import zipfile

from test_m0 import BridgeSession, assert_no_remap_cache, find_java, find_runtime_dir

SCRIPT_DIR = Path(__file__).resolve().parent


def find_fabric_api_jar() -> Path:
    candidates = []
    if env := os.environ.get("FABRIC_API_JAR"):
        candidates.append(Path(env))
    if env := os.environ.get("FABRIC_TEST_DIR"):
        candidates.append(Path(env) / "fabric-api-0.170.1+26.4.1.jar")
    if env := os.environ.get("FFS_ROOT"):
        candidates.append(Path(env) / ".local" / "fabric-test" / "fabric-api-0.170.1+26.4.1.jar")
    candidates.append(SCRIPT_DIR.parents[2] / ".local" / "fabric-test" / "fabric-api-0.170.1+26.4.1.jar")
    for c in candidates:
        if c.is_file():
            return c
    raise RuntimeError(f"fabric-api-0.170.1+26.4.1.jar not found. Tried: {candidates}")


def find_libs() -> tuple[list[Path], Path]:
    libs_dir = None
    if env := os.environ.get("FFS_MC_LIBS_DIR"):
        libs_dir = Path(env)
    elif env := os.environ.get("MC_DIR"):
        libs_dir = Path(env) / "libraries"
    if libs_dir is None or not libs_dir.is_dir():
        raise RuntimeError("Set MC_DIR or FFS_MC_LIBS_DIR to locate open-source MC dependency JARs")
    dfu = libs_dir / "com/mojang/datafixerupper/11.0.22/datafixerupper-11.0.22.jar"
    brigadier = libs_dir / "com/mojang/brigadier/1.3.11/brigadier-1.3.11.jar"
    guava = libs_dir / "com/google/guava/guava/33.8.0-jre/guava-33.8.0-jre.jar"
    failureaccess = libs_dir / "com/google/guava/failureaccess/1.0.3/failureaccess-1.0.3.jar"
    fastutil = libs_dir / "it/unimi/dsi/fastutil/8.5.19/fastutil-8.5.19.jar"
    slf4j = libs_dir / "org/slf4j/slf4j-api/2.0.20/slf4j-api-2.0.20.jar"
    parent_libs = [dfu, guava, failureaccess, fastutil, slf4j]
    for p in [*parent_libs, brigadier]:
        if not p.is_file():
            raise RuntimeError(f"Required open-source MC library JAR missing: {p}")
    # brigadier MUST be loaded by KnotClassLoader so fabric-command-api-v2 Mixins transform it.
    return parent_libs, brigadier


def build_stage2_test_mod(
    java_bin: str,
    compile_jars: list[Path],
    out_jar: Path,
    workdir: Path,
) -> None:
    javac = str(Path(java_bin).with_name("javac"))
    jar_tool = str(Path(java_bin).with_name("jar"))
    src_dir = workdir / "m1-cmd-src"
    cls_dir = workdir / "m1-cmd-cls"
    (src_dir / "org/fastfabric/m1cmd").mkdir(parents=True)
    cls_dir.mkdir(parents=True)

    (src_dir / "org/fastfabric/m1cmd/CmdTestMod.java").write_text(
        """package org.fastfabric.m1cmd;

import com.mojang.brigadier.builder.ArgumentBuilder;
import com.mojang.brigadier.builder.RequiredArgumentBuilder;
import com.mojang.brigadier.exceptions.CommandSyntaxException;
import java.util.UUID;
import java.util.concurrent.atomic.AtomicInteger;
import net.fabricmc.api.DedicatedServerModInitializer;
import net.fabricmc.fabric.api.command.v2.CommandRegistrationCallback;
import net.fabricmc.fabric.api.command.v2.FabricEntitySelectorParser;
import net.minecraft.commands.CommandSourceStack;
import net.minecraft.commands.Commands;
import net.minecraft.commands.arguments.selector.EntitySelectorParser;
import net.minecraft.network.chat.Component;
import net.minecraft.resources.Identifier;
import net.minecraft.resources.ResourceKey;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.world.level.Level;

public final class CmdTestMod implements DedicatedServerModInitializer {
    @Override
    public void onInitializeServer() {
        ClassLoader self = CmdTestMod.class.getClassLoader();
        checkOwner("Commands", Commands.class.getClassLoader(), self);
        checkOwner("ArgumentBuilder", ArgumentBuilder.class.getClassLoader(), self);
        checkOwner("RequiredArgumentBuilder", RequiredArgumentBuilder.class.getClassLoader(), self);
        checkOwner("EntitySelectorParser", EntitySelectorParser.class.getClassLoader(), self);

        // Verify classtweaker interface injection applied to EntitySelectorParser.
        EntitySelectorParser selectorParser = new EntitySelectorParser();
        if (!(selectorParser instanceof FabricEntitySelectorParser)) {
            throw new AssertionError("EntitySelectorParser missing injected FabricEntitySelectorParser interface");
        }

        // Verify classtweaker transitive-accessible made includeDedicated/includeIntegrated public at runtime.
        try {
            boolean incDed = Commands.CommandSelection.class
                    .getField("includeDedicated")
                    .getBoolean(Commands.CommandSelection.DEDICATED);
            boolean incInt = Commands.CommandSelection.class
                    .getField("includeIntegrated")
                    .getBoolean(Commands.CommandSelection.DEDICATED);
            if (!incDed || incInt) {
                throw new AssertionError("Unexpected CommandSelection flags on DEDICATED: ded=" + incDed + " int=" + incInt);
            }
        } catch (ReflectiveOperationException e) {
            throw new AssertionError("classtweaker did not make CommandSelection fields public", e);
        }

        AtomicInteger runs = new AtomicInteger();
        CommandRegistrationCallback.EVENT.register((dispatcher, buildContext, selection) -> {
            if (selection != Commands.CommandSelection.DEDICATED) {
                throw new AssertionError("Unexpected selection: " + selection);
            }
            dispatcher.register(Commands.literal("modcmd").executes(ctx -> {
                int count = runs.incrementAndGet();
                System.out.println("MODCMD_EXECUTED:" + count + ":" + ctx.getSource().getDisplayName().getString());
                return 42;
            }));
        });

        MinecraftServer server = new MinecraftServer();
        ResourceKey<Level> overworld = ResourceKey.create(
                ResourceKey.createRegistryKey(Identifier.withDefaultNamespace("dimension")),
                Identifier.withDefaultNamespace("overworld"));
        ServerLevel level = new ServerLevel(server, overworld);
        ServerPlayer player = new ServerPlayer(server, level, UUID.randomUUID(), "CmdTester");
        CommandSourceStack source = new CommandSourceStack(server, level, player, Component.literal("CmdTester"));

        try {
            int result = server.getCommands().getDispatcher().execute("modcmd", source);
            if (result != 42 || runs.get() != 1) {
                throw new AssertionError("Expected result=42 and runs=1, got result=" + result + " runs=" + runs.get());
            }
            System.out.println("M1_STAGE2_CMD_OK:result=" + result);
        } catch (CommandSyntaxException e) {
            throw new RuntimeException("Failed to execute /modcmd", e);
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
                "id": "ffs_m1_cmd_test",
                "version": "1.0.0",
                "name": "FFS M1 Command API v2 Test Mod",
                "environment": "*",
                "entrypoints": {"server": ["org.fastfabric.m1cmd.CmdTestMod"]},
                "depends": {
                    "fabricloader": ">=0.20.0",
                    "fabric-api-base": ">=2.2.0",
                    "fabric-command-api-v2": ">=4.0.6",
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

    with tempfile.TemporaryDirectory(prefix="ffs-m1-cmd-") as tmp:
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

        extracted: dict[str, Path] = {}
        with zipfile.ZipFile(fabric_api_jar) as z:
            for prefix in ("META-INF/jars/fabric-api-base-", "META-INF/jars/fabric-command-api-v2-"):
                entry = next(n for n in z.namelist() if n.startswith(prefix) and n.endswith(".jar"))
                dest = mods_dir / Path(entry).name
                dest.write_bytes(z.read(entry))
                extracted[prefix] = dest

        launcher_jar = build_dir / "launcher.jar"
        bridge_jar = build_dir / "bridge.jar"
        runtime_jars = sorted(runtime_dir.glob("*.jar"))

        compile_jars = [
            *runtime_jars,
            *parent_mc_libs,
            brigadier_jar,
            bridge_jar,
            *extracted.values(),
        ]
        build_stage2_test_mod(java_bin, compile_jars, mods_dir / "m1-cmd-test.jar", workdir)

        # brigadier MUST NOT be on -cp; unlock it into KnotClassLoader via horizon.fabric.knotLibs.
        cp_jars = [*runtime_jars, *parent_mc_libs, launcher_jar]
        assert bridge_jar.resolve() not in {p.resolve() for p in cp_jars}
        assert brigadier_jar.resolve() not in {p.resolve() for p in cp_jars}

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
            assert "fabric-api-base" in mods_by_id, mods_by_id
            assert "fabric-command-api-v2" in mods_by_id, mods_by_id
            assert mods_by_id["fabric-command-api-v2"]["version"].startswith("4.0.6"), mods_by_id[
                "fabric-command-api-v2"
            ]

            all_logs = [e["params"]["message"] for e in session.events if e["event"] == "log"]
            stdout_logs = [
                e["params"]["message"]
                for e in session.events
                if e["event"] == "log" and e["params"]["stream"] == "stdout"
            ]

            # Assert real fabric-command-api-v2 Mixins transformed our facade AND Brigadier!
            for expected_mixin in (
                "Mixing CommandsMixin from fabric-command-api-v2.mixins.json into net.minecraft.commands.Commands",
                "Mixing ArgumentBuilderMixin from fabric-command-api-v2.mixins.json into com.mojang.brigadier.builder.ArgumentBuilder",
                "Mixing RequiredArgumentBuilderMixin from fabric-command-api-v2.mixins.json into com.mojang.brigadier.builder.RequiredArgumentBuilder",
            ):
                assert any(expected_mixin in m for m in all_logs), f"Missing Mixin apply log: {expected_mixin}"

            assert any(
                "MODCMD_EXECUTED:1:CmdTester" in m for m in stdout_logs
            ), f"Missing /modcmd execution output: {stdout_logs}"
            assert any(
                "M1_STAGE2_CMD_OK:result=42" in m for m in stdout_logs
            ), f"Missing M1 Stage 2 summary line: {stdout_logs}"

            stop = session.call("shutdown", {"reason": "stop", "timeout_ms": 5000})
            assert stop.get("ok") is True and stop["result"]["clean"] is True, stop
            rc = session.close()
            assert rc == 0, f"Expected exit code 0, got {rc}"
            assert_no_remap_cache(game_dir, mods_dir)
        finally:
            session.kill_if_running()

    print("PASS: M1 Stage 2 (real fabric-api-base 2.2.0 + fabric-command-api-v2 4.0.6 + classtweaker + Brigadier Mixins + /modcmd execution + zero remap cache)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
