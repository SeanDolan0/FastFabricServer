#!/usr/bin/env python3
"""M3 E2E verification: live Java 25 Fabric bridge in -Dhorizon.fabric.ipc=proto mode.

Covers:
1. m0-test-mod.jar (JiJ + Mixin + redirected System.out/System.err):
   ReadyEvent, BootResponse, ModLoadedEvent (nested_count=1), EntrypointEvent
   (preLaunch/main/server), LogEvent redirect without corrupting binary framing,
   PingResponse (tags 1=seq, 2=uptime_ms), CallTestHookResponse (mutated=true),
   RegistryQueryResponse graceful attributes=0 when fabric-registry-sync-v0 is absent,
   unknown_registry error response, ShutdownResponse(clean=true), exit 0, zero remap cache.
2. All 5 core Fabric API 0.170.1+26.4.1 modules + ffs_m1:ruby test mod:
   Live RegistryQueryResponse over binary Protobuf returns ffs_m1:ruby with its raw_id
   and OPTIONAL|SYNCED attributes (bits 0 and 1), non-OPTIONAL registry has bit 0 clear,
   lookup by entry_id and by raw_id both succeed, metadata-only query (raw_id=-1) returns
   attributes without entries, clean shutdown, zero remap cache.
3. Cross-checks captured wire bytes against protoc --decode when protoc is on PATH.
"""

from __future__ import annotations

import os
from pathlib import Path
import queue
import shutil
import struct
import subprocess
import sys
import tempfile
import threading
import time
import zipfile

from test_m0 import assert_no_remap_cache, find_java, find_runtime_dir
from test_m1_stage4_networking import find_fabric_api_jar, find_libs
from test_m1_stage5_registry_sync import build_stage5_test_mod

SCRIPT_DIR = Path(__file__).resolve().parent
PROTO_FILE = SCRIPT_DIR.parents[1] / "proto" / "fabric_bridge.proto"

MAX_FRAME_BYTES = 16 * 1024 * 1024
ATTR_OPTIONAL = 1 << 0
ATTR_SYNCED = 1 << 1


# --- Minimal stdlib proto3 wire helpers for fastfabric.bridge.v1.Envelope ---


def _encode_varint(val: int) -> bytes:
    if val < 0:
        val &= (1 << 64) - 1
    out = bytearray()
    while val & ~0x7F:
        out.append((val & 0x7F) | 0x80)
        val >>= 7
    out.append(val)
    return bytes(out)


def _tag(field: int, wire: int) -> bytes:
    return _encode_varint((field << 3) | wire)


def _f_varint(field: int, val: int) -> bytes:
    return _tag(field, 0) + _encode_varint(val) if val != 0 else b""


def _f_bool(field: int, val: bool) -> bytes:
    return _tag(field, 0) + b"\x01" if val else b""


def _f_str(field: int, val: str) -> bytes:
    if not val:
        return b""
    b = val.encode("utf-8")
    return _tag(field, 2) + _encode_varint(len(b)) + b


def _f_msg(field: int, payload: bytes) -> bytes:
    return _tag(field, 2) + _encode_varint(len(payload)) + payload


def _read_varint(buf: bytes, pos: int) -> tuple[int, int]:
    res = 0
    shift = 0
    while shift < 64:
        if pos >= len(buf):
            raise ValueError("Truncated varint")
        b = buf[pos]
        pos += 1
        res |= (b & 0x7F) << shift
        if (b & 0x80) == 0:
            return res, pos
        shift += 7
    raise ValueError("Varint overflow")


def _to_i32(val: int) -> int:
    val &= 0xFFFFFFFF
    return val - 0x100000000 if val >= 0x80000000 else val


def _parse_fields(buf: bytes) -> list[tuple[int, int, int | bytes]]:
    fields: list[tuple[int, int, int | bytes]] = []
    pos = 0
    while pos < len(buf):
        tag, pos = _read_varint(buf, pos)
        field = tag >> 3
        wire = tag & 7
        if wire == 0:
            val, pos = _read_varint(buf, pos)
            fields.append((field, wire, val))
        elif wire == 1:
            if pos + 8 > len(buf):
                raise ValueError("Truncated fixed64")
            fields.append((field, wire, buf[pos : pos + 8]))
            pos += 8
        elif wire == 2:
            length, pos = _read_varint(buf, pos)
            if pos + length > len(buf):
                raise ValueError("Truncated length-delimited field")
            fields.append((field, wire, buf[pos : pos + length]))
            pos += length
        elif wire == 5:
            if pos + 4 > len(buf):
                raise ValueError("Truncated fixed32")
            fields.append((field, wire, buf[pos : pos + 4]))
            pos += 4
        else:
            raise ValueError(f"Unsupported wire type: {wire}")
    return fields


