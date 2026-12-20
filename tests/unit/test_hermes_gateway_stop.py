"""Hermes >= v0.23.0 runs the agent in a detached gateway daemon; retort stops it per run."""

from __future__ import annotations

import json
import subprocess as sp

from retort.playpen import local_runner


def test_stop_hermes_gateway_calls_the_runs_own_binary(monkeypatch):
    calls = []

    def run(cmd, **kw):
        calls.append(cmd)
        return sp.CompletedProcess(cmd, 0, stdout="Stopped", stderr="")

    monkeypatch.setattr(local_runner.subprocess, "run", run)
    assert local_runner._stop_hermes_gateway("/opt/hermes/bin/hermes") is True
    # --yes: without it `stop` refuses while the just-finished turn is still
    # listed live (exp-96: 5 of 6 stops failed that way).
    assert calls == [["/opt/hermes/bin/hermes", "gateway", "stop", "--yes"]]


def test_stop_hermes_gateway_failure_is_reported_not_raised(monkeypatch):
    def run(cmd, **kw):
        raise sp.TimeoutExpired(cmd, 60)

    monkeypatch.setattr(local_runner.subprocess, "run", run)
    assert local_runner._stop_hermes_gateway("hermes") is False


def test_a_killed_hermes_run_stops_the_gateway_too(tmp_path, monkeypatch):
    """Killing the oneshot client leaves the turn running inside the gateway
    (exp-96: a timed-out run went on 66 min, through the next run). The
    kill path must stop the gateway, not only the success path."""
    import sys
    from pathlib import Path

    from retort.config.schema import LocalAgentConfig
    from retort.playpen.runner import StackConfig, TaskSpec

    sys.path.insert(0, str(Path(__file__).parent))
    from test_runner import _fake_guard

    stopped = []
    monkeypatch.setattr(local_runner, "_stop_hermes_gateway",
                        lambda hb: stopped.append(hb) or True)
    monkeypatch.setattr(local_runner, "_run_with_progress_guard",
                        _fake_guard(kill_reason="wall", elapsed=3601.0))
    runner = local_runner.LocalRunner(
        work_dir=tmp_path,
        local_agents={"hermes-x": LocalAgentConfig(
            harness="hermes", model="llamacpp/M", bin="/opt/h/hermes")},
    )
    stack = StackConfig(language="go", agent="hermes-x", framework="none")
    env_id = runner.provision(stack, TaskSpec(name="t", description="d", prompt="hi"))
    art = runner.execute(env_id, stack, TaskSpec(name="t", description="d", prompt="hi"))
    assert art.exit_code == 124
    assert stopped == ["/opt/h/hermes"]
    assert art.metadata["hermes_gateway_stopped"] == "True"


def test_hung_interpreter_is_detected(tmp_path):
    """A python3 that never starts is reported; a healthy one is not."""
    import os

    bad, good = tmp_path / "bad", tmp_path / "good"
    bad.mkdir(); good.mkdir()
    (bad / "python3").write_text("#!/bin/sh\n/bin/sleep 30\n")
    (good / "python3").write_text("#!/bin/sh\nexit 0\n")
    for d in (bad, good):
        (d / "python3").chmod(0o755)
    env = {"PATH": f"{good}{os.pathsep}{bad}"}
    assert local_runner._hung_interpreters(env, timeout=1.0) == [str(bad / "python3")]
    assert local_runner._hung_interpreters({"PATH": str(good)}, timeout=1.0) == []


def test_hung_interpreter_fails_the_run_fast(tmp_path, monkeypatch):
    from retort.playpen.runner import StackConfig, TaskSpec

    monkeypatch.setattr(local_runner, "_hung_interpreters", lambda env, timeout=20.0: ["/x/python3"])
    ran = []
    monkeypatch.setattr(local_runner, "_run_with_progress_guard",
                        lambda *a, **k: ran.append(1))
    runner = local_runner.LocalRunner(work_dir=tmp_path)
    stack = StackConfig(language="go", agent="claude-code", framework="none")
    task = TaskSpec(name="t", description="d", prompt="hi")
    env_id = runner.provision(stack, task)
    art = runner.execute(env_id, stack, task)
    assert art.exit_code == 125 and "HARNESS" in art.stderr and not ran


