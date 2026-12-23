#!/usr/bin/env python3
"""Measure startup-to-first-frame and snapshot timings for one or more phig binaries."""

from __future__ import annotations

import argparse
import fcntl
import hashlib
import json
import math
import os
import platform
import pty
import resource
import select
import signal
import statistics
import struct
import subprocess
import sys
import termios
import time
from pathlib import Path


FIXTURE_VERSION = 2
FIXTURE_PATHS = 100


def command_output(argv: list[str], cwd: Path | None = None) -> str:
    return subprocess.check_output(argv, cwd=cwd, text=True).strip()


def quiet_command_output(argv: list[str]) -> str:
    return subprocess.check_output(argv, text=True, stderr=subprocess.DEVNULL).strip()


def percentile(values: list[float], quantile: float) -> float:
    ordered = sorted(values)
    return ordered[max(0, math.ceil(len(ordered) * quantile) - 1)]


def timed_command(argv: list[str], cwd: Path | None = None) -> float:
    started = time.perf_counter_ns()
    subprocess.run(argv, cwd=cwd, check=True, stdout=subprocess.DEVNULL)
    return (time.perf_counter_ns() - started) / 1_000_000


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def fixture_metadata(repository: Path) -> dict[str, int] | None:
    try:
        return {
            "version": int(
                quiet_command_output(
                    ["git", "-C", str(repository), "config", "--get", "phig.benchmark.version"]
                )
            ),
            "commits": int(
                quiet_command_output(
                    ["git", "-C", str(repository), "rev-list", "--count", "HEAD"]
                )
            ),
            "declared_commits": int(
                quiet_command_output(
                    ["git", "-C", str(repository), "config", "--get", "phig.benchmark.commits"]
                )
            ),
            "paths": int(
                quiet_command_output(
                    ["git", "-C", str(repository), "config", "--get", "phig.benchmark.paths"]
                )
            ),
        }
    except (subprocess.CalledProcessError, FileNotFoundError, ValueError):
        return None


def valid_fixture(metadata: dict[str, int] | None, commits: int) -> bool:
    return metadata == {
        "version": FIXTURE_VERSION,
        "commits": commits,
        "declared_commits": commits,
        "paths": FIXTURE_PATHS,
    }


def ensure_fixture(root: Path, repository: Path, commits: int) -> dict[str, int]:
    metadata = fixture_metadata(repository)
    if not valid_fixture(metadata, commits):
        subprocess.run(
            [str(root / "scripts/make-benchmark-repo.sh"), str(repository), str(commits)],
            check=True,
        )
        metadata = fixture_metadata(repository)
    if not valid_fixture(metadata, commits):
        raise RuntimeError(f"benchmark fixture validation failed: {metadata!r}")
    assert metadata is not None
    return metadata


def rss_mib(value: float) -> float:
    # Darwin reports bytes; Linux and the BSDs used by CI report KiB.
    return value / (1024 * 1024) if sys.platform == "darwin" else value / 1024


def read_frame(master: int) -> bytes:
    ready, _, _ = select.select([master], [], [], 0.05)
    if not ready:
        return b""
    try:
        return os.read(master, 65536)
    except OSError:
        return b""


def first_useful_frame(
    binary: Path, repository: Path, marker: bytes, timeout: float
) -> tuple[float, float]:
    master, slave = pty.openpty()
    try:
        # A stable 100x28 viewport exercises the normal stacked layout.
        fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 28, 100, 0, 0))
        env = os.environ.copy()
        env.update({"TERM": "xterm-256color", "NO_COLOR": "1"})
        started = time.perf_counter_ns()
        process = subprocess.Popen(
            [str(binary), "--repo", str(repository), "--no-config", "--no-alt-screen"],
            stdin=slave,
            stdout=slave,
            stderr=slave,
            env=env,
            start_new_session=True,
            close_fds=True,
        )
        os.close(slave)
        slave = -1
        output = bytearray()
        child_usage: resource.struct_rusage | None = None

        def reap(options: int) -> resource.struct_rusage | None:
            nonlocal child_usage
            waited, status, usage = os.wait4(process.pid, options)
            if waited == process.pid:
                process.returncode = os.waitstatus_to_exitcode(status)
                child_usage = usage
                return usage
            return None

        def measure_frame() -> float | None:
            deadline = time.monotonic() + timeout
            while time.monotonic() < deadline:
                output.extend(read_frame(master))
                if marker in output:
                    return (time.perf_counter_ns() - started) / 1_000_000
                if reap(os.WNOHANG) is not None:
                    break
            return None

        observed_ms = measure_frame()
        if observed_ms is None:
            if child_usage is None:
                os.killpg(process.pid, signal.SIGKILL)
                reap(0)
            raise RuntimeError(
                f"first useful frame omitted {marker!r}: {bytes(output[-400:])!r}"
            )

        # q is idempotent at the root; retry it until exit under a bounded deadline.
        exit_deadline = time.monotonic() + 3
        while child_usage is None and time.monotonic() < exit_deadline:
            try:
                os.write(master, b"q")
            except OSError:
                pass
            # A busy history screen can fill the PTY after the first marker.
            # Continue draining so the child can finish painting and read q.
            read_frame(master)
            reap(os.WNOHANG)
        if child_usage is None:
            os.killpg(process.pid, signal.SIGKILL)
            reap(0)
            raise RuntimeError("phig did not exit after first-frame measurement")
        if process.returncode != 0:
            raise RuntimeError(f"phig exited {process.returncode} after first useful frame")
        return observed_ms, rss_mib(float(child_usage.ru_maxrss))
    finally:
        if slave >= 0:
            os.close(slave)
        os.close(master)


