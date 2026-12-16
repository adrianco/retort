"""Tests for cross-experiment aggregation into the master results DB."""
from __future__ import annotations

import json
import sqlite3
from pathlib import Path

from retort.analysis.aggregate import build_master_db, collect_runs


def _make_experiment(exp_dir: Path, task_source: str, runs: list[dict]) -> None:
    """Create a minimal experiment dir with a workspace.yaml + retort.db."""
    exp_dir.mkdir(parents=True)
    (exp_dir / "workspace.yaml").write_text(
        f"tasks:\n  - source: {task_source}\n"
    )
    con = sqlite3.connect(exp_dir / "retort.db")
    con.execute(
        "CREATE TABLE experiment_runs (id INTEGER PRIMARY KEY, replicate INTEGER, "
        "status TEXT, started_at TEXT, finished_at TEXT, run_config_json TEXT)"
    )
    con.execute(
        "CREATE TABLE run_results (id INTEGER PRIMARY KEY, run_id INTEGER, "
        "metric_name TEXT, value REAL)"
    )
    for i, r in enumerate(runs, start=1):
        con.execute(
            "INSERT INTO experiment_runs (id, replicate, status, run_config_json) "
            "VALUES (?,?,?,?)",
            (i, r["replicate"], r["status"], json.dumps(r["config"])),
        )
        for metric, value in r["metrics"].items():
            con.execute(
                "INSERT INTO run_results (run_id, metric_name, value) VALUES (?,?,?)",
                (i, metric, value),
            )
    con.commit()
    con.close()


def test_aggregate_combines_experiments_with_task_tags(tmp_path: Path):
    _make_experiment(
        tmp_path / "experiment-1", "bundled://rest-api-crud",
        [{"replicate": 1, "status": "completed",
          "config": {"language": "go", "model": "opus", "tooling": "none"},
          "metrics": {"code_quality": 0.9, "test_coverage": 1.0,
                      "requirement_coverage": 1.0, "_duration_seconds": 120.0}}],
    )
    _make_experiment(
        tmp_path / "experiment-2", "github://brazil-bench/x/soccer.md",
        [{"replicate": 1, "status": "failed",
          "config": {"language": "rust", "model": "sonnet", "tooling": "beads"},
          "metrics": {"code_quality": 0.0, "test_coverage": 0.0}}],
    )

    rows = collect_runs(tmp_path)
    assert len(rows) == 2
    by_exp = {r["experiment"]: r for r in rows}

    e1 = by_exp["experiment-1"]
    assert e1["task"] == "rest-api-crud"
    assert e1["language"] == "go" and e1["model"] == "opus"
    assert e1["code_quality"] == 0.9 and e1["requirement_coverage"] == 1.0
    assert e1["duration_seconds"] == 120.0  # telemetry renamed from _duration_seconds

    e2 = by_exp["experiment-2"]
    assert e2["task"] == "brazil-soccer-mcp"
    assert e2["status"] == "failed"
    assert e2["requirement_coverage"] is None  # absent metric -> None


def test_build_master_db_is_rebuildable(tmp_path: Path):
    _make_experiment(
        tmp_path / "experiment-1", "bundled://rest-api-crud",
        [{"replicate": 1, "status": "completed",
          "config": {"language": "go", "model": "opus", "tooling": "none"},
          "metrics": {"code_quality": 0.9}}],
    )
    out = tmp_path / "master.db"
    n1 = build_master_db(tmp_path, out)
    assert n1 == 1
    # rebuild is idempotent (wipes + rebuilds), not append
    n2 = build_master_db(tmp_path, out)
    assert n2 == 1
    con = sqlite3.connect(out)
    count = con.execute("SELECT COUNT(*) FROM runs").fetchone()[0]
    cols = [r[1] for r in con.execute("PRAGMA table_info(runs)")]
    con.close()
    assert count == 1
    assert "experiment" in cols and "task" in cols and "requirement_coverage" in cols


def test_effort_survives_aggregation(tmp_path: Path):
    """`effort` (thinking level) must reach master.db as its own column.

    Regression: FACTORS was a hardcoded list predating the factor, so all 63 runs
    of exp-49 aggregated with `effort` SILENTLY DROPPED — recorded in the
    experiment's own retort.db, absent from master.db, and no error raised.
    """
    _make_experiment(
        tmp_path / "experiment-49", "bundled://rest-api-crud",
        [{"replicate": 1, "status": "completed",
          "config": {"language": "python", "model": "claude-opus-5",
                     "prompt": "neutral", "effort": "max"},
          "metrics": {"code_quality": 1.0}}],
    )
    out = tmp_path / "master.db"
    build_master_db(tmp_path, out)
    con = sqlite3.connect(out)
    cols = [r[1] for r in con.execute("PRAGMA table_info(runs)")]
    assert "effort" in cols, "effort would be dropped from master.db"
    assert con.execute("SELECT effort FROM runs").fetchone()[0] == "max"
    con.close()