def encode_envelope_request(req_id: int, req_field: int, payload: bytes) -> bytes:
    req = _f_msg(req_field, payload)
    return _f_varint(1, req_id) + _f_msg(2, req)


def encode_boot_request(
    mc_version: str,
    java_version: int,
    mods_dir: str,
    bridge_jar: str,
    game_dir: str,
    side: str = "server",
    ns: str = "official",
) -> bytes:
    return (
        _f_str(1, mc_version)
        + _f_varint(2, java_version)
        + _f_str(3, mods_dir)
        + _f_str(4, bridge_jar)
        + _f_str(5, game_dir)
        + _f_str(6, side)
        + _f_str(7, ns)
    )


def encode_ping_request(seq: int) -> bytes:
    return _f_varint(1, seq)


def encode_call_test_hook_request(inp: str) -> bytes:
    return _f_str(1, inp)


def encode_shutdown_request(reason: str, timeout_ms: int = 5000) -> bytes:
    return _f_str(1, reason) + _f_varint(2, timeout_ms)


def encode_registry_query_request(
    registry_key: str,
    entry_id: str = "",
    raw_id: int = 0,
    list_all: bool = False,
) -> bytes:
    return (
        _f_str(1, registry_key)
        + _f_str(2, entry_id)
        + _f_varint(3, raw_id)
        + _f_bool(4, list_all)
    )


def decode_envelope(raw: bytes) -> dict:
    env: dict = {"id": 0, "_raw": raw}
    for field, _wire, val in _parse_fields(raw):
        if field == 1:
            env["id"] = int(val)  # type: ignore[arg-type]
        elif field == 3:
            env["response"] = _decode_response(val)  # type: ignore[arg-type]
        elif field == 4:
            env["event"] = _decode_event(val)  # type: ignore[arg-type]
    return env


def _decode_error(raw: bytes) -> dict:
    out = {"code": "", "message": "", "detail_json": ""}
    for field, _wire, val in _parse_fields(raw):
        if field == 1:
            out["code"] = val.decode("utf-8")  # type: ignore[union-attr]
        elif field == 2:
            out["message"] = val.decode("utf-8")  # type: ignore[union-attr]
        elif field == 3:
            out["detail_json"] = val.decode("utf-8")  # type: ignore[union-attr]
    return out


def _decode_response(raw: bytes) -> dict:
    resp: dict = {"ok": False, "error": None, "kind": None, "payload": None}
    for field, _wire, val in _parse_fields(raw):
        if field == 1:
            resp["ok"] = bool(val)
        elif field == 2:
            resp["error"] = _decode_error(val)  # type: ignore[arg-type]
        elif field == 3:
            resp["kind"] = "boot"
            resp["payload"] = _decode_boot_response(val)  # type: ignore[arg-type]
        elif field == 4:
            resp["kind"] = "ping"
            seq = 0
            uptime_ms = 0
            for f2, _w2, v2 in _parse_fields(val):  # type: ignore[arg-type]
                if f2 == 1:
                    seq = int(v2)  # type: ignore[arg-type]
                elif f2 == 2:
                    uptime_ms = int(v2)  # type: ignore[arg-type]
            resp["payload"] = {"seq": seq, "uptime_ms": uptime_ms}
        elif field == 5:
            resp["kind"] = "call_test_hook"
            output = ""
            mutated = False
            for f2, _w2, v2 in _parse_fields(val):  # type: ignore[arg-type]
                if f2 == 1:
                    output = v2.decode("utf-8")  # type: ignore[union-attr]
                elif f2 == 2:
                    mutated = bool(v2)
            resp["payload"] = {"output": output, "mutated": mutated}
        elif field == 6:
            resp["kind"] = "shutdown"
            clean = False
            for f2, _w2, v2 in _parse_fields(val):  # type: ignore[arg-type]
                if f2 == 1:
                    clean = bool(v2)
            resp["payload"] = {"clean": clean}
        elif field == 8:
            resp["kind"] = "registry_query"
            resp["payload"] = _decode_registry_query_response(val)  # type: ignore[arg-type]
    return resp


