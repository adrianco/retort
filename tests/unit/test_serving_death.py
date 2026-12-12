"""#59: a serving-layer death mid-run is not a model crash.

exp-91: llama-server exited mid-session (its log ends ``cleaning up before
exit...``) and retort recorded the cell as ``crashed`` with an EMPTY
error_message; ``retort diagnose`` then called it GENUINE, so a serving death
counted against the model. These pin the three fixes: the death is detected and
described (server exit status + log tail), the cell is left unrecorded, and a
crash with no reason is never classified as a model failure.
"""
from __future__ import annotations

import json
import signal
import sqlite3
import subprocess
import sys
from pathlib import Path

from click.testing import CliRunner

from retort.cli import main as cli
from retort.playpen.runner import RunArtifacts

# --- detection: the stack manager reports how its server died -------------------


def _manager(tmp_path: Path):
    from retort.playpen.stack_reload import LlamaCppStackManager

    log = tmp_path / "serving.log"
    log.write_text("old line\n")
    return LlamaCppStackManager("unused", {
        "serving": {"log": str(log), "port": 1},
        "presets": {"p": {"model": "m", "gguf": "x.gguf"}},
    }), log


def test_a_live_server_reports_no_death(tmp_path, monkeypatch):
    mgr, _ = _manager(tmp_path)
    monkeypatch.setattr(mgr, "_serving", lambda: True)
    assert mgr.serving_death_report(0) is None


def test_a_dead_server_reports_the_signal_and_the_log_tail(tmp_path, monkeypatch):
    mgr, log = _manager(tmp_path)
    mark = log.stat().st_size
    with open(log, "a") as f:
        f.write("srv  update_slots: prompt tokens = 36954\n"
                "cleaning up before exit...\n")
    proc = subprocess.Popen([sys.executable, "-c", "import time; time.sleep(60)"])
    mgr._current_procs = [proc]
    proc.send_signal(signal.SIGTERM)
    proc.wait(timeout=10)
    monkeypatch.setattr(mgr, "_serving", lambda: False)

    report = mgr.serving_death_report(mark)
    assert report is not None
    assert "SIGTERM" in report["server_exit"]          # names who stopped it
    assert "cleaning up before exit" in report["log_tail"]
    assert "old line" not in report["log_tail"]        # only THIS run's log


def test_a_server_retort_did_not_launch_still_reports(tmp_path, monkeypatch):
    mgr, _ = _manager(tmp_path)
    monkeypatch.setattr(mgr, "_serving", lambda: False)
    report = mgr.serving_death_report(None)
    assert report and "not launched by retort" in report["server_exit"]


def test_the_runner_turns_a_report_into_metadata(tmp_path):
    from retort.playpen.local_runner import LocalRunner, _serving_death_message

    class _Mgr:
        def serving_death_report(self, mark):
            return {"server_exit": "pid 1 killed by SIGKILL", "log_tail": "bye"}

    runner = LocalRunner.__new__(LocalRunner)
    runner.stack_manager = _Mgr()
    death = runner._serving_death(0)
    assert death == {"serving_died": "true", "serving_exit": "pid 1 killed by SIGKILL",
                     "serving_log_tail": "bye"}
    assert "SERVING LAYER DIED" in _serving_death_message(death)

    runner.stack_manager = None                       # no managed server: no claim
    assert runner._serving_death(0) is None


# --- recording: an empty stderr never becomes an empty error_message -------------


def test_a_crash_with_no_stderr_still_records_a_reason():
    from retort.run.persist import _crash_message

    msg = _crash_message(RunArtifacts(exit_code=1, stderr="", stdout="last words"))
    assert msg and "exited 1" in msg and "last words" in msg
    assert _crash_message(RunArtifacts(exit_code=2, stderr="boom")) == "boom"


# --- the run loop: the cell is left unrecorded, and a repeat stops the run --------


def _ws(tmp_path: Path) -> Path:
    cfg = tmp_path / "workspace.yaml"
    cfg.write_text(
        "experiment:\n  name: test\n  visibility: private\n"
        "factors:\n  language:\n    levels: [python, go]\n"
        "  model:\n    levels: [opus, sonnet]\n"
        "responses:\n  - code_quality\n"
        "tasks:\n  - source: bundled://rest-api-crud\n"
        "playpen:\n  runner: local\n  replicates: 1\n")
    return cfg


def _design(tmp_path: Path, rows: list[dict]) -> Path:
    import pandas as pd
    path = tmp_path / "design.csv"
    pd.DataFrame(rows).to_csv(path, index_label="run")
    return path


