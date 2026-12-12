"""Tests for the live run monitor (retort.reporting.monitor)."""

from __future__ import annotations

import json as _json
from datetime import datetime, timedelta, timezone

from retort.reporting.monitor import (
    build_snapshot,
    render_active,
    render_json,
    render_text,
    resolve_target,
)
from retort.storage.models import (
    DesignMatrix,
    DesignMatrixRow,
    ExperimentRun,
    LifecyclePhase,
    RunResult,
    RunStatus,
)

T0 = datetime(2026, 5, 30, 12, 0, 0, tzinfo=timezone.utc)
NOW = T0 + timedelta(hours=1)


def _add_design_cells(session, n: int) -> None:
    dm = DesignMatrix(name="t", phase=LifecyclePhase.screening, resolution=3)
    session.add(dm)
    session.flush()
    for i in range(n):
        session.add(DesignMatrixRow(matrix_id=dm.id, row_index=i))
    session.flush()


def _add_run(
    session, factors, replicate, status, metrics, *, finished=None, error=None
):
    run = ExperimentRun(
        design_row_id=None,
        replicate=replicate,
        status=status,
        started_at=T0,
        finished_at=finished,
        error_message=error,
        run_config_json=_json.dumps(factors),
    )
    session.add(run)
    session.flush()
    for name, val in metrics.items():
        session.add(RunResult(run_id=run.id, metric_name=name, value=val))
    session.flush()
    return run


def _seed(session):
    _add_design_cells(session, 2)  # 2 cells
    a = {"language": "go", "model": "claude-opus-4-7", "tooling": "none"}
    b = {"language": "python", "model": "claude-opus-4-8", "tooling": "beads"}
    _add_run(
        session, a, 1, RunStatus.completed,
        {"code_quality": 1.0, "test_coverage": 0.8, "_cost_usd": 5.0,
         "_tokens": 6_000_000, "_duration_seconds": 1000},
        finished=T0 + timedelta(seconds=1000),
    )
    _add_run(
        session, a, 2, RunStatus.completed,
        {"code_quality": 1.0, "test_coverage": 0.6, "_cost_usd": 5.0,
         "_tokens": 4_000_000, "_duration_seconds": 900},
        finished=T0 + timedelta(seconds=2000),
    )
    _add_run(
        session, b, 1, RunStatus.completed,
        {"code_quality": 0.83, "test_coverage": 0.9, "_cost_usd": 4.0,
         "_tokens": 5_000_000, "_duration_seconds": 800},
        finished=T0 + timedelta(seconds=3000),
    )
    _add_run(session, b, 2, RunStatus.failed, {}, error="boom: tests did not run")


def test_counts_and_progress(db_session):
    _seed(db_session)
    snap = build_snapshot(db_session, replicates=3, now=NOW)
    assert snap.completed == 3
    assert snap.failed == 1
    assert snap.design_cells == 2
    assert snap.expected_total == 6  # 2 cells × 3 reps
    assert snap.terminal == 4  # data points = completed + failed
    # A failed run is a real data point → progress. Only crashed/un-run remain.
    assert snap.remaining == 2  # 6 expected - 4 measured (completed + failed)
    assert round(snap.pct_complete, 2) == round(4 / 6 * 100, 2)
    assert snap.all_terminal is False  # 4 measured < 6 expected
    assert snap.is_done is False


def test_resource_totals(db_session):
    _seed(db_session)
    snap = build_snapshot(db_session, replicates=3, now=NOW)
    assert snap.total_cost_usd == 14.0
    assert snap.total_tokens == 15_000_000
    assert snap.mean_duration_s == (1000 + 900 + 800) / 3


def test_per_cell_aggregation(db_session):
    _seed(db_session)
    snap = build_snapshot(db_session, replicates=3, now=NOW)
    cells = {c.label: c for c in snap.cells}
    go = cells["go/claude-opus-4-7/none"]
    assert go.completed == 2
    assert go.cost_usd == 10.0
    assert go.mean_duration_s == (1000 + 900) / 2  # mean per-run duration
    assert go.metric_means["code_quality"] == 1.0
    assert abs(go.metric_means["test_coverage"] - 0.7) < 1e-9
    py = cells["python/claude-opus-4-8/beads"]
    assert py.completed == 1
    assert py.failed == 1
    # resource metrics must not leak into quality means
    assert "_cost_usd" not in go.metric_means


def test_throughput_and_eta(db_session):
    _seed(db_session)
    snap = build_snapshot(db_session, replicates=3, now=NOW)
    # wall elapsed = 1h; 4 data points (3 completed + 1 failed) -> 4 runs/hr
    assert abs(snap.throughput_per_hour - 4.0) < 1e-9
    # 2 remaining (6 expected - 4 measured) at 4/hr -> 1800s
    assert abs(snap.eta_seconds - 1800.0) < 1e-6
    assert snap.eta_finish == NOW + timedelta(seconds=1800)