def _decode_boot_response(raw: bytes) -> dict:
    out: dict = {"loader_version": "", "mc_version": "", "mods": [], "entrypoints_invoked": []}
    for field, _wire, val in _parse_fields(raw):
        if field == 1:
            out["loader_version"] = val.decode("utf-8")  # type: ignore[union-attr]
        elif field == 2:
            out["mc_version"] = val.decode("utf-8")  # type: ignore[union-attr]
        elif field == 3:
            mod = {"id": "", "version": "", "nested_count": 0}
            for f2, _w2, v2 in _parse_fields(val):  # type: ignore[arg-type]
                if f2 == 1:
                    mod["id"] = v2.decode("utf-8")  # type: ignore[union-attr]
                elif f2 == 2:
                    mod["version"] = v2.decode("utf-8")  # type: ignore[union-attr]
                elif f2 == 3:
                    mod["nested_count"] = int(v2)  # type: ignore[arg-type]
            out["mods"].append(mod)
        elif field == 4:
            out["entrypoints_invoked"].append(val.decode("utf-8"))  # type: ignore[union-attr]
    return out


def _decode_registry_query_response(raw: bytes) -> dict:
    out: dict = {"registry_key": "", "attributes": 0, "entries": []}
    for field, _wire, val in _parse_fields(raw):
        if field == 1:
            out["registry_key"] = val.decode("utf-8")  # type: ignore[union-attr]
        elif field == 2:
            out["attributes"] = int(val)  # type: ignore[arg-type]
        elif field == 3:
            entry = {"raw_id": 0, "id": ""}
            for f2, _w2, v2 in _parse_fields(val):  # type: ignore[arg-type]
                if f2 == 1:
                    entry["raw_id"] = _to_i32(int(v2))  # type: ignore[arg-type]
                elif f2 == 2:
                    entry["id"] = v2.decode("utf-8")  # type: ignore[union-attr]
            out["entries"].append(entry)
    return out


def _decode_event(raw: bytes) -> dict:
    ev: dict = {"kind": None, "payload": None}
    for field, _wire, val in _parse_fields(raw):
        if field == 1:
            ev["kind"] = "ready"
            p = {"protocol": 0, "java_version": "", "loader_version": ""}
            for f2, _w2, v2 in _parse_fields(val):  # type: ignore[arg-type]
                if f2 == 1:
                    p["protocol"] = int(v2)  # type: ignore[arg-type]
                elif f2 == 2:
                    p["java_version"] = v2.decode("utf-8")  # type: ignore[union-attr]
                elif f2 == 3:
                    p["loader_version"] = v2.decode("utf-8")  # type: ignore[union-attr]
            ev["payload"] = p
        elif field == 2:
            ev["kind"] = "log"
            p = {"level": "", "logger": "", "message": "", "stream": ""}
            for f2, _w2, v2 in _parse_fields(val):  # type: ignore[arg-type]
                if f2 == 1:
                    p["level"] = v2.decode("utf-8")  # type: ignore[union-attr]
                elif f2 == 2:
                    p["logger"] = v2.decode("utf-8")  # type: ignore[union-attr]
                elif f2 == 3:
                    p["message"] = v2.decode("utf-8")  # type: ignore[union-attr]
                elif f2 == 4:
                    p["stream"] = v2.decode("utf-8")  # type: ignore[union-attr]
            ev["payload"] = p
        elif field == 3:
            ev["kind"] = "mod_loaded"
            p = {"id": "", "version": "", "nested_count": 0}
            for f2, _w2, v2 in _parse_fields(val):  # type: ignore[arg-type]
                if f2 == 1:
                    p["id"] = v2.decode("utf-8")  # type: ignore[union-attr]
                elif f2 == 2:
                    p["version"] = v2.decode("utf-8")  # type: ignore[union-attr]
                elif f2 == 3:
                    p["nested_count"] = int(v2)  # type: ignore[arg-type]
            ev["payload"] = p
        elif field == 4:
            ev["kind"] = "entrypoint"
            p = {"stage": "", "mod_id": "", "class_name": ""}
            for f2, _w2, v2 in _parse_fields(val):  # type: ignore[arg-type]
                if f2 == 1:
                    p["stage"] = v2.decode("utf-8")  # type: ignore[union-attr]
                elif f2 == 2:
                    p["mod_id"] = v2.decode("utf-8")  # type: ignore[union-attr]
                elif f2 == 3:
                    p["class_name"] = v2.decode("utf-8")  # type: ignore[union-attr]
            ev["payload"] = p
        elif field == 5:
            ev["kind"] = "fatal"
            p = {"message": "", "stack": ""}
            for f2, _w2, v2 in _parse_fields(val):  # type: ignore[arg-type]
                if f2 == 1:
                    p["message"] = v2.decode("utf-8")  # type: ignore[union-attr]
                elif f2 == 2:
                    p["stack"] = v2.decode("utf-8")  # type: ignore[union-attr]
            ev["payload"] = p
    return ev