def test_unknown_factors_reports_a_dropped_factor(tmp_path: Path):
    """A factor with no column must be REPORTED rather than silently discarded."""
    from retort.analysis import aggregate as agg

    _make_experiment(
        tmp_path / "experiment-99", "bundled://rest-api-crud",
        [{"replicate": 1, "status": "completed",
          "config": {"language": "go", "model": "opus", "quantization": "4bit"},
          "metrics": {"code_quality": 0.9}}],
    )
    agg._SEEN_FACTOR_KEYS.clear()
    build_master_db(tmp_path, tmp_path / "master.db")
    assert "quantization" in agg.unknown_factors()
    # ...and keys that are legitimately not factors are not reported
    assert "framework" not in agg.unknown_factors()


def test_experiment_label_is_qualified_by_owner(tmp_path: Path):
    """Labels must be '<githubid>/experiment-NN' — numbers collide across owners.

    Regression: PR #45 landed schoch/experiment-50/51/52 while
    adrianco/experiment-50 already existed. A bare 'experiment-50' label would
    silently merge two unrelated experiments into one group.
    """
    for owner in ("alice", "bob"):
        _make_experiment(
            tmp_path / "experiments" / owner / "experiment-50", "bundled://rest-api-crud",
            [{"replicate": 1, "status": "completed",
              "config": {"language": "go", "model": "opus"},
              "metrics": {"code_quality": 0.9}}],
        )
    out = tmp_path / "master.db"
    build_master_db(tmp_path, out)
    con = sqlite3.connect(out)
    labels = sorted(r[0] for r in con.execute("SELECT DISTINCT experiment FROM runs"))
    con.close()
    assert labels == ["alice/experiment-50", "bob/experiment-50"], labels


def test_judge_is_recorded_per_experiment(tmp_path: Path):
    """requirement_coverage is a judge's opinion — record WHICH judge.

    Since PR #45 the judge is configurable, so two experiments graded by
    different models would otherwise be averaged into one pass-proportion with
    nothing to indicate it.
    """
    from retort.analysis.aggregate import judge_for

    legacy = tmp_path / "legacy"
    legacy.mkdir()
    (legacy / "workspace.yaml").write_text(
        "evaluation:\n  enabled: true\n  model: opus-4.8\n"
    )
    assert judge_for(legacy) == "claude-code:opus-4.8"

    codex = tmp_path / "codex"
    codex.mkdir()
    (codex / "workspace.yaml").write_text(
        "evaluation:\n  enabled: true\n  judge:\n    harness: codex\n    model: gpt-5.6-terra\n"
    )
    assert judge_for(codex) == "codex:gpt-5.6-terra"

    none = tmp_path / "none"
    none.mkdir()
    (none / "workspace.yaml").write_text("tasks:\n  - source: x\n")
    assert judge_for(none) == ""


def test_judge_column_reaches_master_db(tmp_path: Path):
    exp = tmp_path / "experiments" / "alice" / "experiment-1"
    _make_experiment(exp, "bundled://rest-api-crud",
                     [{"replicate": 1, "status": "completed",
                       "config": {"language": "go", "model": "opus"},
                       "metrics": {"code_quality": 0.9}}])
    (exp / "workspace.yaml").write_text(
        "tasks:\n  - source: bundled://rest-api-crud\n"
        "evaluation:\n  model: opus-4.8\n"
    )
    out = tmp_path / "master.db"
    build_master_db(tmp_path, out)
    con = sqlite3.connect(out)
    cols = [r[1] for r in con.execute("PRAGMA table_info(runs)")]
    assert "judge" in cols
    assert con.execute("SELECT judge FROM runs").fetchone()[0] == "claude-code:opus-4.8"
    con.close()


def test_aggregate_refuses_to_replace_history_with_an_empty_table(tmp_path):
    """A glob that matches nothing must not wipe the results history.

    build_master_db deletes the output first and rebuilds from scratch, so
    passing the wrong --experiments-dir silently replaced 1080 runs with 0 and
    reported a cheerful "Aggregated 0 runs" at exit 0. The real layout is
    <owner>/experiment-*/<task>/retort.db — two levels below the `experiments`
    directory a caller naturally reaches for. Same guard, same reasoning, as
    promotion.store refusing any write that shortens the changelog.
    """
    import sqlite3

    import pytest

    from retort.analysis.aggregate import build_master_db

    master = tmp_path / "master.db"
    con = sqlite3.connect(master)
    con.execute("CREATE TABLE runs (experiment TEXT)")
    con.executemany("INSERT INTO runs VALUES (?)", [("e1",), ("e2",), ("e3",)])
    con.commit()
    con.close()

    empty = tmp_path / "nothing-here"
    empty.mkdir()
    with pytest.raises(RuntimeError, match="refusing to rebuild"):
        build_master_db(empty, master)

    con = sqlite3.connect(master)
    assert con.execute("SELECT count(*) FROM runs").fetchone()[0] == 3
    con.close()