def test_throughput_uses_recent_session_only(db_session):
    """A --resume run's pace ignores the idle gap before old completed runs."""
    _add_design_cells(db_session, 24)  # expected 72
    old = T0 - timedelta(days=2)  # prior session, long ago
    for i in range(2):
        _add_run(
            db_session, {"language": "go", "tooling": f"old{i}"}, 1,
            RunStatus.completed, {"_duration_seconds": 600},
        )
    # Overwrite their started_at to the old session.
    for run in db_session.query(ExperimentRun).all():
        run.started_at = old
        run.finished_at = old + timedelta(seconds=600)
    db_session.flush()
    # New session: 2 runs started this hour.
    for i in range(2):
        r = ExperimentRun(
            design_row_id=None, replicate=1, status=RunStatus.completed,
            started_at=T0, finished_at=T0 + timedelta(seconds=600),
            run_config_json=_json.dumps({"language": "rust", "tooling": f"new{i}"}),
        )
        db_session.add(r)
        db_session.flush()
        db_session.add(
            RunResult(run_id=r.id, metric_name="_duration_seconds", value=600)
        )
    db_session.flush()
    snap = build_snapshot(db_session, replicates=3, now=NOW)  # NOW = T0 + 1h
    # Recent session = 2 runs over 1h -> 2/hr, NOT 4 runs / 2 days.
    assert abs(snap.throughput_per_hour - 2.0) < 1e-6


def test_expected_total_override(db_session):
    _seed(db_session)
    snap = build_snapshot(db_session, expected_total=10, now=NOW)
    assert snap.expected_total == 10
    assert snap.remaining == 6  # 10 expected - 4 measured (completed + failed)


def test_unknown_total_when_no_hint(db_session):
    _seed(db_session)
    snap = build_snapshot(db_session, now=NOW)
    assert snap.expected_total is None
    assert snap.remaining is None
    assert snap.pct_complete is None


def test_is_done_when_all_terminal(db_session):
    _add_design_cells(db_session, 1)
    f = {"language": "go", "model": "claude-opus-4-8", "tooling": "none"}
    _add_run(
        db_session, f, 1, RunStatus.completed,
        {"_cost_usd": 1.0, "_duration_seconds": 10},
        finished=T0 + timedelta(seconds=10),
    )
    snap = build_snapshot(db_session, replicates=1, now=NOW)
    assert snap.is_done is True
    assert snap.remaining == 0
    assert snap.eta_seconds == 0.0


def test_is_done_true_when_all_measured_even_if_failures(db_session):
    """A completed-but-failed run is a data point, so an experiment is DONE once
    every cell has been measured — even if many measurements are failures. This
    is the corrected behavior: a failure is progress, not pending retry.
    """
    _add_design_cells(db_session, 2)  # 2 cells x 3 reps = 6
    for i in range(2):
        _add_run(db_session, {"language": "go", "tooling": f"c{i}"}, 1,
                 RunStatus.completed, {"_duration_seconds": 60},
                 finished=T0 + timedelta(seconds=60 * (i + 1)))
    for i in range(4):
        _add_run(db_session, {"language": "rust", "tooling": f"f{i}"}, 1,
                 RunStatus.failed, {}, error="tests did not run")
    snap = build_snapshot(db_session, replicates=3, now=NOW)
    assert snap.completed == 2
    assert snap.failed == 4
    assert snap.crashed == 0
    assert snap.terminal == 6          # all 6 cells hold a data point...
    assert snap.all_terminal is True
    assert snap.is_done is True        # ...so the experiment IS done
    assert snap.remaining == 0


def test_crashed_cells_are_remaining_not_done(db_session):
    """A crashed run (agent never completed) is NOT a data point: it is retried,
    so it counts as remaining and keeps the experiment un-done — unlike a failed
    run, which is a finished measurement.
    """
    _add_design_cells(db_session, 2)  # 2 cells x 3 reps = 6
    for i in range(2):
        _add_run(db_session, {"language": "go", "tooling": f"c{i}"}, 1,
                 RunStatus.completed, {"_duration_seconds": 60},
                 finished=T0 + timedelta(seconds=60 * (i + 1)))
    _add_run(db_session, {"language": "py", "tooling": "f0"}, 1,
             RunStatus.failed, {}, error="tests did not run")   # data point
    for i in range(3):
        _add_run(db_session, {"language": "rust", "tooling": f"x{i}"}, 1,
                 RunStatus.crashed, {}, error="server unreachable")  # retry
    snap = build_snapshot(db_session, replicates=3, now=NOW)
    assert snap.completed == 2
    assert snap.failed == 1
    assert snap.crashed == 3
    assert snap.terminal == 3          # data points = 2 completed + 1 failed
    assert snap.remaining == 3         # 6 expected - 3 measured (crashed remain)
    assert snap.is_done is False       # crashed cells still need a real attempt