def _read_exact(stream, count: int) -> bytes:
    buf = bytearray()
    while len(buf) < count:
        chunk = stream.read(count - len(buf))
        if not chunk:
            if not buf:
                return b""
            raise EOFError(f"Truncated frame: got {len(buf)} of {count} bytes")
        buf.extend(chunk)
    return bytes(buf)


def protoc_decode_envelope(raw: bytes) -> str | None:
    protoc = shutil.which("protoc")
    if not protoc or not PROTO_FILE.is_file():
        return None
    proc = subprocess.run(
        [
            protoc,
            f"-I{PROTO_FILE.parent}",
            "--decode=fastfabric.bridge.v1.Envelope",
            str(PROTO_FILE),
        ],
        input=raw,
        capture_output=True,
        check=True,
    )
    return proc.stdout.decode("utf-8")


class ProtoBridgeSession:
    def __init__(
        self,
        java_bin: str,
        cp_jars: list[Path],
        bridge_jar: Path,
        mods_dir: Path,
        game_dir: Path,
        extra_jvm_args: list[str] | None = None,
    ):
        for p in cp_jars:
            assert p.resolve() != bridge_jar.resolve(), f"bridge.jar MUST NOT be on -cp: {bridge_jar}"
        cp = os.pathsep.join(str(p) for p in cp_jars)
        self.cmd = [
            java_bin,
            "-XX:+UnlockDiagnosticVMOptions",
            "-XX:-UseBASE64Intrinsics",
            "-Dfabric.skipMcProvider=true",
            "-Dfabric.runtimeMappingNamespace=official",
            "-Dfabric.defaultModDistributionNamespace=official",
            f"-Dfabric.modsFolder={mods_dir}",
            "-Dhorizon.fabric.host=true",
            "-Dhorizon.fabric.ipc=proto",
            f"-Dhorizon.fabric.bridgeDir={bridge_jar}",
            "-Dhorizon.minecraft.version=26.4.1",
            "-Dhorizon.java.version=25",
            f"-Dhorizon.game.dir={game_dir}",
            *(extra_jvm_args or []),
            "-cp",
            cp,
            "org.fastfabric.bridge.launcher.LoaderMain",
        ]
        self.proc = subprocess.Popen(
            self.cmd,
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            bufsize=0,
            cwd=str(game_dir),
        )
        self.events: list[dict] = []
        self.raw_ready: bytes | None = None
        self.stderr_lines: list[str] = []
        self._responses: queue.Queue[dict] = queue.Queue()
        self._events_q: queue.Queue[dict] = queue.Queue()
        self._frame_errors: list[str] = []
        self._next_id = 1
        self._stdout_thread = threading.Thread(target=self._read_stdout, daemon=True)
        self._stderr_thread = threading.Thread(target=self._read_stderr, daemon=True)
        self._stdout_thread.start()
        self._stderr_thread.start()

    def _read_stdout(self) -> None:
        assert self.proc.stdout is not None
        while True:
            header = _read_exact(self.proc.stdout, 4)
            if not header:
                break
            (length,) = struct.unpack(">I", header)
            if length > MAX_FRAME_BYTES:
                self._frame_errors.append(f"Oversized frame: {length}")
                break
            payload = _read_exact(self.proc.stdout, length)
            if len(payload) != length:
                self._frame_errors.append(f"Truncated frame payload: {len(payload)} != {length}")
                break
            try:
                env = decode_envelope(payload)
            except Exception as exc:  # noqa: BLE001
                self._frame_errors.append(f"Decode failed: {exc}")
                continue
            if "response" in env:
                self._responses.put(env)
            elif "event" in env:
                ev = env["event"]
                if ev["kind"] == "ready" and self.raw_ready is None:
                    self.raw_ready = payload
                self.events.append(ev)
                self._events_q.put(ev)
            else:
                self._frame_errors.append(f"Envelope missing response/event: {env}")

    def _read_stderr(self) -> None:
        assert self.proc.stderr is not None
        for raw in self.proc.stderr:
            self.stderr_lines.append(raw.decode("utf-8", errors="replace").rstrip("\n"))

    def wait_event(self, kind: str, timeout: float = 15.0) -> dict:
        deadline = time.monotonic() + timeout
        while True:
            rem = deadline - time.monotonic()
            if rem <= 0:
                raise TimeoutError(
                    f"Timed out waiting for event {kind!r}; events={self.events}; "
                    f"frame_errors={self._frame_errors}; stderr={self.stderr_lines}"
                )
            try:
                ev = self._events_q.get(timeout=rem)
            except queue.Empty as exc:
                raise TimeoutError(
                    f"Timed out waiting for event {kind!r}; stderr={self.stderr_lines}"
                ) from exc
            if ev["kind"] == kind:
                return ev

    def call(self, req_field: int, payload: bytes, timeout: float = 20.0) -> dict:
        assert self.proc.stdin is not None
        req_id = self._next_id
        self._next_id += 1
        frame = encode_envelope_request(req_id, req_field, payload)
        self.proc.stdin.write(struct.pack(">I", len(frame)) + frame)
        self.proc.stdin.flush()

        deadline = time.monotonic() + timeout
        while True:
            rem = deadline - time.monotonic()
            if rem <= 0:
                raise TimeoutError(
                    f"Timed out waiting for response id={req_id}; frame_errors={self._frame_errors}; "
                    f"stderr={self.stderr_lines}"
                )
            env = self._responses.get(timeout=rem)
            if env["id"] == req_id:
                return env

    def close(self, timeout: float = 10.0) -> int:
        if self.proc.stdin is not None and not self.proc.stdin.closed:
            try:
                self.proc.stdin.close()
            except OSError:
                pass
        rc = self.proc.wait(timeout=timeout)
        self._stdout_thread.join(timeout=2.0)
        self._stderr_thread.join(timeout=2.0)
        assert not self._frame_errors, f"Binary proto framing errors: {self._frame_errors}"
        assert not self.stderr_lines, f"Unexpected unredirected JVM stderr: {self.stderr_lines}"
        return rc

    def kill_if_running(self) -> None:
        if self.proc.poll() is None:
            self.proc.kill()
            self.proc.wait(timeout=5.0)


