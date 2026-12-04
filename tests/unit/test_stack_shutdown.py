"""The serving process a run launches must not outlive the run (exp-99's oMLX orphan)."""
from __future__ import annotations

import subprocess
import sys
import textwrap

import yaml

from retort.playpen.stack_reload import OmlxStackManager


def _manager(tmp_path):
    reg = tmp_path / "stacks.yaml"
    reg.write_text(yaml.safe_dump({
        "serving": {"log": str(tmp_path / "serve.log"), "port": 1},
        "presets": {"p": {"model": "m"}},
    }))
    return OmlxStackManager(reg)


def _alive(pid: int) -> bool:
    return subprocess.run(["kill", "-0", str(pid)], capture_output=True).returncode == 0


def test_shutdown_stops_what_it_launched_including_children(tmp_path):
    mgr = _manager(tmp_path)
    # a "server" that forks a worker, like omlx-cli -> omlx-server
    mgr._launch([sys.executable, "-c", textwrap.dedent("""
        import subprocess, sys, time
        subprocess.Popen([sys.executable, "-c", "import time; time.sleep(60)"])
        time.sleep(60)
    """)])
    proc = mgr._launched[0]
    child = None
    for _ in range(50):
        out = subprocess.run(["pgrep", "-P", str(proc.pid)], capture_output=True, text=True).stdout.split()
        if out:
            child = int(out[0])
            break
        subprocess.run(["sleep", "0.1"])
    assert child and _alive(child)
    assert mgr.shutdown() == [proc.pid]
    subprocess.run(["sleep", "0.3"])
    assert not _alive(proc.pid) and not _alive(child)
    assert mgr.shutdown() == []                     # idempotent


def test_shutdown_leaves_processes_it_did_not_launch(tmp_path):
    mgr = _manager(tmp_path)
    other = subprocess.Popen([sys.executable, "-c", "import time; time.sleep(30)"],
                             start_new_session=True)
    try:
        assert mgr.shutdown() == []
        assert other.poll() is None
    finally:
        other.kill()
        other.wait()