def test_failures_captured(db_session):
    _seed(db_session)
    snap = build_snapshot(db_session, replicates=3, now=NOW)
    assert len(snap.failures) == 1
    assert snap.failures[0]["label"] == "python/claude-opus-4-8/beads"
    assert "boom" in snap.failures[0]["error"]


def test_render_text_contains_key_fields(db_session):
    _seed(db_session)
    snap = build_snapshot(db_session, replicates=3, now=NOW)
    out = render_text(snap, db_path="/tmp/retort.db")
    assert "Retort run monitor" in out
    assert "4 / 6" in out  # measured (completed + failed) / expected
    assert "~dur" in out  # cells table has a per-run duration column
    assert "15m50s" in out  # go cell mean duration (1000+900)/2 = 950s
    assert "Recent completions:" in out
    # date stamp on recent completions (finished_at), shown in LOCAL time
    latest_local = (T0 + timedelta(seconds=3000)).astimezone().strftime("%m-%d %H:%M")
    assert latest_local in out
    assert "3 completed" in out and "1 failed" in out and "remaining=2" in out
    assert "$14.00" in out
    assert "Failures (1)" in out
    # Cell labels render only the *informative* (varying) factors. Here all of
    # language/model/tooling vary, but they partition the cells identically, so
    # tooling alone is kept — the failing cell b renders as "beads". (The full
    # label python/claude-opus-4-8/beads is still preserved in snap.failures /
    # --json; see test_failures_captured.)
    assert "✗ beads rep2" in out


def test_render_text_caps_failures(db_session):
    """Text report shows only the last 5 failures (full list stays in --json)."""
    _add_design_cells(db_session, 24)
    for i in range(8):
        _add_run(db_session, {"language": "go", "tooling": f"f{i}"}, 1,
                 RunStatus.failed, {}, error=f"Timeout {i}")
    snap = build_snapshot(db_session, replicates=3, now=NOW)
    out = render_text(snap)
    assert "Failures (8) — showing last 5 of 8" in out
    # language is constant (go) so it's not informative; only the varying tooling
    # factor is shown, e.g. "✗ f3". Only the last 5 failures render.
    assert out.count("✗ f") == 5            # only 5 failure lines rendered
    assert len(_json.loads(render_json(snap))["failures"]) == 8  # JSON keeps all


def test_render_json_roundtrip(db_session):
    _seed(db_session)
    snap = build_snapshot(db_session, replicates=3, now=NOW)
    data = _json.loads(render_json(snap))
    assert data["completed"] == 3
    assert data["failed"] == 1
    assert data["crashed"] == 0
    assert data["measured"] == 4
    assert data["remaining"] == 2  # 6 expected - 4 measured (completed + failed)
    assert data["expected_total"] == 6
    assert data["is_done"] is False
    assert any(c["label"] == "go/claude-opus-4-7/none" for c in data["cells"])


def test_failures_are_progress_crashes_are_not(db_session):
    """A run with many genuine failures reads as real progress (each failure is
    a measured data point), while crashed cells (agent never completed) stay
    remaining and keep the ETA converging on actual work left.
    """
    _add_design_cells(db_session, 24)  # 24 cells x 3 reps = 72
    for i in range(3):
        _add_run(
            db_session, {"language": "go", "tooling": f"c{i}"}, 1,
            RunStatus.completed, {"_duration_seconds": 600, "code_quality": 1.0},
            finished=T0 + timedelta(seconds=600 * (i + 1)),
        )
    for i in range(9):  # genuine data-point failures
        _add_run(db_session, {"language": "rust", "tooling": f"f{i}"}, 1,
                 RunStatus.failed, {}, error="tests did not run")
    for i in range(6):  # crashed → still need a real attempt
        _add_run(db_session, {"language": "ts", "tooling": f"x{i}"}, 1,
                 RunStatus.crashed, {}, error="server unreachable")
    snap = build_snapshot(db_session, replicates=3, now=NOW)
    assert snap.completed == 3
    assert snap.failed == 9
    assert snap.crashed == 6
    assert snap.expected_total == 72
    assert snap.terminal == 12         # 3 completed + 9 failed = measured
    assert snap.remaining == 60        # 72 - 12 measured (crashed are remaining)
    assert round(snap.pct_complete) == 17  # 12/72, not 4%
    assert snap.is_done is False
    out = render_text(snap)
    assert "12 / 72" in out
    assert "9 failed" in out and "6 crashed" in out


def test_render_active_empty():
    assert render_active([]) == []


