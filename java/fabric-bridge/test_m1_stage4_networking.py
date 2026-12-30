#!/usr/bin/env python3
"""M1 Stage 4 E2E verification: fabric-api-base + command-api-v2 + lifecycle-events-v1 + networking-api-v1."""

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
    parent_rels = [
        "com/mojang/datafixerupper/11.0.22/datafixerupper-11.0.22.jar",
        "com/mojang/authlib/13.0.85/authlib-13.0.85.jar",
        "com/mojang/logging/1.7.12/logging-1.7.12.jar",
        "com/google/guava/guava/33.8.0-jre/guava-33.8.0-jre.jar",
        "com/google/guava/failureaccess/1.0.3/failureaccess-1.0.3.jar",
        "com/google/code/gson/gson/2.15.0/gson-2.15.0.jar",
        "it/unimi/dsi/fastutil/8.5.19/fastutil-8.5.19.jar",
        "io/netty/netty-buffer/4.2.19.Final/netty-buffer-4.2.19.Final.jar",
        "io/netty/netty-codec-base/4.2.19.Final/netty-codec-base-4.2.19.Final.jar",
        "io/netty/netty-common/4.2.19.Final/netty-common-4.2.19.Final.jar",
        "io/netty/netty-handler/4.2.19.Final/netty-handler-4.2.19.Final.jar",
        "io/netty/netty-resolver/4.2.19.Final/netty-resolver-4.2.19.Final.jar",
        "io/netty/netty-transport/4.2.19.Final/netty-transport-4.2.19.Final.jar",
        "org/slf4j/slf4j-api/2.0.20/slf4j-api-2.0.20.jar",
        "org/jspecify/jspecify/1.0.1/jspecify-1.0.1.jar",
    ]
    parent_libs = [libs_dir / r for r in parent_rels]
    brigadier = libs_dir / "com/mojang/brigadier/1.3.11/brigadier-1.3.11.jar"
    for p in [*parent_libs, brigadier]:
        if not p.is_file():
            raise RuntimeError(f"Required open-source MC library JAR missing: {p}")
    return parent_libs, brigadier


