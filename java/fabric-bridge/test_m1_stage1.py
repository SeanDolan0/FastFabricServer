#!/usr/bin/env python3
"""M1 Stage 1 E2E verification: clean-room net.minecraft.* facade + real fabric-api-base 2.2.0."""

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


def find_mit_mc_libs() -> list[Path]:
    libs_dir = None
    if env := os.environ.get("FFS_MC_LIBS_DIR"):
        libs_dir = Path(env)
    elif env := os.environ.get("MC_DIR"):
        libs_dir = Path(env) / "libraries"
    if libs_dir is None or not libs_dir.is_dir():
        raise RuntimeError("Set MC_DIR or FFS_MC_LIBS_DIR to locate DFU/Brigadier JARs")
    dfu = libs_dir / "com/mojang/datafixerupper/11.0.22/datafixerupper-11.0.22.jar"
    brigadier = libs_dir / "com/mojang/brigadier/1.3.11/brigadier-1.3.11.jar"
    guava = libs_dir / "com/google/guava/guava/33.8.0-jre/guava-33.8.0-jre.jar"
    failureaccess = libs_dir / "com/google/guava/failureaccess/1.0.3/failureaccess-1.0.3.jar"
    fastutil = libs_dir / "it/unimi/dsi/fastutil/8.5.19/fastutil-8.5.19.jar"
    slf4j = libs_dir / "org/slf4j/slf4j-api/2.0.20/slf4j-api-2.0.20.jar"
    libs = [dfu, brigadier, guava, failureaccess, fastutil, slf4j]
    for p in libs:
        if not p.is_file():
            raise RuntimeError(f"Required open-source MC library JAR missing: {p}")
    return libs