def test_render_active_lists_running_and_evaluating():
    active = [
        {"label": "go/claude-opus-4-8/none", "replicate": None,
         "elapsed_s": 800, "evaluating": False},
        {"label": "python/claude-opus-4-8/none", "replicate": None,
         "elapsed_s": 120, "evaluating": True},
    ]
    out = "\n".join(render_active(active))
    assert "Active now (2):" in out
    assert "▶ go/claude-opus-4-8/none  running 13m20s" in out
    assert "▶ python/claude-opus-4-8/none  evaluating 2m00s" in out


def test_render_text_includes_active_section(db_session):
    _seed(db_session)
    snap = build_snapshot(db_session, replicates=3, now=NOW)
    active = [{"label": "rust/claude-opus-4-8/none", "elapsed_s": 300,
               "evaluating": False}]
    out = render_text(snap, active=active)
    assert "Active now (1):" in out
    assert "rust/claude-opus-4-8/none  running 5m00s" in out
    # and JSON carries it too
    data = _json.loads(render_json(snap, active=active))
    assert data["active"][0]["label"] == "rust/claude-opus-4-8/none"


def test_etime_to_seconds():
    from retort.run.liveness import _etime_to_seconds
    assert _etime_to_seconds("05:30") == 330
    assert _etime_to_seconds("01:02:03") == 3723
    assert _etime_to_seconds("2-01:00:00") == 2 * 86400 + 3600
    assert _etime_to_seconds("") is None


def test_resolve_target_directory(tmp_path):
    exp = tmp_path / "experiment-5"
    exp.mkdir()
    (exp / "retort.db").write_text("")
    (exp / "workspace.yaml").write_text("x")
    db, cfg = resolve_target(str(exp))
    assert db == exp / "retort.db"
    assert cfg == exp / "workspace.yaml"


def test_resolve_target_db_file(tmp_path):
    exp = tmp_path / "experiment-6"
    exp.mkdir()
    dbf = exp / "retort.db"
    dbf.write_text("")
    (exp / "workspace.yaml").write_text("x")
    db, cfg = resolve_target(str(dbf))
    assert db == dbf
    assert cfg == exp / "workspace.yaml"


def test_resolve_target_explicit_overrides(tmp_path):
    exp = tmp_path / "experiment-7"
    exp.mkdir()
    other = tmp_path / "other.db"
    other.write_text("")
    db, cfg = resolve_target(str(exp), db=str(other), config=None)
    assert db == other  # explicit --db wins over inferred


def test_resolve_target_requires_something():
    import pytest
    from unittest.mock import patch

    # With no target and no --db, resolve_target falls back to the most recently
    # written experiment DB. It only errors when *none* can be found — so pin
    # find_latest_db to None to exercise that path deterministically (otherwise
    # a real experiments/**/retort.db on disk makes the no-arg call succeed).
    with patch("retort.reporting.monitor.find_latest_db", return_value=None):
        with pytest.raises(ValueError):
            resolve_target(None, None, None)


def _mk_db(root, rel: str, db_mtime: float, wal_mtime: float | None = None):
    import os

    db = root / rel / "retort.db"
    db.parent.mkdir(parents=True)
    db.write_text("")
    os.utime(db, (db_mtime, db_mtime))
    if wal_mtime is not None:
        wal = db.parent / "retort.db-wal"
        wal.write_text("")
        os.utime(wal, (wal_mtime, wal_mtime))
    return db


def test_find_latest_db_counts_the_wal_as_a_write(tmp_path):
    # A live run writes to retort.db-wal; the main file only moves on checkpoint.
    # exp-77 (2026-09-29): the finished smoke (.db 08:28, checkpointed on close)
    # beat the running grid (.db 08:23, -wal 09:57) when only .db was read.
    from retort.reporting.monitor import find_latest_db

    _mk_db(tmp_path, "experiments/me/experiment-77-x/smoke", db_mtime=1000)
    live = _mk_db(tmp_path, "experiments/me/experiment-77-x/grid", db_mtime=900, wal_mtime=2000)
    assert find_latest_db(tmp_path, is_live=lambda p: False) == live


def test_find_latest_db_prefers_a_db_with_a_live_run(tmp_path):
    from retort.reporting.monitor import find_latest_db

    live = _mk_db(tmp_path, "experiments/me/experiment-1-a", db_mtime=1000)
    _mk_db(tmp_path, "experiments/me/experiment-2-b", db_mtime=2000)  # newer, but finished
    assert find_latest_db(tmp_path, is_live=lambda p: p == live) == live


def test_find_latest_db_falls_back_to_newest_when_liveness_errors(tmp_path):
    from retort.reporting.monitor import find_latest_db

    _mk_db(tmp_path, "experiments/me/experiment-1-a", db_mtime=1000)
    newest = _mk_db(tmp_path, "experiments/me/experiment-2-b", db_mtime=2000)

    def boom(p):
        raise OSError("no process access")

    assert find_latest_db(tmp_path, is_live=boom) == newest
