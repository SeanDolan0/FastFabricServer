#!/usr/bin/env python3
"""Standalone M0 E2E verification for the Java 25 Fabric bridge."""

from __future__ import annotations

import json
import os
from pathlib import Path
import queue
import subprocess
import sys
import tempfile
import threading
import time

SCRIPT_DIR = Path(__file__).resolve().parent


def find_runtime_dir() -> Path:
    candidates = []
    if env := os.environ.get("FFS_FABRIC_RUNTIME_DIR"):
        candidates.append(Path(env))
    if env := os.environ.get("FABRIC_TEST_DIR"):
        candidates.append(Path(env) / "runtime")
    if env := os.environ.get("FFS_ROOT"):
        candidates.append(Path(env) / ".local" / "fabric-test" / "runtime")
    candidates.append(SCRIPT_DIR.parents[2] / ".local" / "fabric-test" / "runtime")
    for c in candidates:
        if c.is_dir() and any(c.glob("fabric-loader-*.jar")):
            return c
    raise RuntimeError(f"Fabric runtime JAR directory not found. Tried: {candidates}")


def find_java() -> str:
    if java_home := os.environ.get("JAVA_HOME"):
        candidate = Path(java_home) / "bin" / "java"
        if candidate.is_file():
            return str(candidate)
    return "java"


class BridgeSession:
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
            text=True,
            encoding="utf-8",
            bufsize=1,
            cwd=str(game_dir),
        )
        self.events: list[dict] = []
        self.stderr_lines: list[str] = []
        self._responses: queue.Queue[dict] = queue.Queue()
        self._events_q: queue.Queue[dict] = queue.Queue()
        self._bad_stdout: list[str] = []
        self._next_id = 1
        self._stdout_thread = threading.Thread(target=self._read_stdout, daemon=True)
        self._stderr_thread = threading.Thread(target=self._read_stderr, daemon=True)
        self._stdout_thread.start()
        self._stderr_thread.start()

    def _read_stdout(self) -> None:
        assert self.proc.stdout is not None
        for raw in self.proc.stdout:
            line = raw.strip()
            if not line:
                continue
            try:
                msg = json.loads(line)
            except json.JSONDecodeError as exc:
                self._bad_stdout.append(f"{exc}: {line!r}")
                continue
            if "id" in msg:
                self._responses.put(msg)
            elif "event" in msg:
                self.events.append(msg)
                self._events_q.put(msg)
            else:
                self._bad_stdout.append(f"Unknown IPC envelope: {line!r}")

    def _read_stderr(self) -> None:
        assert self.proc.stderr is not None
        for raw in self.proc.stderr:
            self.stderr_lines.append(raw.rstrip("\n"))

    def wait_event(self, event_name: str, timeout: float = 15.0) -> dict:
        deadline = time.monotonic() + timeout
        while True:
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                raise TimeoutError(
                    f"Timed out waiting for event {event_name!r}; events={self.events}; stderr={self.stderr_lines}"
                )
            try:
                ev = self._events_q.get(timeout=remaining)
            except queue.Empty as exc:
                raise TimeoutError(
                    f"Timed out waiting for event {event_name!r}; events={self.events}; stderr={self.stderr_lines}"
                ) from exc
            if ev.get("event") == event_name:
                return ev

    def call(self, method: str, params: dict, timeout: float = 20.0) -> dict:
        req_id = self._next_id
        self._next_id += 1
        assert self.proc.stdin is not None
        payload = json.dumps({"id": req_id, "method": method, "params": params})
        self.proc.stdin.write(payload + "\n")
        self.proc.stdin.flush()
        deadline = time.monotonic() + timeout
        while True:
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                raise TimeoutError(
                    f"Timed out waiting for response to {method!r} (id={req_id}); "
                    f"events={self.events}; stderr={self.stderr_lines}"
                )
            try:
                resp = self._responses.get(timeout=remaining)
            except queue.Empty as exc:
                raise TimeoutError(
                    f"Timed out waiting for response to {method!r} (id={req_id}); "
                    f"events={self.events}; stderr={self.stderr_lines}"
                ) from exc
            if resp.get("id") == req_id:
                return resp

    def close(self, timeout: float = 10.0) -> int:
        rc = self.proc.wait(timeout=timeout)
        self._stdout_thread.join(timeout=2.0)
        self._stderr_thread.join(timeout=2.0)
        assert not self._bad_stdout, f"Non-JSON bytes corrupted stdout IPC: {self._bad_stdout}"
        return rc

    def kill_if_running(self) -> None:
        if self.proc.poll() is None:
            self.proc.kill()
            self.proc.wait(timeout=5.0)


def assert_no_remap_cache(game_dir: Path, mods_dir: Path) -> None:
    for root in (game_dir, mods_dir):
        for p in root.rglob("*"):
            low = p.name.casefold()
            assert "remapped" not in low, f"Unexpected remap cache path: {p}"
            assert "intermediary" not in low, f"Unexpected intermediary path: {p}"


