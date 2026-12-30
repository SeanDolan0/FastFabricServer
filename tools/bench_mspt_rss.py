#!/usr/bin/env python3
"""Zero-dependency benchmark harness measuring server startup, process-tree RSS, and shutdown.

Supports comparing arbitrary server commands (`--run "Label::cmd ..."`, supporting `{workdir}` and
`{port}` placeholders) as well as a convenience `--horizon-bin` / `--resources` target. Reads
process-tree RSS (`VmRSS` / `VmHWM`) directly from Linux `/proc/<pid>/status`.
"""

from __future__ import annotations

import argparse
from dataclasses import asdict, dataclass
import json
import os
from pathlib import Path
import re
import shlex
import signal
import socket
import statistics
import subprocess
import sys
import tempfile
import threading
import time

DONE_RE = re.compile(r"Done \(([0-9]+(?:\.[0-9]+)?)s\)!")


@dataclass
class RunResult:
    label: str
    startup_ms: float
    server_done_s: float | None
    steady_rss_mib: float
    peak_rss_mib: float
    peak_hwm_mib: float
    child_count_peak: int
    shutdown_ms: float
    exit_code: int
    orphans_after_exit: int


def pick_free_port() -> int:
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
        s.bind(("127.0.0.1", 0))
        return int(s.getsockname()[1])


def _read_children(pid: int) -> list[int]:
    children: list[int] = []
    # Check task/*/children first (Linux 3.5+), then fall back to scanning /proc/*/status PPid.
    task_dir = Path(f"/proc/{pid}/task")
    if task_dir.is_dir():
        found_file = False
        for t in task_dir.iterdir():
            ch_file = t / "children"
            if ch_file.is_file():
                found_file = True
                try:
                    raw = ch_file.read_text(encoding="ascii").strip()
                except OSError:
                    continue
                if raw:
                    children.extend(int(x) for x in raw.split())
        if found_file:
            return children

    target = str(pid)
    for entry in Path("/proc").iterdir():
        if not entry.name.isdigit():
            continue
        try:
            text = (entry / "status").read_text(encoding="ascii", errors="ignore")
        except OSError:
            continue
        for line in text.splitlines():
            if line.startswith("PPid:"):
                if line.split()[1] == target:
                    children.append(int(entry.name))
                break
    return children


def collect_process_tree(root_pid: int) -> list[int]:
    """Return `root_pid` plus all live descendant PIDs (BFS, cycle-safe)."""
    seen: set[int] = set()
    queue = [root_pid]
    result: list[int] = []
    while queue:
        pid = queue.pop(0)
        if pid in seen:
            continue
        seen.add(pid)
        if not Path(f"/proc/{pid}").is_dir():
            continue
        result.append(pid)
        queue.extend(_read_children(pid))
    return result


def read_rss_hwm_kib(pid: int) -> tuple[int, int]:
    """Return `(VmRSS_KiB, VmHWM_KiB)` for `pid`, or `(0, 0)` if exited."""
    try:
        text = Path(f"/proc/{pid}/status").read_text(encoding="ascii", errors="ignore")
    except OSError:
        return 0, 0
    rss = 0
    hwm = 0
    for line in text.splitlines():
        if line.startswith("VmRSS:"):
            parts = line.split()
            if len(parts) >= 2:
                rss = int(parts[1])
        elif line.startswith("VmHWM:"):
            parts = line.split()
            if len(parts) >= 2:
                hwm = int(parts[1])
    return rss, hwm


def sample_tree_memory(root_pid: int) -> tuple[int, int, int]:
    """Return `(total_rss_kib, total_hwm_kib, child_count)` for `root_pid`'s process tree."""
    pids = collect_process_tree(root_pid)
    total_rss = 0
    total_hwm = 0
    for pid in pids:
        rss, hwm = read_rss_hwm_kib(pid)
        total_rss += rss
        total_hwm += hwm
    child_count = max(0, len([p for p in pids if p != root_pid]))
    return total_rss, total_hwm, child_count


