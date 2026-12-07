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


def test_preset_sampling_is_pinned_on_the_model_record(tmp_path):
    """oMLX 0.8.5 resolves request > per-model > global, and seeds each model at its own
    recommended temperature (1.0 for Qwen4). The preset must land on the model record."""
    import json
    import pytest

    settings = tmp_path / "settings.json"
    settings.write_text(json.dumps({"sampling": {}}))
    reg = tmp_path / "stacks.yaml"
    reg.write_text(yaml.safe_dump({
        "serving": {"settings_path": str(settings), "port": 1},
        "presets": {"q4": {"model": "qwen4", "sampling": {"temperature": 0.6, "top_k": 20}}},
    }))
    (tmp_path / "model_settings.json").write_text(json.dumps({"version": 3, "models": {
        "qwen4": {"temperature": 1.0, "top_p": 0.95, "presence_penalty": 1.5, "mtp_enabled": True},
        "other": {"temperature": 1.0},
    }}))
    mgr = OmlxStackManager(reg)
    mgr._write_model_sampling("qwen4", {"temperature": 0.6, "top_k": 20})
    models = json.loads((tmp_path / "model_settings.json").read_text())["models"]
    assert models["qwen4"]["temperature"] == 0.6 and models["qwen4"]["top_k"] == 20
    assert "presence_penalty" not in models["qwen4"]          # unset unless the preset sets it
    assert models["qwen4"]["top_p"] == 0.95 and models["qwen4"]["mtp_enabled"] is True  # rest kept
    assert models["other"]["temperature"] == 1.0              # other models untouched
    mgr._check_model_sampling("qwen4", {"temperature": 0.6, "top_k": 20})
    models["qwen4"]["temperature"] = 1.0                       # oMLX rewrote it -> refuse
    (tmp_path / "model_settings.json").write_text(json.dumps({"version": 3, "models": models}))
    with pytest.raises(RuntimeError, match="do not match the preset"):
        mgr._check_model_sampling("qwen4", {"temperature": 0.6, "top_k": 20})


def test_sigterm_stops_the_launched_server(tmp_path):
    """A detached `retort run` can only be stopped with SIGTERM (SIGINT is inherited as
    ignored), and atexit does not run on SIGTERM: the server must still be stopped."""
    script = tmp_path / "runner.py"
    script.write_text(textwrap.dedent(f"""
        import sys, time, yaml
        sys.path.insert(0, {str(__import__('pathlib').Path(__file__).resolve().parents[2] / 'src')!r})
        from retort.playpen.stack_reload import OmlxStackManager
        reg = {str(tmp_path / 'stacks.yaml')!r}
        open(reg, 'w').write(yaml.safe_dump({{"serving": {{"log": {str(tmp_path / 's.log')!r}, "port": 1}},
                                             "presets": {{"p": {{"model": "m"}}}}}}))
        m = OmlxStackManager(reg)
        m._launch([sys.executable, "-c", "import time; time.sleep(60)"])
        print(m._launched[0].pid, flush=True)
        time.sleep(60)
    """))
    proc = subprocess.Popen([sys.executable, str(script)], stdout=subprocess.PIPE, text=True)
    server = int(proc.stdout.readline())
    assert _alive(server)
    proc.terminate()
    assert proc.wait(timeout=20) != 0            # still dies of the SIGTERM
    subprocess.run(["sleep", "0.5"])
    assert not _alive(server)


def test_multi_backend_stack_switches_and_shuts_the_other_down(tmp_path, monkeypatch):
    """One experiment, two engines (exp-100: Qwen4 on llama.cpp, the 80B on oMLX)."""
    from retort.playpen import stack_reload as sr

    reg = tmp_path / "stacks.yaml"
    reg.write_text(yaml.safe_dump({
        "serving": {"backend": "multi", "port": 1, "hermes_bin": "/h", "backends": {
            "omlx": {"settings_path": str(tmp_path / "settings.json"), "log": str(tmp_path / "o.log")},
            "llamacpp": {"llama_bin": "/l", "log": str(tmp_path / "l.log")}}},
        "presets": {"m80": {"backend": "omlx", "model": "m80"},
                    "q4": {"backend": "llamacpp", "model": "q4", "gguf": "/x.gguf"}},
    }))
    mgr = sr.make_stack_manager(reg)
    assert isinstance(mgr, sr.MultiStackManager)
    calls = []
    for name, sub in mgr._subs.items():
        monkeypatch.setattr(sub, "ensure", lambda p, n=name: calls.append(("ensure", n, p)))
        monkeypatch.setattr(sub, "shutdown", lambda n=name: calls.append(("shutdown", n)) or [])
    mgr.agent_max_turns = 400
    assert all(s.agent_max_turns == 400 for s in mgr._subs.values())
    assert mgr.serving["hermes_bin"] == "/h"                       # shared keys before any load
    mgr.ensure("m80")
    assert mgr.serving["settings_path"].endswith("settings.json")  # the active backend's keys
    mgr.ensure("q4")
    assert calls == [("ensure", "omlx", "m80"), ("shutdown", "omlx"), ("ensure", "llamacpp", "q4")]
    assert mgr.serving["llama_bin"] == "/l"


def test_multi_backend_preset_must_name_a_backend(tmp_path):
    import pytest
    from retort.playpen import stack_reload as sr

    reg = tmp_path / "stacks.yaml"
    reg.write_text(yaml.safe_dump({
        "serving": {"backend": "multi", "backends": {"omlx": {"settings_path": "/s"}}},
        "presets": {"m80": {"model": "m80"}}}))
    with pytest.raises(ValueError, match="must name a backend"):
        sr.make_stack_manager(reg)


def test_the_launched_command_line_is_recorded(tmp_path):
    """Serving flags are parameters: each run records the server command actually launched (exp-103)."""
    mgr = _manager(tmp_path)
    cmd = [sys.executable, "-c", "pass", "--spec-type", "draft-mtp"]
    mgr._launch(cmd)
    assert mgr.launch_cmds == [cmd]
    mgr.shutdown()