def parse_binary(spec: str, index: int) -> tuple[str, Path]:
    if "=" in spec:
        name, raw = spec.split("=", 1)
        name = name.strip() or f"binary-{index}"
    else:
        raw = spec
        name = Path(spec).name or f"binary-{index}"
    return name, Path(raw)


def resolve_binaries(specs: list[str], root: Path) -> list[tuple[str, Path]]:
    parsed: list[tuple[str, Path]] = []
    used: set[str] = set()
    for index, spec in enumerate(specs, start=1):
        name, path = parse_binary(spec, index)
        if not path.is_absolute():
            path = (root / path).resolve()
        if name in used:
            base = name
            suffix = 2
            while f"{base}-{suffix}" in used:
                suffix += 1
            name = f"{base}-{suffix}"
        used.add(name)
        parsed.append((name, path))
    return parsed


def measure_binary(
    binary: Path,
    repository: Path,
    marker: bytes,
    snapshot_samples: int,
    pty_samples: int,
) -> dict[str, object]:
    snapshot = [str(binary), "--repo", str(repository), "snapshot", "log"]
    for _ in range(3):
        subprocess.run(snapshot, check=True, stdout=subprocess.DEVNULL)
    snapshot_ms = [timed_command(snapshot) for _ in range(snapshot_samples)]
    frame_samples = [
        first_useful_frame(binary, repository, marker, timeout=10)
        for _ in range(pty_samples)
    ]
    frame_ms = [sample[0] for sample in frame_samples]
    frame_rss_mib = [sample[1] for sample in frame_samples]
    size_bytes = binary.stat().st_size
    try:
        version = command_output([str(binary), "--version"])
    except (subprocess.CalledProcessError, FileNotFoundError):
        version = None
    return {
        "path": str(binary),
        "version": version,
        "sha256": sha256_file(binary),
        "size_bytes": size_bytes,
        "size_mib": round(size_bytes / (1024 * 1024), 3),
        "samples": {"snapshot": snapshot_samples, "first_useful_frame": pty_samples},
        "snapshot_ms": {
            "p50": round(statistics.median(snapshot_ms), 3),
            "p95": round(percentile(snapshot_ms, 0.95), 3),
        },
        "first_frame_ms": {
            "p50": round(statistics.median(frame_ms), 3),
            "p95": round(percentile(frame_ms, 0.95), 3),
        },
        "peak_rss_mib": round(max(frame_rss_mib), 3),
    }


def ratio(numerator: float, denominator: float) -> float | None:
    if denominator == 0:
        return None
    return round(numerator / denominator, 3)