def _kill_process_group(proc: subprocess.Popen[str]) -> None:
    try:
        os.killpg(proc.pid, signal.SIGKILL)
    except ProcessLookupError:
        pass
    try:
        proc.wait(timeout=5.0)
    except subprocess.TimeoutExpired:
        proc.kill()
        proc.wait(timeout=5.0)


def run_benchmark(
    label: str,
    cmd_template: list[str],
    steady_secs: float = 1.0,
    sample_interval: float = 0.05,
    startup_timeout: float = 60.0,
    shutdown_timeout: float = 15.0,
    stop_command: str = "stop\n",
    extra_env: dict[str, str] | None = None,
) -> RunResult:
    with tempfile.TemporaryDirectory(prefix="ffs-bench-") as tmp:
        workdir = Path(tmp)
        port = pick_free_port()
        (workdir / "eula.txt").write_text("eula=true\n", encoding="utf-8")
        (workdir / "server.properties").write_text(
            f"server-ip=127.0.0.1\nserver-port={port}\nonline-mode=false\nview-distance=4\n",
            encoding="utf-8",
        )

        cmd = [part.format(workdir=str(workdir), port=str(port)) for part in cmd_template]
        env = os.environ.copy()
        env.setdefault("HORIZON_NO_AUDIO", "1")
        env.setdefault("HORIZON_LAUNCHER_NO_SELF_UPDATE", "1")
        env["HORIZON_HOME"] = str(workdir / "horizon-home")
        env["XDG_DATA_HOME"] = str(workdir / "xdg-data")
        env["XDG_CONFIG_HOME"] = str(workdir / "xdg-config")
        if extra_env:
            env.update(extra_env)

        ready_event = threading.Event()
        server_done_holder: list[float] = []
        output_tail: list[str] = []
        tail_lock = threading.Lock()

        t_start = time.monotonic()
        proc = subprocess.Popen(
            cmd,
            cwd=str(workdir),
            env=env,
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
            encoding="utf-8",
            errors="replace",
            bufsize=1,
            start_new_session=True,
        )

        def reader() -> None:
            assert proc.stdout is not None
            for line in proc.stdout:
                stripped = line.rstrip("\n")
                with tail_lock:
                    output_tail.append(stripped)
                    if len(output_tail) > 80:
                        del output_tail[0]
                match = DONE_RE.search(stripped)
                if match and not ready_event.is_set():
                    server_done_holder.append(float(match.group(1)))
                    ready_event.set()

        reader_thread = threading.Thread(target=reader, daemon=True)
        reader_thread.start()

        peak_rss_kib = 0
        peak_hwm_kib = 0
        child_count_peak = 0
        steady_samples_kib: list[int] = []
        stop_sampling = threading.Event()
        in_steady = threading.Event()

        def sampler() -> None:
            nonlocal peak_rss_kib, peak_hwm_kib, child_count_peak
            while not stop_sampling.is_set():
                if proc.poll() is not None:
                    break
                rss, hwm, children = sample_tree_memory(proc.pid)
                if rss > peak_rss_kib:
                    peak_rss_kib = rss
                if hwm > peak_hwm_kib:
                    peak_hwm_kib = hwm
                if children > child_count_peak:
                    child_count_peak = children
                if in_steady.is_set() and rss > 0:
                    steady_samples_kib.append(rss)
                stop_sampling.wait(sample_interval)

        sampler_thread = threading.Thread(target=sampler, daemon=True)
        sampler_thread.start()

        try:
            if not ready_event.wait(timeout=startup_timeout):
                with tail_lock:
                    tail = "\n".join(output_tail[-25:])
                raise TimeoutError(
                    f"Benchmark {label!r} timed out waiting for ready marker after {startup_timeout}s.\n{tail}"
                )
            startup_ms = (time.monotonic() - t_start) * 1000.0

            in_steady.set()
            if steady_secs > 0:
                time.sleep(steady_secs)
            # Capture one final synchronous sample in case steady_secs was very short.
            rss, hwm, children = sample_tree_memory(proc.pid)
            if rss > peak_rss_kib:
                peak_rss_kib = rss
            if hwm > peak_hwm_kib:
                peak_hwm_kib = hwm
            if children > child_count_peak:
                child_count_peak = children
            if rss > 0:
                steady_samples_kib.append(rss)

            t_stop = time.monotonic()
            if proc.stdin is not None:
                try:
                    proc.stdin.write(stop_command)
                    proc.stdin.flush()
                except BrokenPipeError:
                    pass

            try:
                exit_code = proc.wait(timeout=shutdown_timeout)
            except subprocess.TimeoutExpired:
                _kill_process_group(proc)
                exit_code = -9
            shutdown_ms = (time.monotonic() - t_stop) * 1000.0
        finally:
            stop_sampling.set()
            if proc.poll() is None:
                _kill_process_group(proc)
            sampler_thread.join(timeout=2.0)
            reader_thread.join(timeout=2.0)

        remaining_descendants = [p for p in collect_process_tree(proc.pid) if p != proc.pid]
        steady_kib = statistics.median(steady_samples_kib) if steady_samples_kib else peak_rss_kib

        return RunResult(
            label=label,
            startup_ms=round(startup_ms, 2),
            server_done_s=server_done_holder[0] if server_done_holder else None,
            steady_rss_mib=round(steady_kib / 1024.0, 2),
            peak_rss_mib=round(peak_rss_kib / 1024.0, 2),
            peak_hwm_mib=round(peak_hwm_kib / 1024.0, 2),
            child_count_peak=child_count_peak,
            shutdown_ms=round(shutdown_ms, 2),
            exit_code=exit_code,
            orphans_after_exit=len(remaining_descendants),
        )


