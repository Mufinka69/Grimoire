#!/usr/bin/env python3
"""Run the P1 isolation and offline typesetting tests on fixed fixtures."""

import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import socket
import subprocess
import tempfile
import time
import uuid


HERE = Path(__file__).resolve().parent
CORPUS = HERE.parents[1] / "tests" / "fixtures" / "latex"


def sha256(path):
    with path.open("rb") as source:
        return hashlib.file_digest(source, "sha256").hexdigest()


def verify_profile(profile):
    manifest = json.loads((HERE / "profile.json").read_text())
    engine = profile / "tectonic"
    if engine.is_symlink() or not engine.is_file() or sha256(engine) != manifest["engineSha256"]:
        raise ValueError("Niepoprawne binarium Tectonic.")
    bundle = profile / "bundle"
    if (bundle.is_symlink() or not bundle.is_dir()
            or {path.name for path in bundle.iterdir()} != set(manifest["files"])):
        raise ValueError("Niekompletny lub nadmiarowy zestaw plików profilu.")
    for name, digest in manifest["files"].items():
        resource = bundle / name
        if resource.is_symlink() or not resource.is_file() or sha256(resource) != digest:
            raise ValueError(f"Niezgodna suma pliku {name}.")


def run(helper, mode, *args, mounts=(), seconds=30, trace=None, unit=None):
    env = {**os.environ, "LC_ALL": "C"}
    sandbox = [
        "bwrap", "--unshare-all", "--unshare-user", "--disable-userns", "--die-with-parent",
        "--new-session", "--clearenv", "--dev", "/dev",
        "--size", str(64 * 1024 * 1024), "--tmpfs", "/work", "--chdir", "/work",
        "--setenv", "HOME", "/work", "--setenv", "XDG_CACHE_HOME", "/work/cache",
        "--setenv", "TMPDIR", "/work", "--ro-bind", str(helper), "/bin/p1-probe",
    ]
    for src, dst in mounts:
        sandbox.extend(("--ro-bind", str(src), dst))
    sandbox += ["--", "/bin/p1-probe", mode, *args]
    if trace:
        sandbox = ["strace", "-f", "-qq", "-s", "300", "-e", "trace=network,%file",
                   "-o", str(trace), *sandbox]

    service = [
        "systemd-run", "--user", "--wait", "--pipe", "--collect",
        "-p", "MemoryMax=512M", "-p", "MemorySwapMax=0", "-p", "TasksMax=32",
        "-p", "CPUQuota=100%", "-p", f"RuntimeMaxSec={seconds}s",
        "-p", "TimeoutStopSec=1s", "-p", "KillMode=control-group",
    ]
    if unit:
        service.extend(("--unit", unit))
    return subprocess.run([*service, *sandbox], check=False, stdin=subprocess.DEVNULL,
                          capture_output=True, timeout=seconds + 10, env=env)


def expect(result, predicate, label):
    if not predicate:
        raise RuntimeError(f"{label}: kod {result.returncode}\n{result.stderr.decode(errors='replace')}")
    print(label, flush=True)


def test_isolation(helper, directory):
    sentinel = directory / "outside"
    sentinel.write_text("T06 control", encoding="utf-8")
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        listener.listen()
        result = run(helper, "isolation", str(sentinel), str(listener.getsockname()[1]))
    expect(result, result.returncode == 0, "Plik hosta, sieć hosta i limit tmpfs 64 MiB: OK")
    for mode, seconds, failure in (("timeout", 2, b"result: timeout"), ("memory", 30, b"result: oom-kill")):
        result = run(helper, mode, seconds=seconds)
        expect(result, result.returncode != 0 and failure in result.stderr
               and f"T06 {mode} probe started".encode() in result.stderr,
               f"Limit cgroup ({mode}): OK")


def observe_cancellation_group(unit):
    deadline = time.monotonic() + 8
    while time.monotonic() < deadline:
        result = subprocess.run(
            ["systemctl", "--user", "show", unit, "--property=ControlGroup", "--value"],
            capture_output=True, text=True, timeout=4, check=False,
        )
        path = result.stdout.strip()
        if result.returncode == 0 and path.startswith("/") and Path(path).name == unit:
            group = Path("/sys/fs/cgroup") / path.lstrip("/")
            try:
                for pid in (group / "cgroup.procs").read_text().split():
                    try:
                        command = Path(f"/proc/{pid}/cmdline").read_bytes()
                    except FileNotFoundError:
                        continue
                    if command == b"/bin/p1-probe\0timeout\0":
                        return group, int(pid)
            except FileNotFoundError:
                pass
        time.sleep(0.05)
    raise RuntimeError(f"Nie zaobserwowano procesu próby w cgroup {unit}.")