def test_an_intended_shrink_is_still_possible(tmp_path):
    """The guard is a safety net, not a wall."""
    import sqlite3

    from retort.analysis.aggregate import build_master_db

    master = tmp_path / "master.db"
    con = sqlite3.connect(master)
    con.execute("CREATE TABLE runs (experiment TEXT)")
    con.executemany("INSERT INTO runs VALUES (?)", [("e1",), ("e2",)])
    con.commit()
    con.close()

    empty = tmp_path / "nothing-here"
    empty.mkdir()
    assert build_master_db(empty, master, allow_shrink=True) == 0


def test_guard_kills_are_backfilled_from_error_message(tmp_path: Path):
    """#56: stall / hard-wall kills become queryable columns, including for old runs."""
    import sqlite3
    d = tmp_path / "experiment-9"; d.mkdir()
    (d / "workspace.yaml").write_text("tasks:\n  - source: bundled://rest-api-crud\n")
    con = sqlite3.connect(d / "retort.db")
    con.execute("CREATE TABLE experiment_runs (id INTEGER PRIMARY KEY, replicate INTEGER, status TEXT, "
                "started_at TEXT, finished_at TEXT, run_config_json TEXT, error_message TEXT)")
    con.execute("CREATE TABLE run_results (id INTEGER PRIMARY KEY, run_id INTEGER, metric_name TEXT, value REAL)")
    con.execute("INSERT INTO experiment_runs VALUES (1,1,'crashed',NULL,NULL,'{\"language\":\"go\"}',"
                "'Killed after 1516s — stalled (no progress for 25m, unproductive loop)')")
    con.execute("INSERT INTO experiment_runs VALUES (2,1,'crashed',NULL,NULL,'{\"language\":\"py\"}',"
                "'Timeout after 3602s (hard wall)')")
    con.commit(); con.close()
    rows = {r["language"]: r for r in collect_runs(tmp_path)}
    assert rows["go"]["killed_by_stall"] == 1.0 and rows["go"]["killed_by_wall"] is None
    assert rows["py"]["killed_by_wall"] == 1.0


def test_task_is_sniffed_from_runs_when_workspace_yaml_is_gone(tmp_path: Path):
    """#46: an archive that kept only retort.db gets its task from run artifacts."""
    from retort.analysis.aggregate import task_for
    brazil = tmp_path / "brazil"
    (brazil / "runs/language=go/rep1/cmd/brazilian_soccer_mcp").mkdir(parents=True)
    crud = tmp_path / "crud"
    (crud / "runs/language=go/rep1").mkdir(parents=True)
    (crud / "runs/language=go/rep1/bookapi.go").write_text("package main\n")
    assert task_for(brazil) == "brazil-soccer-mcp"
    assert task_for(crud) == "rest-api-crud"


def test_task_sniff_never_guesses(tmp_path: Path):
    """No signature -> "unknown", and markers inside dependency dirs don't count."""
    from retort.analysis.aggregate import task_for
    bare = tmp_path / "bare"
    (bare / "runs/language=go/rep1").mkdir(parents=True)
    (bare / "runs/language=go/rep1/main.go").write_text("package main\n")
    vendored = tmp_path / "vendored"
    (vendored / "runs/language=ts/rep1/node_modules/bookshop-utils").mkdir(parents=True)
    assert task_for(bare) == "unknown"
    assert task_for(vendored) == "unknown"
    assert task_for(tmp_path / "no-runs-dir") == "unknown"


def test_ramp_rungs_are_aggregated_with_unique_labels(tmp_path: Path):
    """`metaharness ramp` gives each rung its own retort.db two levels below the
    experiment (exp-107/ramp/rung2-x/). They must reach master.db, labelled apart,
    alongside the usual root and one-level task layouts."""
    run = [{"replicate": 1, "status": "failed", "config": {"language": "rust", "model": "m"},
            "metrics": {"requirement_coverage": 0.97}}]
    exp = tmp_path / "experiments" / "alice"
    _make_experiment(exp / "experiment-7" / "brazil", "bundled://rest-api-crud", run)
    for rung in ("rung0-a", "rung1-b"):
        _make_experiment(exp / "experiment-107" / "ramp" / rung, "bundled://rest-api-crud", run)
    labels = sorted(r["experiment"] for r in collect_runs(tmp_path))
    assert labels == ["alice/experiment-107-ramp-rung0-a", "alice/experiment-107-ramp-rung1-b",
                      "alice/experiment-7-brazil"]


def test_develop_stage_attempts_stay_out_of_master_db(tmp_path: Path):
    """A `metaharness develop` attempt does one stage's requirement subset but is
    judged on the whole spec (exp-109's met Lean stage scored 27/35). Aggregated, it
    would read as a failing whole-task run, so stages/*/a*/ DBs are not collected."""
    run = [{"replicate": 1, "status": "failed", "config": {"language": "rust", "model": "m"},
            "metrics": {"requirement_coverage": 0.77}}]
    exp = tmp_path / "experiments" / "alice" / "experiment-109"
    _make_experiment(exp / "stages" / "lean" / "a1-haiku-low", "bundled://plausibility-from-docs", run)
    assert collect_runs(tmp_path) == []