def test_pin_hermes_toolchain_writes_path_and_registers_it(tmp_path, monkeypatch):
    """#71: the agent's login-shell terminal must resolve the scorer's PATH."""
    import yaml

    monkeypatch.setenv("RETORT_HOME", str(tmp_path / "rh"))
    hh = tmp_path / "hh"
    hh.mkdir()
    (hh / "config.yaml").write_text(yaml.safe_dump({"model": {"default": "m"}}))
    env = {"PATH": "/opt/homebrew/bin:/usr/bin", "HERMES_HOME": str(hh)}
    script = local_runner._pin_hermes_toolchain(env)
    assert "export PATH=/opt/homebrew/bin:/usr/bin" in script.read_text()
    cfg = yaml.safe_load((hh / "config.yaml").read_text())
    assert cfg["terminal"]["shell_init_files"] == [str(script)]
    assert cfg["model"] == {"default": "m"}
    local_runner._pin_hermes_toolchain(env)  # idempotent: not registered twice
    cfg = yaml.safe_load((hh / "config.yaml").read_text())
    assert cfg["terminal"]["shell_init_files"] == [str(script)]


def test_find_skill_path_from_a_relative_start(tmp_path, monkeypatch):
    """recover passes a relative --experiment-dir; the walk must still go up."""
    from pathlib import Path

    (tmp_path / "skills" / "evaluate-run").mkdir(parents=True)
    (tmp_path / "skills" / "evaluate-run" / "SKILL.md").write_text("x")
    (tmp_path / "experiments" / "o" / "exp" / "runs").mkdir(parents=True)
    monkeypatch.chdir(tmp_path / "experiments" / "o")
    assert local_runner._find_skill_path("evaluate-run", start=Path("exp/runs")) is not None


def _session_store(home, rows):
    """A minimal Hermes state.db with (id, parent, started_at, cwd) sessions."""
    import sqlite3

    home.mkdir(parents=True, exist_ok=True)
    con = sqlite3.connect(home / "state.db")
    con.execute("CREATE TABLE sessions (id TEXT PRIMARY KEY, parent_session_id TEXT,"
                " started_at REAL NOT NULL, cwd TEXT)")
    con.executemany("INSERT INTO sessions VALUES (?,?,?,?)", rows)
    con.commit()
    con.close()


def _fake_export(calls):
    def run(cmd, **kw):
        sid = cmd[cmd.index("--session-id") + 1]
        calls.append(sid)
        return sp.CompletedProcess(cmd, 0, stdout=f'{{"id": "{sid}"}}\n', stderr="")
    return run


def test_killed_run_without_usage_file_is_exported_by_cwd(tmp_path, monkeypatch):
    """exp-114: both killed local attempts left no transcript, because the
    session id is only in .hermes_usage.json, which a killed run never writes.
    The sessions are found by cwd instead: the oneshot session first, then its
    delegate_task sub-agent; another run's session is not picked up."""
    ws, home = tmp_path / "ws", tmp_path / "hh"
    ws.mkdir()
    _session_store(home, [
        ("child", "root", 20.0, str(ws)),
        ("root", None, 10.0, str(ws)),
        ("other", None, 15.0, str(tmp_path / "elsewhere")),
    ])
    calls = []
    monkeypatch.setattr(local_runner.subprocess, "run", _fake_export(calls))
    local_runner._export_hermes_session(ws, "/opt/h/hermes", home)
    assert calls == ["root", "child"]
    assert (ws / "_hermes_session.jsonl").read_text() == '{"id": "root"}\n{"id": "child"}\n'


def test_usage_file_session_is_exported_once_and_first(tmp_path, monkeypatch):
    ws, home = tmp_path / "ws", tmp_path / "hh"
    ws.mkdir()
    (ws / ".hermes_usage.json").write_text('{"session_id": "root"}')
    _session_store(home, [("root", None, 10.0, str(ws)), ("child", "root", 20.0, str(ws))])
    calls = []
    monkeypatch.setattr(local_runner.subprocess, "run", _fake_export(calls))
    local_runner._export_hermes_session(ws, "hermes", home)
    assert calls == ["root", "child"]


def test_no_store_and_no_usage_file_exports_nothing(tmp_path, monkeypatch):
    ws = tmp_path / "ws"
    ws.mkdir()
    monkeypatch.setattr(local_runner.subprocess, "run",
                        lambda *a, **k: (_ for _ in ()).throw(AssertionError("ran")))
    local_runner._export_hermes_session(ws, "hermes", tmp_path / "missing")
    assert not (ws / "_hermes_session.jsonl").exists()