def summarize_results(results: list[RunResult]) -> list[dict[str, object]]:
    grouped: dict[str, list[RunResult]] = {}
    for r in results:
        grouped.setdefault(r.label, []).append(r)

    summaries: list[dict[str, object]] = []
    for label, runs in grouped.items():
        summaries.append(
            {
                "label": label,
                "runs": len(runs),
                "startup_ms_median": round(statistics.median(r.startup_ms for r in runs), 2),
                "steady_rss_mib_median": round(statistics.median(r.steady_rss_mib for r in runs), 2),
                "peak_rss_mib_max": round(max(r.peak_rss_mib for r in runs), 2),
                "child_count_peak": max(r.child_count_peak for r in runs),
                "shutdown_ms_median": round(statistics.median(r.shutdown_ms for r in runs), 2),
                "exit_codes": [r.exit_code for r in runs],
                "orphans_total": sum(r.orphans_after_exit for r in runs),
            }
        )
    return summaries


def format_markdown_table(summaries: list[dict[str, object]]) -> str:
    lines = [
        "| Config | Runs | Startup (ms) | Steady RSS (MiB) | Peak RSS (MiB) | Child Procs | Shutdown (ms) | Orphans |",
        "| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |",
    ]
    for s in summaries:
        lines.append(
            f"| {s['label']} | {s['runs']} | {s['startup_ms_median']:.1f} | "
            f"{s['steady_rss_mib_median']:.1f} | {s['peak_rss_mib_max']:.1f} | "
            f"{s['child_count_peak']} | {s['shutdown_ms_median']:.1f} | {s['orphans_total']} |"
        )
    return "\n".join(lines)