def compare(label: str, result: dict[str, object], baseline_label: str, baseline: dict[str, object]) -> dict[str, object]:
    snapshot = result["snapshot_ms"]
    baseline_snapshot = baseline["snapshot_ms"]
    frame = result["first_frame_ms"]
    baseline_frame = baseline["first_frame_ms"]
    return {
        "baseline": baseline_label,
        "candidate": label,
        "snapshot_p50_ratio": ratio(snapshot["p50"], baseline_snapshot["p50"]),
        "snapshot_p95_ratio": ratio(snapshot["p95"], baseline_snapshot["p95"]),
        "first_frame_p50_ratio": ratio(frame["p50"], baseline_frame["p50"]),
        "first_frame_p95_ratio": ratio(frame["p95"], baseline_frame["p95"]),
        "size_ratio": ratio(result["size_mib"], baseline["size_mib"]),
        "snapshot_p50_delta_ms": round(snapshot["p50"] - baseline_snapshot["p50"], 3),
        "first_frame_p50_delta_ms": round(frame["p50"] - baseline_frame["p50"], 3),
    }


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Measure phig startup-to-first-frame and snapshot timings for given binaries."
    )
    parser.add_argument("--repository", type=Path, default=Path(os.environ.get("TMPDIR", "/tmp")) / "phig-benchmark")
    parser.add_argument("--commits", type=int, default=1000)
    parser.add_argument("--snapshot-samples", type=int, default=20)
    parser.add_argument("--pty-samples", type=int, default=10)
    parser.add_argument("--snapshot-p95-ms", type=float, default=500)
    parser.add_argument("--first-frame-p95-ms", type=float, default=1000)
    parser.add_argument("--binary-max-mib", type=float, default=15)
    parser.add_argument(
        "--binary",
        action="append",
        dest="binaries",
        metavar="NAME=PATH",
        help="binary to measure (repeatable; default: blood=target/release/phig)",
    )
    parser.add_argument("--marker", help="text expected in the first TUI frame (default: short HEAD)")
    parser.add_argument("--skip-build", action="store_true", help=argparse.SUPPRESS)
    parser.add_argument("--binary-source", help=argparse.SUPPRESS)
    parser.add_argument("--validate-fixture-only", action="store_true")
    parser.add_argument("--json", action="store_true")
    args = parser.parse_args()
    if min(args.commits, args.snapshot_samples, args.pty_samples) < 1:
        parser.error("commit and sample counts must be positive")

    root = Path(__file__).resolve().parent.parent
    fixture = ensure_fixture(root, args.repository, args.commits)
    if args.validate_fixture_only:
        print(json.dumps(fixture, sort_keys=True))
        return 0

    specs = args.binaries or ["blood=target/release/phig"]
    binaries = resolve_binaries(specs, root)
    for label, binary in binaries:
        if not binary.is_file():
            raise RuntimeError(f"{label} binary is missing: {binary}")
        if not os.access(binary, os.X_OK):
            raise RuntimeError(f"{label} binary is not executable: {binary}")

    marker = (
        args.marker.encode()
        if args.marker is not None
        else command_output(
            ["git", "-C", str(args.repository), "rev-parse", "--short=8", "HEAD"]
        ).encode()
    )
    results: dict[str, object] = {}
    for label, binary in binaries:
        results[label] = measure_binary(
            binary, args.repository, marker, args.snapshot_samples, args.pty_samples
        )

    comparisons = []
    if binaries:
        baseline_label = binaries[0][0]
        baseline = results[baseline_label]
        for label, _binary in binaries[1:]:
            comparisons.append(compare(label, results[label], baseline_label, baseline))

    failures: list[str] = []
    for label, result in results.items():
        if result["snapshot_ms"]["p95"] > args.snapshot_p95_ms:
            failures.append(f"{label}: warm snapshot p95")
        if result["first_frame_ms"]["p95"] > args.first_frame_p95_ms:
            failures.append(f"{label}: PTY first useful frame p95")
        if result["size_mib"] > args.binary_max_mib:
            failures.append(f"{label}: binary size")

    output = {
        "source_commit": command_output(["git", "rev-parse", "HEAD"], root),
        "source_dirty": bool(command_output(["git", "status", "--porcelain"], root)),
        "fixture_commit": command_output(["git", "-C", str(args.repository), "rev-parse", "HEAD"]),
        "fixture_commits": fixture["commits"],
        "fixture_paths": fixture["paths"],
        "fixture_version": fixture["version"],
        "platform": platform.platform(),
        "machine": platform.machine(),
        "python": platform.python_version(),
        "git": command_output(["git", "--version"]),
        "binaries": results,
        "comparisons": comparisons,
        "gates": {
            "warm_snapshot_p95_ms": args.snapshot_p95_ms,
            "first_useful_frame_p95_ms": args.first_frame_p95_ms,
            "binary_max_mib": args.binary_max_mib,
        },
        "passed": not failures,
        "failures": failures,
    }
    print(json.dumps(output, sort_keys=True) if args.json else json.dumps(output, indent=2, sort_keys=True))
    return 0 if not failures else 1


if __name__ == "__main__":
    raise SystemExit(main())