def run_with_test_mod(java_bin: str, cp_jars: list[Path], bridge_jar: Path, built_mods: Path, workdir: Path) -> None:
    game_dir = workdir / "game-with-mod"
    game_dir.mkdir(parents=True)

    session = BridgeSession(java_bin, cp_jars, bridge_jar, built_mods, game_dir)
    try:
        ready = session.wait_event("ready")
        assert ready["params"]["protocol"] == 1, ready
        assert ready["params"]["java_version"].startswith("25"), ready
        assert ready["params"]["loader_version"] == "0.20.1", ready

        boot = session.call(
            "boot",
            {
                "mc_version": "26.4.1",
                "java_version": 25,
                "mods_dir": str(built_mods),
                "bridge_jar": str(bridge_jar),
                "game_dir": str(game_dir),
                "side": "server",
                "runtime_mapping_namespace": "official",
            },
        )
        assert boot.get("ok") is True, f"boot failed: {boot}; events={session.events}"
        res = boot["result"]
        assert res["loader_version"] == "0.20.1", res
        assert res["mc_version"] == "26.4.1", res
        assert res["entrypoints_invoked"] == ["preLaunch", "main", "server"], res

        mods_by_id = {m["id"]: m for m in res["mods"]}
        assert "minecraft" in mods_by_id, mods_by_id
        assert "fabricloader" in mods_by_id, mods_by_id
        assert "ffs_m0_testmod" in mods_by_id, mods_by_id
        assert "ffs_m0_nested" in mods_by_id, mods_by_id
        assert mods_by_id["ffs_m0_testmod"]["nested_count"] >= 1, mods_by_id["ffs_m0_testmod"]

        log_messages = [e["params"]["message"] for e in session.events if e["event"] == "log"]
        assert any(
            "Loading Minecraft 26.4.1 with Fabric Loader 0.20.1" in m for m in log_messages
        ), f"Missing loader banner in logs: {log_messages}"

        # Mod stdout/stderr prints must arrive as structured JSON log events.
        stdout_logs = [
            e["params"]["message"]
            for e in session.events
            if e["event"] == "log" and e["params"]["stream"] == "stdout"
        ]
        stderr_logs = [
            e["params"]["message"]
            for e in session.events
            if e["event"] == "log" and e["params"]["stream"] == "stderr"
        ]
        assert any("[m0-testmod] preLaunch fired: jij-ok" in m for m in stdout_logs), stdout_logs
        assert any("[m0-testmod] main fired: jij-ok" in m for m in stdout_logs), stdout_logs
        assert any("[m0-testmod] server fired: jij-ok" in m for m in stdout_logs), stdout_logs
        assert any("[m0-testmod] stderr probe: jij-ok" in m for m in stderr_logs), stderr_logs

        ep_stages = {(e["params"]["stage"], e["params"]["mod_id"]) for e in session.events if e["event"] == "entrypoint"}
        assert ("preLaunch", "ffs_m0_testmod") in ep_stages, ep_stages
        assert ("main", "ffs_m0_testmod") in ep_stages, ep_stages
        assert ("server", "ffs_m0_testmod") in ep_stages, ep_stages

        mod_events = {e["params"]["id"]: e["params"] for e in session.events if e["event"] == "mod_loaded"}
        assert mod_events["ffs_m0_testmod"]["nested_count"] >= 1, mod_events

        ping = session.call("ping", {"seq": 42})
        assert ping.get("ok") is True, ping
        assert ping["result"]["seq"] == 42, ping
        assert isinstance(ping["result"]["uptime_ms"], int) and ping["result"]["uptime_ms"] >= 0, ping

        hook = session.call("call_test_hook", {"input": "hello-m0"})
        assert hook.get("ok") is True, hook
        assert hook["result"]["mutated"] is True, hook
        assert hook["result"]["output"] == "mixin[jij-ok]:bridge:hello-m0", hook

        unknown = session.call("does_not_exist", {})
        assert unknown.get("ok") is False, unknown
        assert unknown["error"]["code"] == "unknown_method", unknown

        stop = session.call("shutdown", {"reason": "stop", "timeout_ms": 5000})
        assert stop.get("ok") is True, stop
        assert stop["result"]["clean"] is True, stop

        rc = session.close()
        assert rc == 0, f"Expected exit code 0, got {rc}; stderr={session.stderr_lines}"
        assert_no_remap_cache(game_dir, built_mods)
    finally:
        session.kill_if_running()

    print("PASS: test-mod case (ready, banner, preLaunch/main/server, JiJ, Mixin mutation, stdout/stderr redirect, ping, unknown_method, clean shutdown, zero remap cache)")


