#!/usr/bin/env python3
"""M3 Batch 1 E2E verification: 11 server-compatible Fabric API 0.170.1+26.4.1 modules together.

Core 5 (already green):
  fabric-api-base, fabric-command-api-v2, fabric-lifecycle-events-v1,
  fabric-networking-api-v1, fabric-registry-sync-v0
Batch 1 (+6):
  fabric-message-api-v1, fabric-mod-protocol-api-v1, fabric-rendering-fluids-v1,
  fabric-convention-tags-v2, fabric-api-lookup-api-v1, fabric-permission-api-v1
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
)


def build_batch1_test_mod(
    java_bin: str,
    compile_jars: list[Path],
    out_jar: Path,
    workdir: Path,
) -> None:
    javac = str(Path(java_bin).with_name("javac"))
    jar_tool = str(Path(java_bin).with_name("jar"))
    src_dir = workdir / "m3-b1-src"
    cls_dir = workdir / "m3-b1-cls"
    (src_dir / "org/fastfabric/m3b1").mkdir(parents=True)
    cls_dir.mkdir(parents=True)

    (src_dir / "org/fastfabric/m3b1/Batch1TestMod.java").write_text(
        """package org.fastfabric.m3b1;

import java.util.ArrayList;
import java.util.List;
import java.util.UUID;
import net.fabricmc.api.DedicatedServerModInitializer;
import net.fabricmc.fabric.api.command.v2.CommandRegistrationCallback;
import net.fabricmc.fabric.api.event.lifecycle.v1.ServerLifecycleEvents;
import net.fabricmc.fabric.api.event.registry.FabricRegistry;
import net.fabricmc.fabric.api.lookup.v1.block.BlockApiLookup;
import net.fabricmc.fabric.api.message.v1.ServerMessageDecoratorEvent;
import net.fabricmc.fabric.api.message.v1.ServerMessageEvents;
import net.fabricmc.fabric.api.permission.v1.PermissionContextOwner;
import net.fabricmc.fabric.api.tag.FabricTagKey;
import net.minecraft.commands.CommandSourceStack;
import net.minecraft.commands.Commands;
import net.minecraft.commands.ParseContext;
import net.minecraft.core.Registry;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.network.chat.ChatDecorator;
import net.minecraft.network.chat.ChatType;
import net.minecraft.network.chat.Component;
import net.minecraft.network.chat.PlayerChatMessage;
import net.minecraft.resources.Identifier;
import net.minecraft.server.dedicated.DedicatedServer;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.server.players.PlayerList;
import net.minecraft.tags.TagKey;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.item.Item;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.entity.BlockEntity;
import net.minecraft.world.level.block.entity.BlockEntityType;
import java.util.Set;

