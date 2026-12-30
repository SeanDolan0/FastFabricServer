#!/usr/bin/env python3
"""Byte-for-byte interop test between Java ProtoIpc and protoc --encode/--decode."""

from __future__ import annotations

import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

from test_m0 import find_java, find_runtime_dir

SCRIPT_DIR = Path(__file__).resolve().parent
PROTO_FILE = SCRIPT_DIR.parents[1] / "proto" / "fabric_bridge.proto"


def main() -> int:
    protoc = shutil.which("protoc")
    if not protoc:
        print("SKIP: protoc not found on PATH")
        return 0
    if not PROTO_FILE.is_file():
        raise RuntimeError(f"Missing proto schema: {PROTO_FILE}")

    runtime_dir = find_runtime_dir()
    java_bin = find_java()
    javac = str(Path(java_bin).with_name("javac"))

    with tempfile.TemporaryDirectory(prefix="ffs-m1-proto-") as tmp:
        workdir = Path(tmp)
        build_dir = workdir / "build"
        driver_src = workdir / "ProtoInteropDriver.java"
        driver_cls = workdir / "driver-cls"
        driver_cls.mkdir()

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

        # Build test vectors spanning every Envelope/Request/Response/Event variant.
        driver_src.write_text(
            """import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import org.fastfabric.bridge.launcher.ProtoIpc;
import org.fastfabric.bridge.launcher.ProtoIpc.*;

public final class ProtoInteropDriver {
    public static void main(String[] args) throws Exception {
        Path outDir = Path.of(args[0]);
        List<Envelope> cases = List.of(
            new Envelope(1L, new Event(new ReadyEvent(1, "25.0.5.1", "0.20.1"))),
            new Envelope(2L, new Request(new BootRequest(
                "26.4.1", 25, "/mods", "/bridge.jar", "/game", "server", "official"))),
            new Envelope(2L, new Response(true, null, new BootResponse(
                "0.20.1", "26.4.1",
                List.of(new LoadedMod("ffs_m0_testmod", "1.0.0", 1)),
                List.of("preLaunch", "main", "server")))),
            new Envelope(3L, new Request(new PingRequest(42L))),
            new Envelope(3L, new Response(true, null, new PingResponse(42L, 1234L))),
            new Envelope(4L, new Request(new CallTestHookRequest("hello-proto"))),
            new Envelope(4L, new Response(true, null, new CallTestHookResponse("mixin:bridge:hello-proto", true))),
            new Envelope(5L, new Request(new ShutdownRequest("stop", 5000L))),
            new Envelope(5L, new Response(true, null, new ShutdownResponse(true))),
            new Envelope(6L, new Event(new LogEvent("INFO", "FabricLoader", "ready!", "jul"))),
            new Envelope(7L, new Event(new ModLoadedEvent("fabric-api-base", "2.2.0", 0))),
            new Envelope(8L, new Event(new EntrypointEvent("server", "ffs_test", "org.example.Main"))),
            new Envelope(9L, new Event(new FatalEvent("boom", "trace"))),
            new Envelope(10L, new Request(new CommandExecuteRequest("modcmd", "0000-0000", "Tester", 4))),
            new Envelope(10L, new Response(true, null, new CommandExecuteResponse(true, -1, List.of("ok", "done")))),
            new Envelope(11L, new Event(new PlayerEvent(PlayerEventKind.JOIN, "uuid-1", "Steve", "minecraft:overworld"))),
            new Envelope(12L, new Request(new RegistryQueryRequest("minecraft:item", "ffs:ruby", -1, true))),
            new Envelope(12L, new Response(true, null, new RegistryQueryResponse(
                "minecraft:item", 1, List.of(new RegistryEntry(0, "minecraft:air"), new RegistryEntry(1, "ffs:ruby"))))),
            new Envelope(13L, new Request(new PayloadFrame(
                "ffs:echo", "play", "conn-1", "abc\\0def".getBytes(StandardCharsets.ISO_8859_1), true))),
            new Envelope(14L, new Response(false, new ErrorInfo("unknown_method", "bad", "{\\"x\\":1}"), null))
        );

        // Verify round-trip and length-prefixed framing for every case.
        ByteArrayOutputStream framed = new ByteArrayOutputStream();
        for (int i = 0; i < cases.size(); i++) {
            Envelope env = cases.get(i);
            byte[] encoded = ProtoIpc.encodeEnvelope(env);
            Envelope decoded = ProtoIpc.decodeEnvelope(encoded);
            if (!env.equals(decoded)) {
                throw new AssertionError("Round-trip mismatch on case " + i + ": " + env + " != " + decoded);
            }
            Files.write(outDir.resolve(String.format("case_%02d.bin", i)), encoded);
            ProtoIpc.writeFrameBytes(framed, encoded);
        }

        ByteArrayInputStream in = new ByteArrayInputStream(framed.toByteArray());
        for (int i = 0; i < cases.size(); i++) {
            Envelope got = ProtoIpc.readFrame(in);
            if (!cases.get(i).equals(got)) {
                throw new AssertionError("Framed round-trip mismatch on case " + i);
            }
        }
        if (ProtoIpc.readFrame(in) != null) {
            throw new AssertionError("Expected null on clean EOF");
        }

        // Verify oversized frame header is rejected before allocating.
        int badLen = ProtoIpc.MAX_FRAME_BYTES + 1;
        byte[] badHeader = new byte[] {
            (byte) (badLen >>> 24), (byte) (badLen >>> 16), (byte) (badLen >>> 8), (byte) badLen
        };
        try {
            ProtoIpc.readFrameBytes(new ByteArrayInputStream(badHeader));
            throw new AssertionError("Expected IOException for oversized frame");
        } catch (IOException expected) {
            if (!expected.getMessage().contains("MAX_FRAME_BYTES")) {
                throw new AssertionError("Unexpected error message: " + expected.getMessage());
            }
        }
        System.out.println("JAVA_PROTO_OK:" + cases.size());
    }
}
""",
            encoding="utf-8",
        )

        launcher_jar = build_dir / "launcher.jar"
        subprocess.run(
            [javac, "--release", "25", "-encoding", "UTF-8", "-cp", str(launcher_jar), "-d", str(driver_cls), str(driver_src)],
            check=True,
        )

        vec_dir = workdir / "vectors"
        vec_dir.mkdir()
        out = subprocess.check_output(
            [java_bin, "-cp", f"{launcher_jar}{os.pathsep}{driver_cls}", "ProtoInteropDriver", str(vec_dir)],
            text=True,
        )
        assert "JAVA_PROTO_OK:20" in out, out

        # Verify every single binary vector decodes cleanly via protoc and re-encodes identically!
        proto_dir = PROTO_FILE.parent
        bins = sorted(vec_dir.glob("case_*.bin"))
        assert len(bins) == 20, bins
        for bin_path in bins:
            raw = bin_path.read_bytes()
            decoded_txt = subprocess.check_output(
                [protoc, f"--proto_path={proto_dir}", "--decode=fastfabric.bridge.v1.Envelope", str(PROTO_FILE)],
                input=raw,
            )
            reencoded = subprocess.check_output(
                [protoc, f"--proto_path={proto_dir}", "--encode=fastfabric.bridge.v1.Envelope", str(PROTO_FILE)],
                input=decoded_txt,
            )
            # Re-check canonical decode stability via protoc.
            decoded_again = subprocess.check_output(
                [protoc, f"--proto_path={proto_dir}", "--decode=fastfabric.bridge.v1.Envelope", str(PROTO_FILE)],
                input=reencoded,
            )
            assert decoded_txt == decoded_again, f"protoc text mismatch on {bin_path.name}"
            assert raw == reencoded, (
                f"Wire mismatch on {bin_path.name}:\n  java={raw.hex()}\n  protoc={reencoded.hex()}\n  text={decoded_txt.decode()}"
            )

    print("PASS: M1 Java ProtoIpc <-> protoc 36.2 interop (20/20 Envelope variants, framing, EOF, MAX_FRAME_BYTES guard)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