def run_without_mods(java_bin: str, cp_jars: list[Path], bridge_jar: Path, workdir: Path) -> None:
    game_dir = workdir / "game-empty"
    empty_mods = workdir / "mods-empty"
    game_dir.mkdir(parents=True)
    empty_mods.mkdir(parents=True)

    session = BridgeSession(java_bin, cp_jars, bridge_jar, empty_mods, game_dir)
    try:
        ready = session.wait_event("ready")
        assert ready["params"]["protocol"] == 1, ready

        boot = session.call(
            "boot",
            {
                "mc_version": "26.4.1",
                "java_version": 25,
                "mods_dir": str(empty_mods),
                "bridge_jar": str(bridge_jar),
                "game_dir": str(game_dir),
                "side": "server",
                "runtime_mapping_namespace": "official",
            },
        )
        assert boot.get("ok") is True, boot
        assert boot["result"]["entrypoints_invoked"] == [], boot

        hook = session.call("call_test_hook", {"input": "plain"})
        assert hook.get("ok") is True, hook
        assert hook["result"]["mutated"] is False, hook
        assert hook["result"]["output"] == "bridge:plain", hook

        stop = session.call("shutdown", {"reason": "stop", "timeout_ms": 5000})
        assert stop.get("ok") is True and stop["result"]["clean"] is True, stop

        rc = session.close()
        assert rc == 0, f"Expected exit code 0, got {rc}"
        assert_no_remap_cache(game_dir, empty_mods)
    finally:
        session.kill_if_running()

    print("PASS: empty-mods case (unmutated bridge hook returns mutated=false, clean shutdown)")


def run_reject_bridge_on_cp(java_bin: str, cp_jars: list[Path], bridge_jar: Path, workdir: Path) -> None:
    game_dir = workdir / "game-bad-cp"
    empty_mods = workdir / "mods-bad-cp"
    game_dir.mkdir(parents=True)
    empty_mods.mkdir(parents=True)

    # Deliberately launch with bridge.jar on -cp to confirm the bridge rejects it loudly.
    bad_cp = os.pathsep.join(str(p) for p in [*cp_jars, bridge_jar])
    proc = subprocess.Popen(
        [
            java_bin,
            "-Dfabric.skipMcProvider=true",
            "-Dfabric.runtimeMappingNamespace=official",
            "-Dfabric.defaultModDistributionNamespace=official",
            f"-Dhorizon.fabric.bridgeDir={bridge_jar}",
            "-cp",
            bad_cp,
            "org.fastfabric.bridge.launcher.LoaderMain",
        ],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        encoding="utf-8",
        bufsize=1,
        cwd=str(game_dir),
    )
    try:
        assert proc.stdin is not None and proc.stdout is not None
        ready = json.loads(proc.stdout.readline())
        assert ready["event"] == "ready", ready
        proc.stdin.write(
            json.dumps(
                {
                    "id": 1,
                    "method": "boot",
                    "params": {
                        "mc_version": "26.4.1",
                        "java_version": 25,
                        "mods_dir": str(empty_mods),
                        "bridge_jar": str(bridge_jar),
                        "game_dir": str(game_dir),
                        "side": "server",
                        "runtime_mapping_namespace": "official",
                    },
                }
            )
            + "\n"
        )
        proc.stdin.flush()
        resp = None
        for line in proc.stdout:
            msg = json.loads(line)
            if msg.get("id") == 1:
                resp = msg
                break
        assert resp is not None and resp["ok"] is False, resp
        assert resp["error"]["code"] == "boot_failed", resp
        assert "MUST NOT be on the application classpath" in resp["error"]["message"], resp
        proc.stdin.write(json.dumps({"id": 2, "method": "shutdown", "params": {"reason": "test"}}) + "\n")
        proc.stdin.flush()
        assert proc.wait(timeout=10.0) == 0
    finally:
        if proc.poll() is None:
            proc.kill()
            proc.wait(timeout=5.0)

    print("PASS: guard case (bridge.jar accidentally placed on -cp is rejected)")


def main() -> int:
    runtime_dir = find_runtime_dir()
    java_bin = find_java()
    with tempfile.TemporaryDirectory(prefix="ffs-m0-bridge-") as tmp:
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

        launcher_jar = build_dir / "launcher.jar"
        bridge_jar = build_dir / "bridge.jar"
        built_mods = build_dir / "mods"
        runtime_jars = sorted(runtime_dir.glob("*.jar"))
        assert runtime_jars, f"No runtime JARs in {runtime_dir}"
        cp_jars = [*runtime_jars, launcher_jar]

        assert bridge_jar.resolve() not in {p.resolve() for p in cp_jars}

        run_with_test_mod(java_bin, cp_jars, bridge_jar, built_mods, workdir)
        run_without_mods(java_bin, cp_jars, bridge_jar, workdir)
        run_reject_bridge_on_cp(java_bin, cp_jars, bridge_jar, workdir)
    print("ALL M0 JAVA BRIDGE CHECKS PASSED")
    return 0


if __name__ == "__main__":
    sys.exit(main())