def _patch(monkeypatch, tmp_path, artifacts_seq):
    from retort.playpen.runner import TaskSpec
    from retort.scoring.collector import ScoreResult, ScoreVector

    seq = iter(artifacts_seq)
    monkeypatch.setattr("retort.playpen.local_runner.LocalRunner.provision",
                        lambda *a, **k: "env-1")
    monkeypatch.setattr("retort.playpen.local_runner.LocalRunner.execute",
                        lambda *a, **k: next(seq))
    monkeypatch.setattr("retort.playpen.local_runner.LocalRunner.teardown",
                        lambda *a, **k: None)
    monkeypatch.setattr(
        "retort.scoring.collector.ScoreCollector.collect",
        lambda *a, **k: ScoreVector(scores=[ScoreResult(metric_name="code_quality", value=1.0)]))
    monkeypatch.setattr("retort.playpen.task_loader.load_task",
                        lambda source: TaskSpec(name="t", description="d", prompt="Do it."))
    monkeypatch.setattr("retort.cli._eval_tooling_preflight", lambda *a, **k: (True, "stub"))


def _dead(tmp_path: Path) -> RunArtifacts:
    return RunArtifacts(output_dir=tmp_path, exit_code=1, stderr="", duration_seconds=900,
                        metadata={"serving_died": "true",
                                  "serving_exit": "pid 9 killed by SIGTERM",
                                  "serving_log_tail": "cleaning up before exit..."})


def _ok(tmp_path: Path) -> RunArtifacts:
    pp = tmp_path / "pp"
    (pp / "src").mkdir(parents=True, exist_ok=True)
    (pp / "src" / "app.py").write_text("x = 1\n")
    return RunArtifacts(output_dir=pp, exit_code=0, duration_seconds=1, token_count=10,
                        metadata={"total_cost_usd": "0.01"})


def _rows(tmp_path: Path):
    con = sqlite3.connect(tmp_path / "retort.db")
    rows = con.execute("SELECT run_config_json, status FROM experiment_runs").fetchall()
    con.close()
    return [(json.loads(c)["language"], s) for c, s in rows]


def test_a_serving_death_leaves_the_cell_unrecorded(tmp_path, monkeypatch):
    cfg = _ws(tmp_path)
    _patch(monkeypatch, tmp_path, [_dead(tmp_path), _ok(tmp_path)])
    design = _design(tmp_path, [{"language": "python", "model": "opus"},
                                {"language": "go", "model": "opus"}])
    res = CliRunner().invoke(cli, ["run", "--phase", "screening", "--config", str(cfg),
                                   "--design", str(design)])
    assert res.exit_code == 0, res.output
    assert "SERVING LAYER DIED" in res.output
    # python's death is NOT a row (so --resume re-runs it); go ran normally.
    assert _rows(tmp_path) == [("go", "completed")]
    deaths = [json.loads(line) for line in
              (tmp_path / "serving-deaths.jsonl").read_text().splitlines()]
    assert len(deaths) == 1 and deaths[0]["run_config"]["language"] == "python"
    assert "SIGTERM" in deaths[0]["serving_exit"]


def test_two_deaths_in_a_row_stop_the_run(tmp_path, monkeypatch):
    cfg = _ws(tmp_path)
    _patch(monkeypatch, tmp_path, [_dead(tmp_path), _dead(tmp_path), _ok(tmp_path)])
    design = _design(tmp_path, [{"language": "python", "model": "opus"},
                                {"language": "go", "model": "opus"},
                                {"language": "go", "model": "sonnet"}])
    res = CliRunner().invoke(cli, ["run", "--phase", "screening", "--config", str(cfg),
                                   "--design", str(design)])
    assert res.exit_code != 0
    assert "2 consecutive cells" in res.output
    assert _rows(tmp_path) == []


# --- diagnose: neither a serving death nor a reasonless crash is GENUINE ----------


def _diag_db(tmp_path: Path, status: str, err: str) -> None:
    (tmp_path / "runs").mkdir()
    con = sqlite3.connect(tmp_path / "retort.db")
    con.execute("CREATE TABLE experiment_runs (id INTEGER PRIMARY KEY, "
                "run_config_json TEXT, replicate INTEGER, status TEXT, error_message TEXT)")
    con.execute("CREATE TABLE run_results (run_id INTEGER, metric_name TEXT, value REAL)")
    con.execute("INSERT INTO experiment_runs (run_config_json, replicate, status, "
                "error_message) VALUES (?,?,?,?)",
                (json.dumps({"language": "go", "model": "holo"}), 3, status, err))
    # minutes and tokens spent: NOT the near-instant usage-limit signature
    con.executemany("INSERT INTO run_results VALUES (1, ?, ?)",
                    [("_cost_usd", 0.4), ("_duration_seconds", 1800.0)])
    con.commit()
    con.close()


def test_diagnose_does_not_call_a_reasonless_crash_genuine(tmp_path):
    _diag_db(tmp_path, "crashed", "")
    res = CliRunner().invoke(cli, ["diagnose", "--experiment-dir", str(tmp_path)])
    assert res.exit_code == 0, res.output
    assert "0 GENUINE" in res.output and "1 INTERRUPTED" in res.output


def test_diagnose_names_a_serving_death(tmp_path):
    _diag_db(tmp_path, "crashed", "SERVING LAYER DIED mid-run (pid 9 killed by SIGTERM)")
    res = CliRunner().invoke(cli, ["diagnose", "--experiment-dir", str(tmp_path)])
    assert "1 INTERRUPTED" in res.output and "serving layer died" in res.output