def test_case_1_m0_test_mod(
    java_bin: str,
    runtime_jars: list[Path],
    parent_mc_libs: list[Path],
    brigadier_jar: Path,
    build_dir: Path,
    workdir: Path,
) -> None:
    mods_dir = workdir / "case1-mods"
    game_dir = workdir / "case1-game"
    mods_dir.mkdir()
    game_dir.mkdir()
    shutil.copy2(build_dir / "mods" / "m0-test-mod.jar", mods_dir / "m0-test-mod.jar")

    launcher_jar = build_dir / "launcher.jar"
    bridge_jar = build_dir / "bridge.jar"
    cp_jars = [*runtime_jars, *parent_mc_libs, launcher_jar]

    session = ProtoBridgeSession(
        java_bin,
        cp_jars,
        bridge_jar,
        mods_dir,
        game_dir,
        extra_jvm_args=[f"-Dhorizon.fabric.knotLibs={brigadier_jar}"],
    )
    try:
        ready = session.wait_event("ready")
        assert ready["payload"]["protocol"] == 1, ready
        assert ready["payload"]["loader_version"] == "0.20.1", ready
        assert session.raw_ready is not None
        decoded = protoc_decode_envelope(session.raw_ready)
        if decoded is not None:
            assert "ready" in decoded and "loader_version: \"0.20.1\"" in decoded, decoded

        boot_env = session.call(
            1,
            encode_boot_request("26.4.1", 25, str(mods_dir), str(bridge_jar), str(game_dir)),
        )
        boot = boot_env["response"]
        assert boot["ok"] is True and boot["kind"] == "boot", f"boot failed: {boot_env}; events={session.events}"
        bp = boot["payload"]
        assert bp["mc_version"] == "26.4.1" and bp["loader_version"] == "0.20.1", bp
        assert set(bp["entrypoints_invoked"]) >= {"preLaunch", "main", "server"}, bp
        mods_by_id = {m["id"]: m for m in bp["mods"]}
        assert mods_by_id["ffs_m0_testmod"]["nested_count"] >= 1, mods_by_id

        mod_loaded_events = [e["payload"] for e in session.events if e["kind"] == "mod_loaded"]
        assert any(m["id"] == "ffs_m0_testmod" and m["nested_count"] >= 1 for m in mod_loaded_events), mod_loaded_events

        ep_stages = {e["payload"]["stage"] for e in session.events if e["kind"] == "entrypoint"}
        assert ep_stages >= {"preLaunch", "main", "server"}, ep_stages

        logs = [e["payload"] for e in session.events if e["kind"] == "log"]
        assert any("Loading Minecraft 26.4.1 with Fabric Loader 0.20.1" in l["message"] for l in logs), logs
        assert any(l["stream"] == "stdout" for l in logs), f"Expected redirected stdout LogEvents: {logs}"

        ping_env = session.call(2, encode_ping_request(77))
        ping = ping_env["response"]
        assert ping["ok"] is True and ping["kind"] == "ping", ping
        assert ping["payload"]["seq"] == 77 and ping["payload"]["uptime_ms"] >= 0, ping

        hook_env = session.call(3, encode_call_test_hook_request("hello-proto"))
        hook = hook_env["response"]
        assert hook["ok"] is True and hook["kind"] == "call_test_hook", hook
        assert hook["payload"]["mutated"] is True, hook
        assert hook["payload"]["output"] == "mixin[jij-ok]:bridge:hello-proto", hook

        # Without fabric-registry-sync-v0 loaded, attributes gracefully returns 0.
        reg_env = session.call(6, encode_registry_query_request("minecraft:item", list_all=True))
        reg = reg_env["response"]
        assert reg["ok"] is True and reg["kind"] == "registry_query", reg
        assert reg["payload"]["registry_key"] == "minecraft:item", reg
        assert reg["payload"]["attributes"] == 0, reg

        bad_reg_env = session.call(6, encode_registry_query_request("minecraft:does_not_exist", list_all=True))
        bad_reg = bad_reg_env["response"]
        assert bad_reg["ok"] is False and bad_reg["error"]["code"] == "unknown_registry", bad_reg

        stop_env = session.call(4, encode_shutdown_request("stop", 5000))
        stop = stop_env["response"]
        assert stop["ok"] is True and stop["kind"] == "shutdown" and stop["payload"]["clean"] is True, stop
        rc = session.close()
        assert rc == 0, f"Expected exit code 0, got {rc}"
        assert_no_remap_cache(game_dir, mods_dir)
    finally:
        session.kill_if_running()