def test_a_killed_hermes_run_exports_its_sessions(tmp_path, monkeypatch):
    import sys
    from pathlib import Path

    from retort.config.schema import LocalAgentConfig
    from retort.playpen.runner import StackConfig, TaskSpec

    sys.path.insert(0, str(Path(__file__).parent))
    from test_runner import _fake_guard

    exported = []
    monkeypatch.setattr(local_runner, "_stop_hermes_gateway", lambda hb: True)
    monkeypatch.setattr(local_runner, "_export_hermes_session",
                        lambda ws, hb, home=None: exported.append((ws, hb)))
    monkeypatch.setattr(local_runner, "_run_with_progress_guard",
                        _fake_guard(kill_reason="wall", elapsed=5400.0))
    runner = local_runner.LocalRunner(
        work_dir=tmp_path,
        local_agents={"hermes-x": LocalAgentConfig(
            harness="hermes", model="llamacpp/M", bin="/opt/h/hermes")},
    )
    stack = StackConfig(language="go", agent="hermes-x", framework="none")
    task = TaskSpec(name="t", description="d", prompt="hi")
    env_id = runner.provision(stack, task)
    art = runner.execute(env_id, stack, task)
    assert art.exit_code == 124
    assert len(exported) == 1 and exported[0][1] == "/opt/h/hermes"


def _lcm_store(home, nodes):
    """A minimal Hermes lcm.db with (session_id, depth) summary nodes."""
    import sqlite3

    con = sqlite3.connect(home / "lcm.db")
    con.execute("CREATE TABLE summary_nodes (node_id INTEGER PRIMARY KEY, session_id TEXT,"
                " depth INTEGER, created_at REAL)")
    con.executemany("INSERT INTO summary_nodes (session_id, depth, created_at) VALUES (?,?,0)", nodes)
    con.commit()
    con.close()


def test_hermes_usage_reports_mean_context_and_compactions(tmp_path):
    """Hermes reports no per-call usage, so a Hermes run had no context metric.
    Mean prompt per call comes from the usage file; compactions are the LCM
    summary nodes of the run's sessions, delegate_task children included —
    a higher-depth node (a summary of summaries) and another run's are not."""
    ws, home = tmp_path / "ws", tmp_path / "hh"
    ws.mkdir()
    _session_store(home, [
        ("root", None, 10.0, str(ws)),
        ("child", "root", 20.0, str(ws)),
        ("other", None, 15.0, str(tmp_path / "elsewhere")),
    ])
    _lcm_store(home, [("root", 0), ("root", 0), ("child", 0), ("root", 1), ("other", 0)])
    (ws / ".hermes_usage.json").write_text(json.dumps(
        {"input_tokens": 502748, "output_tokens": 7044, "total_tokens": 509792,
         "api_calls": 22, "session_id": "root"}))
    total, meta = local_runner._parse_hermes_usage(ws, home)
    assert total == 509792
    assert meta["mean_context_tokens"] == "22852"
    assert meta["compactions"] == "3"


def test_hermes_compactions_absent_without_an_lcm_store(tmp_path):
    """No lcm.db (another context engine): no reading, not a false zero."""
    ws, home = tmp_path / "ws", tmp_path / "hh"
    ws.mkdir()
    _session_store(home, [("root", None, 10.0, str(ws))])
    meta = local_runner._hermes_context_metadata(
        {"input_tokens": 100, "api_calls": 4, "session_id": "root"}, ws, home)
    assert meta == {"mean_context_tokens": "25"}


def test_old_hermes_usage_counts_cache_reads_in_the_prompt(tmp_path):
    """Older Hermes (exp-31) left cache reads OUT of input_tokens; its total gives
    it away (total = input + output + cache_read). Reading input_tokens alone made
    exp-31's mean prompt 4.3K against a 92K peak."""
    old = {"input_tokens": 361648, "output_tokens": 81218, "cache_read_tokens": 4753408,
           "cache_write_tokens": 0, "total_tokens": 5196274, "api_calls": 84}
    new = {"input_tokens": 454796, "output_tokens": 13077, "cache_read_tokens": 448655,
           "total_tokens": 467873, "api_calls": 18}
    assert local_runner._hermes_prompt_tokens(old) == 361648 + 4753408
    assert local_runner._hermes_prompt_tokens(new) == 454796
    meta = local_runner._hermes_context_metadata(old, tmp_path, tmp_path / "nohome")
    assert meta["mean_context_tokens"] == str(round((361648 + 4753408) / 84))