def build_stage1_test_mod(
    java_bin: str,
    runtime_jars: list[Path],
    mc_lib_jars: list[Path],
    bridge_jar: Path,
    api_base_jar: Path,
    out_jar: Path,
    workdir: Path,
) -> None:
    javac = str(Path(java_bin).with_name("javac"))
    jar_tool = str(Path(java_bin).with_name("jar"))
    src_dir = workdir / "m1-mod-src"
    cls_dir = workdir / "m1-mod-cls"
    (src_dir / "org/fastfabric/m1test/mixin").mkdir(parents=True)
    cls_dir.mkdir(parents=True)

    (src_dir / "org/fastfabric/m1test/Stage1Mod.java").write_text(
        """package org.fastfabric.m1test;

import java.util.UUID;
import net.fabricmc.api.DedicatedServerModInitializer;
import net.fabricmc.fabric.api.event.Event;
import net.fabricmc.fabric.api.event.EventFactory;
import net.fabricmc.fabric.api.util.EventResult;
import net.fabricmc.fabric.api.util.TriState;
import net.minecraft.commands.CommandSourceStack;
import net.minecraft.commands.Commands;
import net.minecraft.core.Registry;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.network.chat.Component;
import net.minecraft.resources.Identifier;
import net.minecraft.resources.ResourceKey;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.level.Level;

public final class Stage1Mod implements DedicatedServerModInitializer {
    @FunctionalInterface
    public interface PingCallback {
        EventResult onPing(String msg);
    }

    private static final Event<PingCallback> PING_EVENT = EventFactory.createArrayBacked(
            PingCallback.class,
            listeners -> msg -> {
                for (PingCallback listener : listeners) {
                    EventResult r = listener.onPing(msg);
                    if (r != EventResult.PASS) {
                        return r;
                    }
                }
                return EventResult.PASS;
            });

    @Override
    public void onInitializeServer() {
        ClassLoader selfLoader = Stage1Mod.class.getClassLoader();
        checkOwner("Identifier", Identifier.class.getClassLoader(), selfLoader);
        checkOwner("BuiltInRegistries", BuiltInRegistries.class.getClassLoader(), selfLoader);
        checkOwner("MinecraftServer", MinecraftServer.class.getClassLoader(), selfLoader);
        checkOwner("EventFactory", EventFactory.class.getClassLoader(), selfLoader);

        Identifier phase = Identifier.fromNamespaceAndPath("ffs_m1", "test_phase");
        if (!"fabric:default".equals(Event.DEFAULT_PHASE.toString())) {
            throw new AssertionError("Unexpected DEFAULT_PHASE: " + Event.DEFAULT_PHASE);
        }
        PING_EVENT.register(phase, msg -> EventResult.ALLOW);
        EventResult evRes = PING_EVENT.invoker().onPing("ok");
        if (evRes != EventResult.ALLOW || !TriState.TRUE.get()) {
            throw new AssertionError("Unexpected event/tristate result: " + evRes);
        }

        Identifier itemId = Identifier.fromNamespaceAndPath("ffs_m1", "ruby");
        Item ruby = new Item("item.ffs_m1.ruby");
        Registry.register(BuiltInRegistries.ITEM, itemId, ruby);
        int rawId = BuiltInRegistries.ITEM.getId(ruby);
        if (rawId < 0 || BuiltInRegistries.ITEM.byId(rawId) != ruby) {
            throw new AssertionError("Registry rawId bijection failed: " + rawId);
        }
        if (BuiltInRegistries.ITEM.getValue(itemId) != ruby) {
            throw new AssertionError("Registry lookup failed for " + itemId);
        }

        ItemStack stack = new ItemStack(ruby, 3);
        if (stack.isEmpty() || stack.getCount() != 3 || stack.getItem() != ruby) {
            throw new AssertionError("ItemStack contract failed: " + stack);
        }

        Component label = Component.literal("Ruby").append("!");
        if (!"Ruby!".equals(label.getString())) {
            throw new AssertionError("Component contract failed: " + label.getString());
        }

        ResourceKey<Level> overworld = ResourceKey.create(
                ResourceKey.createRegistryKey(Identifier.withDefaultNamespace("dimension")),
                Identifier.withDefaultNamespace("overworld"));
        MinecraftServer server = new MinecraftServer();
        ServerLevel level = new ServerLevel(server, overworld);
        ServerPlayer player = new ServerPlayer(server, level, UUID.randomUUID(), "Tester");
        CommandSourceStack source = new CommandSourceStack(server, level, player, label);
        if (source.getServer().getCommands().getSelection() != Commands.CommandSelection.DEDICATED) {
            throw new AssertionError("Unexpected command selection");
        }

        System.out.println("M1_STAGE1_OK:" + server.getServerModName() + ":rawId=" + rawId);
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

    (src_dir / "org/fastfabric/m1test/mixin/MinecraftServerMixin.java").write_text(
        """package org.fastfabric.m1test.mixin;

import net.minecraft.server.MinecraftServer;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

@Mixin(value = MinecraftServer.class, remap = false)
public final class MinecraftServerMixin {
    private MinecraftServerMixin() {}

    @Inject(method = "getServerModName", at = @At("RETURN"), cancellable = true, remap = false)
    private void ffs$mutateServerModName(CallbackInfoReturnable<String> cir) {
        cir.setReturnValue("fabric-mixin-mutated");
    }
}
""",
        encoding="utf-8",
    )

    cp = os.pathsep.join(str(p) for p in [*runtime_jars, *mc_lib_jars, bridge_jar, api_base_jar])
    srcs = [str(p) for p in sorted(src_dir.rglob("*.java"))]
    subprocess.run(
        [javac, "--release", "25", "-encoding", "UTF-8", "-Xlint:all", "-cp", cp, "-d", str(cls_dir), *srcs],
        check=True,
    )

    (cls_dir / "fabric.mod.json").write_text(
        json.dumps(
            {
                "schemaVersion": 1,
                "id": "ffs_m1_stage1_test",
                "version": "1.0.0",
                "name": "FFS M1 Stage 1 Test Mod",
                "environment": "*",
                "entrypoints": {"server": ["org.fastfabric.m1test.Stage1Mod"]},
                "mixins": ["ffs_m1_stage1.mixins.json"],
                "depends": {
                    "fabricloader": ">=0.20.0",
                    "fabric-api-base": ">=2.2.0",
                    "java": ">=25",
                    "minecraft": "26.4.1",
                },
            }
        ),
        encoding="utf-8",
    )
    (cls_dir / "ffs_m1_stage1.mixins.json").write_text(
        json.dumps(
            {
                "required": True,
                "minVersion": "0.8",
                "package": "org.fastfabric.m1test.mixin",
                "compatibilityLevel": "JAVA_25",
                "mixins": ["MinecraftServerMixin"],
                "injectors": {"defaultRequire": 1},
            }
        ),
        encoding="utf-8",
    )
    subprocess.run([jar_tool, "--create", "--file", str(out_jar), "-C", str(cls_dir), "."], check=True)


def main() -> int:
    runtime_dir = find_runtime_dir()
    fabric_api_jar = find_fabric_api_jar()
    mc_lib_jars = find_mit_mc_libs()
    java_bin = find_java()

    with tempfile.TemporaryDirectory(prefix="ffs-m1-stage1-") as tmp:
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

        # Extract ONLY fabric-api-base into temp mods dir.
        with zipfile.ZipFile(fabric_api_jar) as z:
            api_base_entry = next(
                n for n in z.namelist() if n.startswith("META-INF/jars/fabric-api-base-") and n.endswith(".jar")
            )
            api_base_jar = mods_dir / Path(api_base_entry).name
            api_base_jar.write_bytes(z.read(api_base_entry))

        launcher_jar = build_dir / "launcher.jar"
        bridge_jar = build_dir / "bridge.jar"
        runtime_jars = sorted(runtime_dir.glob("*.jar"))

        build_stage1_test_mod(
            java_bin,
            runtime_jars,
            mc_lib_jars,
            bridge_jar,
            api_base_jar,
            mods_dir / "m1-stage1-test.jar",
            workdir,
        )

        cp_jars = [*runtime_jars, *mc_lib_jars, launcher_jar]
        assert bridge_jar.resolve() not in {p.resolve() for p in cp_jars}

        session = BridgeSession(java_bin, cp_jars, bridge_jar, mods_dir, game_dir)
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
            assert mods_by_id["fabric-api-base"]["version"].startswith("2.2.0"), mods_by_id["fabric-api-base"]
            assert "ffs_m1_stage1_test" in mods_by_id, mods_by_id

            stdout_logs = [
                e["params"]["message"]
                for e in session.events
                if e["event"] == "log" and e["params"]["stream"] == "stdout"
            ]
            assert any(
                m.startswith("M1_STAGE1_OK:fabric-mixin-mutated:rawId=") for m in stdout_logs
            ), f"Missing M1 Stage 1 proof line in stdout logs: {stdout_logs}"

            stop = session.call("shutdown", {"reason": "stop", "timeout_ms": 5000})
            assert stop.get("ok") is True and stop["result"]["clean"] is True, stop
            rc = session.close()
            assert rc == 0, f"Expected exit code 0, got {rc}"
            assert_no_remap_cache(game_dir, mods_dir)
        finally:
            session.kill_if_running()

    print("PASS: M1 Stage 1 (real fabric-api-base 2.2.0 + clean-room net.minecraft.* facade in Knot + EventFactory + Registry bijection + Mixin on MinecraftServer + zero remap cache)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