def test_case_2_all5_fabric_api_registry_query(
    java_bin: str,
    runtime_jars: list[Path],
    parent_mc_libs: list[Path],
    brigadier_jar: Path,
    fabric_api_jar: Path,
    build_dir: Path,
    workdir: Path,
) -> None:
    mods_dir = workdir / "case2-mods"
    game_dir = workdir / "case2-game"
    mods_dir.mkdir()
    game_dir.mkdir()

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
    compile_jars = [*runtime_jars, *parent_mc_libs, brigadier_jar, bridge_jar, *extracted]
    build_stage5_test_mod(java_bin, compile_jars, mods_dir / "m1-reg-test.jar", workdir)

    cp_jars = [*runtime_jars, *parent_mc_libs, launcher_jar]
    session = ProtoBridgeSession(
        java_bin,
        cp_jars,
        bridge_jar,
        mods_dir,
        game_dir,
        extra_jvm_args=[f"-Dhorizon.fabric.knotLibs={brigadier_jar}"],
    )
    try:
        ready = session.wait_event("ready")
        assert ready["payload"]["protocol"] == 1, ready

        boot_env = session.call(
            1,
            encode_boot_request("26.4.1", 25, str(mods_dir), str(bridge_jar), str(game_dir)),
        )
        boot = boot_env["response"]
        assert boot["ok"] is True and boot["kind"] == "boot", f"boot failed: {boot_env}; events={session.events}"

        stdout_logs = [
            e["payload"]["message"]
            for e in session.events
            if e["kind"] == "log" and e["payload"]["stream"] == "stdout"
        ]
        assert any(
            "M1_STAGE5_ALL5_OK:item=ffs_m1:ruby:rawId=0:synced=true:optional=true:events=SERVER_STARTED,MODCMD_42" in m
            for m in stdout_logs
        ), f"Missing Stage 5 proof line: {stdout_logs}"

        # 1. list_all query for minecraft:item returns ffs_m1:ruby with SYNCED | OPTIONAL.
        item_all_env = session.call(6, encode_registry_query_request("minecraft:item", list_all=True))
        item_all = item_all_env["response"]
        assert item_all["ok"] is True and item_all["kind"] == "registry_query", item_all
        ip = item_all["payload"]
        assert ip["registry_key"] == "minecraft:item", ip
        assert (ip["attributes"] & ATTR_OPTIONAL) != 0, f"Expected OPTIONAL bit set: {ip}"
        assert (ip["attributes"] & ATTR_SYNCED) != 0, f"Expected SYNCED bit set: {ip}"
        assert {"raw_id": 0, "id": "ffs_m1:ruby"} in ip["entries"], ip

        decoded = protoc_decode_envelope(item_all_env["_raw"])
        if decoded is not None:
            assert "ffs_m1:ruby" in decoded and "registry_key: \"minecraft:item\"" in decoded, decoded

        # 2. Query by entry_id (shorthand registry_key="item").
        by_id_env = session.call(6, encode_registry_query_request("item", entry_id="ffs_m1:ruby"))
        by_id = by_id_env["response"]
        assert by_id["ok"] is True and by_id["payload"]["entries"] == [{"raw_id": 0, "id": "ffs_m1:ruby"}], by_id

        # 3. Query by raw_id = 0.
        by_raw_env = session.call(6, encode_registry_query_request("minecraft:item", raw_id=0))
        by_raw = by_raw_env["response"]
        assert by_raw["ok"] is True and by_raw["payload"]["entries"] == [{"raw_id": 0, "id": "ffs_m1:ruby"}], by_raw

        # 4. Metadata-only query (raw_id = -1, list_all = false, entry_id = "").
        meta_env = session.call(6, encode_registry_query_request("minecraft:item", raw_id=-1))
        meta = meta_env["response"]
        assert meta["ok"] is True and meta["payload"]["entries"] == [], meta
        assert (meta["payload"]["attributes"] & (ATTR_OPTIONAL | ATTR_SYNCED)) == (ATTR_OPTIONAL | ATTR_SYNCED), meta

        # 5. Non-OPTIONAL registry (minecraft:block) has OPTIONAL bit clear.
        block_env = session.call(6, encode_registry_query_request("minecraft:block", list_all=True))
        block = block_env["response"]
        assert block["ok"] is True and block["kind"] == "registry_query", block
        assert (block["payload"]["attributes"] & ATTR_OPTIONAL) == 0, block

        stop_env = session.call(4, encode_shutdown_request("stop", 5000))
        stop = stop_env["response"]
        assert stop["ok"] is True and stop["payload"]["clean"] is True, stop
        rc = session.close()
        assert rc == 0, f"Expected exit code 0, got {rc}"
        assert_no_remap_cache(game_dir, mods_dir)
    finally:
        session.kill_if_running()