def run_self_test() -> int:
    # 1. Single-process baseline
    single_script = (
        "import sys; "
        "print('Done (0.010s)!', flush=True); "
        "sys.stdin.readline(); "
    )
    res_single = run_benchmark(
        label="single",
        cmd_template=[sys.executable, "-c", single_script],
        steady_secs=0.25,
        sample_interval=0.05,
        startup_timeout=10.0,
        shutdown_timeout=5.0,
    )
    assert res_single.exit_code == 0, res_single
    assert res_single.server_done_s == 0.010, res_single
    assert res_single.child_count_peak == 0, res_single
    assert res_single.peak_rss_mib > 0.0, res_single
    assert res_single.orphans_after_exit == 0, res_single

    # 2. Parent + child holding ~20 MiB buffer (verifies recursive tree RSS summing)
    tree_script = (
        "import subprocess, sys; "
        "child = subprocess.Popen([sys.executable, '-c', "
        "'import sys; buf = bytearray(20 * 1024 * 1024); buf[::4096] = b\"x\" * (len(buf)//4096); "
        "print(\"child-ready\", flush=True); sys.stdin.read()'], "
        "stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True); "
        "assert child.stdout.readline().strip() == 'child-ready'; "
        "print('Done (0.123s)!', flush=True); "
        "sys.stdin.readline(); "
        "child.stdin.close(); child.wait(timeout=5)"
    )
    res_tree = run_benchmark(
        label="with-child",
        cmd_template=[sys.executable, "-c", tree_script],
        steady_secs=0.35,
        sample_interval=0.05,
        startup_timeout=10.0,
        shutdown_timeout=5.0,
    )
    assert res_tree.exit_code == 0, res_tree
    assert res_tree.server_done_s == 0.123, res_tree
    assert res_tree.child_count_peak >= 1, res_tree
    assert res_tree.peak_rss_mib >= res_single.peak_rss_mib + 16.0, (res_single, res_tree)
    assert res_tree.orphans_after_exit == 0, res_tree

    summaries = summarize_results([res_single, res_tree])
    table = format_markdown_table(summaries)
    assert "| single |" in table and "| with-child |" in table, table
    payload = json.dumps({"summaries": summaries, "runs": [asdict(res_single), asdict(res_tree)]})
    parsed = json.loads(payload)
    assert len(parsed["summaries"]) == 2

    print(table)
    print("ALL BENCH HARNESS SELF-TESTS PASSED")
    return 0


def parse_run_spec(spec: str) -> tuple[str, list[str]]:
    if "::" not in spec:
        raise argparse.ArgumentTypeError(f"--run must be 'Label::command', got {spec!r}")
    label, cmd = spec.split("::", 1)
    label = label.strip()
    parts = shlex.split(cmd)
    if not label or not parts:
        raise argparse.ArgumentTypeError(f"Invalid --run spec: {spec!r}")
    return label, parts


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--self-test", action="store_true", help="verify RSS tree summing & formatting")
    parser.add_argument("--run", action="append", default=[], help="benchmark target as 'Label::command'")
    parser.add_argument("--horizon-bin", default=None, help="optional path to horizon-client binary")
    parser.add_argument("--resources", default=None, help="path to prepared Horizon resources dir")
    parser.add_argument("--mods-dir", default=None, help="optional mods dir for --horizon-bin")
    parser.add_argument("--label", default="horizon")
    parser.add_argument("--repeat", type=int, default=1)
    parser.add_argument("--steady-secs", type=float, default=2.0)
    parser.add_argument("--sample-interval", type=float, default=0.1)
    parser.add_argument("--startup-timeout", type=float, default=60.0)
    parser.add_argument("--shutdown-timeout", type=float, default=15.0)
    parser.add_argument("--json-out", default=None)
    args = parser.parse_args()

    if args.self_test:
        return run_self_test()

    targets: list[tuple[str, list[str]]] = [parse_run_spec(s) for s in args.run]
    if args.horizon_bin:
        cmd = [args.horizon_bin, "--dedicated", "--nogui"]
        if args.resources:
            cmd.extend(["--resources", args.resources])
        if args.mods_dir:
            cmd.extend(["--mods-dir", args.mods_dir])
        targets.append((args.label, cmd))

    if not targets:
        parser.error("Provide at least one --run 'Label::cmd', --horizon-bin, or --self-test")

    results: list[RunResult] = []
    for label, cmd in targets:
        for _ in range(args.repeat):
            results.append(
                run_benchmark(
                    label=label,
                    cmd_template=cmd,
                    steady_secs=args.steady_secs,
                    sample_interval=args.sample_interval,
                    startup_timeout=args.startup_timeout,
                    shutdown_timeout=args.shutdown_timeout,
                )
            )

    summaries = summarize_results(results)
    print(format_markdown_table(summaries))
    if args.json_out:
        out_path = Path(args.json_out)
        out_path.parent.mkdir(parents=True, exist_ok=True)
        out_path.write_text(
            json.dumps({"summaries": summaries, "runs": [asdict(r) for r in results]}, indent=2) + "\n",
            encoding="utf-8",
        )
    return 0


if __name__ == "__main__":
    sys.exit(main())