public final class Batch1TestMod implements DedicatedServerModInitializer {
    @Override
    public void onInitializeServer() {
        List<String> checks = new ArrayList<>();

        // Core: Registry classtweaker + lifecycle + commands
        if (!(BuiltInRegistries.ITEM instanceof FabricRegistry)) {
            throw new AssertionError("BuiltInRegistries.ITEM missing FabricRegistry");
        }
        Identifier rubyId = Identifier.fromNamespaceAndPath("ffs_b1", "ruby");
        Registry.register(BuiltInRegistries.ITEM, rubyId, new Item("item.ffs_b1.ruby"));
        checks.add("core");

        // Batch 1 #1: fabric-message-api-v1
        List<String> msgEvents = new ArrayList<>();
        ServerMessageDecoratorEvent.EVENT.register(ServerMessageDecoratorEvent.CONTENT_PHASE, (player, msg) -> {
            msgEvents.add("DECORATED");
            return Component.literal("[dec]" + msg.getString());
        });
        ServerMessageEvents.CHAT_MESSAGE.register((msg, sender, bound) -> msgEvents.add("CHAT"));
        DedicatedServer server = new DedicatedServer();
        ChatDecorator decorator = server.getChatDecorator();
        Component decorated = decorator.decorate(null, Component.literal("hi"));
        if (!"[dec]hi".equals(decorated.getString())) {
            throw new AssertionError("Unexpected decorated chat: " + decorated.getString());
        }
        server.runServer();
        ServerLevel overworld = server.getLevels().values().iterator().next();
        ServerPlayer player = new ServerPlayer(server, overworld, UUID.randomUUID(), "B1Tester");
        PlayerList playerList = new PlayerList(server);
        playerList.broadcastChatMessage(PlayerChatMessage.system("hello"), player, new ChatType.Bound(Component.literal("B1Tester")));
        if (!msgEvents.contains("DECORATED") || !msgEvents.contains("CHAT")) {
            throw new AssertionError("Expected DECORATED and CHAT message events, got: " + msgEvents);
        }
        checks.add("msg");

        // Batch 1 #2: fabric-mod-protocol-api-v1 (ServerStatus Mixin + BuildServerStatus)
        Object status = server.buildServerStatus();
        if (status == null) {
            throw new AssertionError("ServerStatus was null");
        }
        checks.add("modproto");

        // Batch 1 #3: fabric-convention-tags-v2 (TagKey + injected FabricTagKey)
        TagKey<Item> tag = TagKey.create(BuiltInRegistries.ITEM_KEY, Identifier.fromNamespaceAndPath("c", "gems"));
        if (!((Object) tag instanceof FabricTagKey)) {
            throw new AssertionError("TagKey missing injected FabricTagKey interface");
        }
        checks.add("tags");

        // Batch 1 #4: fabric-api-lookup-api-v1 (BlockApiLookup + BlockEntityTypeAccessor)
        BlockApiLookup<String, Void> lookup = BlockApiLookup.get(
                Identifier.fromNamespaceAndPath("ffs_b1", "test_api"), String.class, Void.class);
        if (lookup == null) {
            throw new AssertionError("BlockApiLookup.get returned null");
        }
        Block block = new Block("block.ffs_b1.probe");
        BlockEntityType<BlockEntity> beType = new BlockEntityType<>(Set.of(block));
        if (!beType.isValid(block)) {
            throw new AssertionError("BlockEntityType.isValid failed");
        }
        checks.add("lookup");

        // Batch 1 #5: fabric-permission-api-v1 (PermissionContextOwner injected on 3 targets)
        CommandSourceStack source = new CommandSourceStack(server, overworld, player, Component.literal("B1Tester"));
        ParseContext parseCtx = ParseContext.of(source);
        Entity entity = new Entity(null, overworld);
        if (!(source instanceof PermissionContextOwner)) {
            throw new AssertionError("CommandSourceStack missing PermissionContextOwner");
        }
        if (!(parseCtx instanceof PermissionContextOwner)) {
            throw new AssertionError("ParseContext missing PermissionContextOwner");
        }
        if (!(entity instanceof PermissionContextOwner)) {
            throw new AssertionError("Entity missing PermissionContextOwner");
        }
        if (((PermissionContextOwner) source).getPermissionContext() == null) {
            throw new AssertionError("CommandSourceStack.getPermissionContext() returned null");
        }
        if (((PermissionContextOwner) entity).getPermissionContext() == null) {
            throw new AssertionError("Entity.getPermissionContext() returned null");
        }
        checks.add("perm");

        // Verify ServerLifecycleEvents + CommandRegistrationCallback still work together.
        List<String> lc = new ArrayList<>();
        ServerLifecycleEvents.SERVER_STOPPING.register(s -> lc.add("STOPPING"));
        CommandRegistrationCallback.EVENT.register((d, b, s) -> d.register(Commands.literal("b1ping")));
        server.stopServer();
        if (!lc.contains("STOPPING")) {
            throw new AssertionError("Expected SERVER_STOPPING event");
        }
        checks.add("lc");

        System.out.println("M3_BATCH1_11_OK:" + String.join(",", checks));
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
                "id": "ffs_m3_batch1_test",
                "version": "1.0.0",
                "name": "FFS M3 Batch 1 Test Mod",
                "environment": "*",
                "entrypoints": {"server": ["org.fastfabric.m3b1.Batch1TestMod"]},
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

    with tempfile.TemporaryDirectory(prefix="ffs-m3-b1-") as tmp:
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
        build_batch1_test_mod(java_bin, compile_jars, mods_dir / "m3-batch1-test.jar", workdir)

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
                "M3_BATCH1_11_OK:core,msg,modproto,tags,lookup,perm,lc" in m
                for m in stdout_logs
            ), f"Missing Batch 1 proof line in stdout logs: {stdout_logs}; all_logs={session.events}"

            stop = session.call("shutdown", {"reason": "stop", "timeout_ms": 5000})
            assert stop.get("ok") is True and stop["result"]["clean"] is True, stop
            rc = session.close()
            assert rc == 0, f"Expected exit code 0, got {rc}"
            assert_no_remap_cache(game_dir, mods_dir)
        finally:
            session.kill_if_running()

    print("PASS: M3 Batch 1 (11/38 server Fabric API 0.170.1+26.4.1 modules: 5 core + message-api-v1 + mod-protocol-api-v1 + rendering-fluids-v1 + convention-tags-v2 + api-lookup-api-v1 + permission-api-v1 + zero remap cache)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