def main() -> int:
    runtime_dir = find_runtime_dir()
    fabric_api_jar = find_fabric_api_jar()
    parent_mc_libs, brigadier_jar = find_libs()
    java_bin = find_java()

    with tempfile.TemporaryDirectory(prefix="ffs-m3-proto-live-") as tmp:
        workdir = Path(tmp)
        build_dir = workdir / "build"

        subprocess.run(
            [
                "bash",
                str(SCRIPT_DIR / "build.sh"),
                "--out",
                str(build_dir),
                "--runtime-dir",
                str(runtime_dir),
                "--with-test-mod",
            ],
            check=True,
        )

        runtime_jars = sorted(runtime_dir.glob("*.jar"))
        test_case_1_m0_test_mod(java_bin, runtime_jars, parent_mc_libs, brigadier_jar, build_dir, workdir)
        test_case_2_all5_fabric_api_registry_query(
            java_bin, runtime_jars, parent_mc_libs, brigadier_jar, fabric_api_jar, build_dir, workdir
        )

    print("PASS: M3 live proto IPC (m0-test-mod JiJ+Mixin + redirected LogEvent + PingResponse + RegistryQueryResponse live ffs_m1:ruby SYNCED|OPTIONAL across all 5 core Fabric API modules + protoc decode cross-check + zero remap cache)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