def build_stage4_test_mod(
    java_bin: str,
    compile_jars: list[Path],
    out_jar: Path,
    workdir: Path,
) -> None:
    javac = str(Path(java_bin).with_name("javac"))
    jar_tool = str(Path(java_bin).with_name("jar"))
    src_dir = workdir / "m1-net-src"
    cls_dir = workdir / "m1-net-cls"
    (src_dir / "org/fastfabric/m1net").mkdir(parents=True)
    cls_dir.mkdir(parents=True)

    (src_dir / "org/fastfabric/m1net/NetTestMod.java").write_text(
        """package org.fastfabric.m1net;

import java.lang.reflect.Modifier;
import net.fabricmc.api.DedicatedServerModInitializer;
import net.fabricmc.fabric.api.networking.v1.FabricServerConfigurationPacketListenerImpl;
import net.fabricmc.fabric.api.networking.v1.PayloadTypeRegistry;
import net.fabricmc.fabric.api.networking.v1.ServerConfigurationNetworking;
import net.fabricmc.fabric.api.networking.v1.ServerPlayNetworking;
import net.fabricmc.fabric.api.networking.v1.context.PacketContextProvider;
import net.minecraft.network.Connection;
import net.minecraft.network.FriendlyByteBuf;
import net.minecraft.network.RegistryFriendlyByteBuf;
import net.minecraft.network.VarInt;
import net.minecraft.network.codec.StreamCodec;
import net.minecraft.network.protocol.common.ClientboundCustomPayloadPacket;
import net.minecraft.network.protocol.common.ServerboundCustomPayloadPacket;
import net.minecraft.network.protocol.common.custom.CustomPacketPayload;
import net.minecraft.resources.Identifier;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.server.network.ServerConfigurationPacketListenerImpl;

public final class NetTestMod implements DedicatedServerModInitializer {
    public record EchoPayload(String text) implements CustomPacketPayload {
        public static final CustomPacketPayload.Type<EchoPayload> TYPE =
                new CustomPacketPayload.Type<>(Identifier.fromNamespaceAndPath("ffs_m1", "echo"));
        public static final StreamCodec<FriendlyByteBuf, EchoPayload> CODEC =
                StreamCodec.of((buf, p) -> buf.writeUtf(p.text()), buf -> new EchoPayload(buf.readUtf()));
        public static final StreamCodec<RegistryFriendlyByteBuf, EchoPayload> PLAY_CODEC =
                StreamCodec.of((buf, p) -> buf.writeUtf(p.text()), buf -> new EchoPayload(buf.readUtf()));

        @Override
        public CustomPacketPayload.Type<EchoPayload> type() {
            return TYPE;
        }
    }

    @Override
    public void onInitializeServer() {
        ClassLoader self = NetTestMod.class.getClassLoader();
        checkOwner("Connection", Connection.class.getClassLoader(), self);
        checkOwner("ServerConfigurationPacketListenerImpl",
                ServerConfigurationPacketListenerImpl.class.getClassLoader(), self);
        checkOwner("ClientboundCustomPayloadPacket",
                ClientboundCustomPayloadPacket.class.getClassLoader(), self);
        checkOwner("ServerboundCustomPayloadPacket",
                ServerboundCustomPayloadPacket.class.getClassLoader(), self);

        // Verify classtweaker interface injections.
        if (!FabricServerConfigurationPacketListenerImpl.class
                .isAssignableFrom(ServerConfigurationPacketListenerImpl.class)) {
            throw new AssertionError("ServerConfigurationPacketListenerImpl missing injected interface");
        }
        if (!PacketContextProvider.class.isAssignableFrom(ServerPlayer.class)) {
            throw new AssertionError("ServerPlayer missing injected PacketContextProvider");
        }
        if (!PacketContextProvider.class.isAssignableFrom(Connection.class)) {
            throw new AssertionError("Connection missing injected PacketContextProvider");
        }

        // Verify classtweaker accessible fields/classes are public at runtime.
        checkPublicField(VarInt.class, "MAX_VARINT_SIZE");
        checkPublicField(ServerboundCustomPayloadPacket.class, "MAX_PAYLOAD_SIZE");
        checkPublicField(ClientboundCustomPayloadPacket.class, "MAX_PAYLOAD_SIZE");
        try {
            Class<?> entry = Class.forName(
                    "net.minecraft.network.codec.IdDispatchCodec$Entry", false, self);
            if (!Modifier.isPublic(entry.getModifiers())) {
                throw new AssertionError("IdDispatchCodec$Entry is not public");
            }
        } catch (ClassNotFoundException e) {
            throw new AssertionError("Missing IdDispatchCodec$Entry", e);
        }

        // Register custom payload codecs & server receivers for both config and play.
        PayloadTypeRegistry.serverboundPlay().register(EchoPayload.TYPE, EchoPayload.PLAY_CODEC);
        PayloadTypeRegistry.clientboundConfiguration().register(EchoPayload.TYPE, EchoPayload.CODEC);
        PayloadTypeRegistry.serverboundConfiguration().register(EchoPayload.TYPE, EchoPayload.CODEC);
        ServerPlayNetworking.registerGlobalReceiver(EchoPayload.TYPE, (payload, ctx) -> {});
        ServerConfigurationNetworking.registerGlobalReceiver(EchoPayload.TYPE, (payload, ctx) -> {});

        System.out.println("M1_STAGE4_NET_OK:registered=" + EchoPayload.TYPE.id());
    }

    private static void checkPublicField(Class<?> cls, String name) {
        try {
            int mods = cls.getField(name).getModifiers();
            if (!Modifier.isPublic(mods)) {
                throw new AssertionError(cls.getName() + "." + name + " is not public");
            }
        } catch (NoSuchFieldException e) {
            throw new AssertionError("classtweaker did not make " + cls.getName() + "." + name + " public", e);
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
                "id": "ffs_m1_net_test",
                "version": "1.0.0",
                "name": "FFS M1 Networking API v1 Test Mod",
                "environment": "*",
                "entrypoints": {"server": ["org.fastfabric.m1net.NetTestMod"]},
                "depends": {
                    "fabricloader": ">=0.20.0",
                    "fabric-api-base": ">=2.2.0",
                    "fabric-command-api-v2": ">=4.0.6",
                    "fabric-lifecycle-events-v1": ">=4.1.16",
                    "fabric-networking-api-v1": ">=6.4.11",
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

    with tempfile.TemporaryDirectory(prefix="ffs-m1-net-") as tmp:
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
        build_stage4_test_mod(java_bin, compile_jars, mods_dir / "m1-net-test.jar", workdir)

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
            ):
                assert mod_id in mods_by_id, mods_by_id
                assert mods_by_id[mod_id]["version"].startswith(ver_prefix), mods_by_id[mod_id]

            stdout_logs = [
                e["params"]["message"]
                for e in session.events
                if e["event"] == "log" and e["params"]["stream"] == "stdout"
            ]
            assert any(
                "M1_STAGE4_NET_OK:registered=ffs_m1:echo" in m for m in stdout_logs
            ), f"Missing M1 Stage 4 proof line in stdout logs: {stdout_logs}"

            stop = session.call("shutdown", {"reason": "stop", "timeout_ms": 5000})
            assert stop.get("ok") is True and stop["result"]["clean"] is True, stop
            rc = session.close()
            assert rc == 0, f"Expected exit code 0, got {rc}"
            assert_no_remap_cache(game_dir, mods_dir)
        finally:
            session.kill_if_running()

    print("PASS: M1 Stage 4 (real fabric-api-base 2.2.0 + fabric-command-api-v2 4.0.6 + fabric-lifecycle-events-v1 4.1.16 + fabric-networking-api-v1 6.4.11 + classtweaker + PayloadTypeRegistry + ServerPlay/Config handlers + zero remap cache)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