def test_cancellation(helper, report):
    unit = f"mathnotes-t06-{uuid.uuid4()}.service"
    with ThreadPoolExecutor(max_workers=1) as pool:
        future = pool.submit(run, helper, "timeout", unit=unit)
        try:
            group, pid = observe_cancellation_group(unit)
            limits = {"memory.max": "536870912", "memory.swap.max": "0", "pids.max": "32"}
            observed = {name: (group / name).read_text().strip() for name in limits}
            for name, value in limits.items():
                if observed[name] != value:
                    raise RuntimeError(f"Niezgodny limit {name} jednostki {unit}.")
            observed["cpu.max"] = (group / "cpu.max").read_text().strip()
            quota, period = observed["cpu.max"].split()
            if quota != period:
                raise RuntimeError(f"Niezgodny limit CPU jednostki {unit}.")
        finally:
            stopped = subprocess.run(["systemctl", "--user", "stop", unit], capture_output=True,
                                     text=True, timeout=8, check=False)
        result = future.result()
    try:
        events = dict(line.split() for line in (group / "cgroup.events").read_text().splitlines())
    except FileNotFoundError:
        events = None
    empty = events is None or events.get("populated") == "0"
    (report / "cancellation.json").write_text(json.dumps({
        "unit": unit, "cgroup": str(group), "observedPid": pid, "limits": observed,
        "stopExitCode": stopped.returncode, "cgroupEventsAfterStop": events,
        "systemdRunStderr": result.stderr.decode(errors="replace"),
    }, indent=2) + "\n")
    expect(result, stopped.returncode == 0 and empty and b"result: timeout" not in result.stderr,
           f"Anulowanie i pusta cgroup ({unit}): OK")


def process_opened(calls, path, pid=None):
    process = re.escape(pid) if pid is not None else r"\d+"
    pattern = rf'^\s*{process}\s+(?:open\(|openat2?\([^,]+, )"{re.escape(path)}",.*\)\s+=\s+\d+'
    return bool(re.search(pattern, calls, re.MULTILINE))


def compile_fixture(helper, profile, source, trace, bundle=None):
    result = run(helper, "compile", mounts=(
        (profile / "tectonic", "/resources/tectonic"),
        (bundle or profile / "bundle", "/resources/bundle"),
        (source, "/input/document.tex"),
    ), trace=trace)
    # Bubblewrap uses AF_NETLINK and AF_UNIX for sandbox setup. Neither is IP/DNS egress.
    calls = trace.read_text()
    engine = re.search(r'^\s*(\d+)\s+execve\("/resources/tectonic",.*\)\s+=\s+0$', calls, re.MULTILINE)
    if not engine or not process_opened(calls[engine.start():], "/input/document.tex", engine[1]):
        raise RuntimeError(f"{source.name}: niekompletny ślad uruchomienia Tectonic")
    if "AF_INET" in calls:
        raise RuntimeError(f"{source.name}: wykryto wywołanie sieci IP")
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("profile", type=Path, help="katalog z przypiętym binarium i bundlem")
    parser.add_argument("report", type=Path, help="nowy katalog na wyniki i ślady strace")
    args = parser.parse_args()
    profile, report = args.profile.resolve(), args.report.resolve()
    verify_profile(profile)
    report.mkdir(mode=0o700)
    with tempfile.TemporaryDirectory(prefix="mathnotes-t06-") as temp:
        directory = Path(temp)
        helper = directory / "probe"
        subprocess.run(["cc", "-static", "-O2", "-Wall", "-Wextra", str(HERE / "probe.c"),
                        "-o", str(helper)], check=True)
        test_isolation(helper, directory)
        test_cancellation(helper, report)

        for source in sorted(CORPUS.glob("*.tex")):
            result = compile_fixture(helper, profile, source, report / f"{source.stem}.strace")
            expect(result, result.returncode == 0 and result.stdout.startswith(b"%PDF-"),
                   f"{source.name}: PDF, brak wywołań IP")
            (report / f"{source.stem}.pdf").write_bytes(result.stdout)
            (report / f"{source.stem}.log").write_bytes(result.stderr)

        invalid = CORPUS / "errors" / "undefined.tex"
        result = compile_fixture(helper, profile, invalid, report / "undefined.strace")
        expect(result, result.returncode != 0 and b"Undefined control sequence" in result.stderr
               and not result.stdout, "Niezdefiniowane makro: diagnostyka, brak PDF i wywołań IP")
        (report / "undefined.log").write_bytes(result.stderr)

        reduced = directory / "missing"
        shutil.copytree(profile / "bundle", reduced)
        (reduced / "polish.ldf").unlink()
        result = compile_fixture(helper, profile, CORPUS / "polski.tex", report / "missing.strace", reduced)
        expect(result, result.returncode != 0 and b"polish" in result.stderr and not result.stdout,
               "Brak polish.ldf: diagnostyka, brak PDF i wywołań IP")
        (report / "missing.log").write_bytes(result.stderr)


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, RuntimeError, subprocess.SubprocessError) as error:
        raise SystemExit(str(error)) from error
