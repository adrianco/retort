"""Tests for the CLI."""

from __future__ import annotations

import sqlite3
import sys
from pathlib import Path

import pytest
from click.testing import CliRunner

from retort.cli import main as cli


def test_init_creates_workspace(tmp_path: Path):
    runner = CliRunner()
    ws = tmp_path / "my-eval"
    result = runner.invoke(cli, ["init", str(ws)])
    assert result.exit_code == 0, result.output

    assert (ws / "workspace.yaml").exists()
    assert (ws / "retort.db").exists()

    # Verify database has expected tables
    conn = sqlite3.connect(ws / "retort.db")
    tables = {row[0] for row in conn.execute("SELECT name FROM sqlite_master WHERE type='table'").fetchall()}
    conn.close()

    assert "factor_levels" in tables
    assert "design_matrices" in tables
    assert "design_matrix_rows" in tables
    assert "design_matrix_cells" in tables
    assert "experiment_runs" in tables
    assert "run_results" in tables


def test_init_refuses_existing_dir(tmp_path: Path):
    ws = tmp_path / "existing"
    ws.mkdir()
    (ws / "somefile").write_text("data")

    runner = CliRunner()
    result = runner.invoke(cli, ["init", str(ws)])
    assert result.exit_code != 0
    assert "already exists" in result.output


def test_init_force_overwrites(tmp_path: Path):
    ws = tmp_path / "overwrite"
    ws.mkdir()
    (ws / "old-file.txt").write_text("old")

    runner = CliRunner()
    result = runner.invoke(cli, ["init", str(ws), "--force"])
    assert result.exit_code == 0
    assert not (ws / "old-file.txt").exists()
    assert (ws / "workspace.yaml").exists()


def test_version():
    runner = CliRunner()
    result = runner.invoke(cli, ["--version"])
    assert result.exit_code == 0
    assert "0.1.0" in result.output


def test_bundled_tasks_ship_requirements_json():
    # Regression: experiment-9 was set up without a REQUIREMENTS.json, so the
    # spec gate fell back to ad-hoc TASK.md extraction and graded on a varying
    # denominator. Every bundled task must ship a pinned checklist.
    from retort.playpen.task_loader import BUNDLED_TASKS_DIR, task_requirements_path
    import json as _json
    task_dirs = [d for d in BUNDLED_TASKS_DIR.iterdir()
                 if d.is_dir() and (d / "task.yaml").exists()]
    assert task_dirs
    for d in task_dirs:
        req = task_requirements_path(f"bundled://{d.name}")
        assert req is not None, f"{d.name} is missing REQUIREMENTS.json"
        data = _json.loads(req.read_text())
        assert data["requirements"], f"{d.name} has an empty checklist"


def test_ensure_requirements_json(tmp_path: Path):
    from retort.run.evaluate import _ensure_requirements_json, _generate_requirements_from_prompt
    from retort.playpen.task_loader import load_task, task_requirements_path
    import json as _json

    task = load_task("bundled://rest-api-crud")

    # Missing → copies the task's pinned checklist verbatim (not generated).
    _ensure_requirements_json(tmp_path, task, "bundled://rest-api-crud", task_requirements_path)
    data = _json.loads((tmp_path / "REQUIREMENTS.json").read_text())
    assert data["task"] == "rest-api-crud"
    assert not data.get("generated")
    assert len(data["requirements"]) == 12

    # Existing → respected, never overwritten.
    (tmp_path / "REQUIREMENTS.json").write_text('{"requirements": [{"id": "ONLY"}]}')
    _ensure_requirements_json(tmp_path, task, "bundled://rest-api-crud", task_requirements_path)
    assert _json.loads((tmp_path / "REQUIREMENTS.json").read_text())["requirements"] == [{"id": "ONLY"}]

    # No pinned checklist (e.g. github task) → generate from the prompt + flag it.
    gen = _generate_requirements_from_prompt(task)
    assert gen["generated"] is True
    assert len(gen["requirements"]) >= 3
    fresh = tmp_path / "sub"
    fresh.mkdir()
    _ensure_requirements_json(fresh, task, "github://o/r", task_requirements_path)
    assert _json.loads((fresh / "REQUIREMENTS.json").read_text())["generated"] is True


def test_archive_excludes_build_output(tmp_path: Path):
    # Regression: archiving a playpen with `shutil.copytree` used to copy
    # node_modules/_build/deps wholesale into runs/. For public experiments
    # (runs/ is git-tracked) that committed third-party files which trip secret
    # scanners (a password fixture inside zod's node_modules), and the dangling
    # symlinks in erlang's _build aborted the copy. Only source + tests belong.
    from retort.run.workspace import _archive_run_workspace
    from retort.playpen.runner import RunArtifacts

    pp = tmp_path / "playpen"
    (pp / "src").mkdir(parents=True)
    (pp / "src" / "app.ex").write_text("defmodule App do\nend\n")
    (pp / "test").mkdir()
    (pp / "test" / "app_test.exs").write_text("defmodule AppTest do\nend\n")
    for noise in ("node_modules", "_build", "deps", "target", ".git"):
        (pp / noise).mkdir()
        (pp / noise / "junk.txt").write_text("password = hunter2")
    (pp / "erl_crash.dump").write_text("boom")

    artifacts = RunArtifacts(
        output_dir=pp, stdout="", stderr="", exit_code=0, duration_seconds=1.0,
    )
    dest = _archive_run_workspace(
        tmp_path / "runs", {"language": "elixir"}, 1, artifacts, visibility="public",
    )
    assert dest is not None
    kept = {p.name for p in dest.iterdir()}
    assert {"src", "test"} <= kept
    assert kept.isdisjoint({"node_modules", "_build", "deps", "target", ".git"})
    assert not (dest / "erl_crash.dump").exists()
    # The flagged fixture path must not have been archived.
    assert not list(dest.rglob("node_modules"))


def test_iter_archive_cells_handles_slashed_model_ids(tmp_path: Path):
    # Regression: OpenRouter model ids contain '/' (provider/org/model), so the
    # archive cell dir nests several levels deep
    # (…model=openrouter/anthropic/claude-opus-4.8_tooling=none/rep1). The old
    # one-level runs_root.iterdir() stopped at '…model=openrouter', parsed a
    # truncated name, and so rescore/reevaluate/evaluate silently processed 0
    # runs. _iter_archive_cells must find the leaf cell dir at any depth and
    # yield a cell_name that round-trips through _run_config_from_cell_name.
    from retort.run.workspace import _archive_run_workspace
    from retort.run.persist import _iter_archive_cells, _run_config_from_cell_name
    from retort.playpen.runner import RunArtifacts

    runs = tmp_path / "runs"
    slashed = {"agent": "omp", "language": "go",
               "model": "openrouter/anthropic/claude-opus-4.8", "tooling": "none"}
    plain = {"agent": "omp", "language": "python",
             "model": "opus-4.8", "tooling": "none"}
    for cfg in (slashed, plain):
        pp = tmp_path / "pp"
        (pp / "src").mkdir(parents=True, exist_ok=True)
        (pp / "src" / "main.txt").write_text("x = 1\n")
        art = RunArtifacts(output_dir=pp, stdout="", stderr="", exit_code=0,
                           duration_seconds=1.0)
        assert _archive_run_workspace(runs, cfg, 1, art, visibility="private")

    parsed = [_run_config_from_cell_name(name) for name, _ in _iter_archive_cells(runs)]
    # Both cells are discovered and their factors round-trip — the '/'-bearing
    # model id is reconstructed whole, not truncated at the first segment.
    assert slashed in parsed
    assert plain in parsed
    # The old one-level walk would only have seen the truncated stub.
    assert "agent=omp_language=go_model=openrouter" in {
        p.name for p in runs.iterdir() if p.is_dir()
    }


def test_persist_rescore_recovers_failed_run(tmp_path: Path):
    # Regression: re-scoring a false-failed run must flip it completed, update
    # the scorer metrics, and PRESERVE the _-prefixed telemetry (cost/tokens/
    # duration) and requirement_coverage — the recovery path for exp-9's
    # lein/CT/elixir false-failures.
    import json
    from retort.run.persist import _persist_rescore
    from retort.storage.database import create_tables, get_engine, get_session_factory
    from retort.storage.models import ExperimentRun, RunResult, RunStatus

    db_path = tmp_path / "retort.db"
    engine = get_engine(db_path)
    create_tables(engine)
    session = get_session_factory(engine)()
    run = ExperimentRun(
        replicate=1, status=RunStatus.failed,
        run_config_json=json.dumps({"language": "clojure", "model": "sonnet"}),
        error_message="tests did not run (test_coverage=0)",
    )
    session.add(run); session.flush()
    for m, v in [("test_coverage", 0.0), ("code_quality", 0.0),
                 ("_cost_usd", 0.57), ("_tokens", 897213.0),
                 ("requirement_coverage", 0.0)]:
        session.add(RunResult(run_id=run.id, metric_name=m, value=v))
    session.commit(); rid = run.id; session.close(); engine.dispose()

    new_status = _persist_rescore(
        db_path, {"language": "clojure", "model": "sonnet"}, 1,
        {"test_coverage": 1.0, "code_quality": 0.83, "maintainability": 0.97})
    assert new_status == "completed"

    import sqlite3
    c = sqlite3.connect(db_path)
    assert c.execute("SELECT status FROM experiment_runs WHERE id=?", (rid,)).fetchone()[0] == "completed"
    vals = dict(c.execute("SELECT metric_name, value FROM run_results WHERE run_id=?", (rid,)).fetchall())
    assert vals["test_coverage"] == 1.0          # updated
    assert vals["code_quality"] == 0.83          # updated
    assert vals["maintainability"] == 0.97       # inserted (was absent)
    assert vals["_cost_usd"] == 0.57             # telemetry preserved
    assert vals["_tokens"] == 897213.0           # telemetry preserved
    assert vals["requirement_coverage"] == 0.0   # left for reevaluate, untouched
    c.close()


@pytest.mark.parametrize("cov, expect", [(0.9714, "failed"), (1.0, "completed")])
def test_persist_rescore_keeps_a_spec_gate_failure_failed(tmp_path: Path, cov, expect):
    # exp-106/107: `retort recover` rescored spec-gate failures whose tests ran and
    # flipped them all to "completed". Rescoring the mechanical metrics must not
    # undo the spec gate while requirement_coverage is still short.
    import json
    import sqlite3
    from retort.run.persist import _persist_rescore
    from retort.storage.database import create_tables, get_engine, get_session_factory
    from retort.storage.models import ExperimentRun, RunResult, RunStatus

    db_path = tmp_path / "retort.db"
    engine = get_engine(db_path)
    create_tables(engine)
    session = get_session_factory(engine)()
    run = ExperimentRun(replicate=1, status=RunStatus.failed,
                        run_config_json=json.dumps({"language": "rust", "model": "opus"}),
                        error_message=f"spec not met (requirement_coverage={cov})")
    session.add(run); session.flush()
    session.add(RunResult(run_id=run.id, metric_name="requirement_coverage", value=cov))
    session.commit(); rid = run.id; session.close(); engine.dispose()

    assert _persist_rescore(db_path, {"language": "rust", "model": "opus"}, 1,
                            {"test_coverage": 1.0, "code_quality": 0.83}) == expect
    c = sqlite3.connect(db_path)
    status, reason = c.execute("SELECT status, error_message FROM experiment_runs WHERE id=?",
                               (rid,)).fetchone()
    assert status == expect
    if expect == "failed":
        assert reason == "spec not met (requirement_coverage=0.9714)"
    c.close()


def test_persist_metric_values_leaves_status_and_others(tmp_path: Path):
    # --metrics mode: update only the named metrics on a passing run, leaving
    # status and other metrics untouched (fixing a non-gating scorer gap, e.g.
    # BEAM maintainability, on a trimmed archive that can't rebuild).
    import json
    from retort.run.persist import _persist_metric_values
    from retort.storage.database import create_tables, get_engine, get_session_factory
    from retort.storage.models import ExperimentRun, RunResult, RunStatus

    db_path = tmp_path / "retort.db"
    engine = get_engine(db_path)
    create_tables(engine)
    session = get_session_factory(engine)()
    run = ExperimentRun(replicate=2, status=RunStatus.completed,
                        run_config_json=json.dumps({"language": "erlang", "model": "opus"}))
    session.add(run); session.flush()
    for m, v in [("test_coverage", 1.0), ("maintainability", 0.0), ("defect_rate", 0.0)]:
        session.add(RunResult(run_id=run.id, metric_name=m, value=v))
    session.commit(); rid = run.id; session.close(); engine.dispose()

    assert _persist_metric_values(db_path, {"language": "erlang", "model": "opus"}, 2,
                                  {"maintainability": 0.9, "defect_rate": 1.0})
    import sqlite3
    c = sqlite3.connect(db_path)
    assert c.execute("SELECT status FROM experiment_runs WHERE id=?", (rid,)).fetchone()[0] == "completed"
    vals = dict(c.execute("SELECT metric_name, value FROM run_results WHERE run_id=?", (rid,)).fetchall())
    assert vals["maintainability"] == 0.9 and vals["defect_rate"] == 1.0
    assert vals["test_coverage"] == 1.0  # untouched
    c.close()


def test_export_csv_round_trip(tmp_path: Path):
    """`retort export csv` joins runs+results and emits a header+row CSV
    that downstream tools (e.g. retort analyze) can consume."""
    import json

    from retort.storage.database import create_tables, get_engine, get_session_factory
    from retort.storage.models import ExperimentRun, RunResult, RunStatus

    db_path = tmp_path / "retort.db"
    engine = get_engine(db_path)
    create_tables(engine)
    session = get_session_factory(engine)()

    run = ExperimentRun(
        replicate=1,
        status=RunStatus.completed,
        run_config_json=json.dumps({"language": "python", "model": "opus"}),
    )
    session.add(run)
    session.flush()
    session.add(RunResult(run_id=run.id, metric_name="code_quality", value=0.85))
    session.add(RunResult(run_id=run.id, metric_name="build_time", value=1.0))
    session.commit()
    session.close()
    engine.dispose()

    runner = CliRunner()
    result = runner.invoke(cli, ["export", "csv", "--db", str(db_path)])
    assert result.exit_code == 0, result.output

    lines = [line for line in result.output.strip().splitlines() if line]
    assert lines[0].startswith("run_id,replicate,status,")
    # Factors and metrics appear as columns
    assert "language" in lines[0]
    assert "code_quality" in lines[0]
    assert "build_time" in lines[0]

    assert len(lines) == 2  # header + one row
    assert "python" in lines[1]
    assert "opus" in lines[1]
    assert "0.85" in lines[1]


class _StubExperiment:
    def __init__(self, name="test-exp"):
        self.name = name


class _StubWorkspaceConfig:
    def __init__(self, name="test-exp"):
        self.experiment = _StubExperiment(name)


def test_persist_design_matrix_creates_rows(tmp_path: Path):
    from retort.run.persist import _persist_design_matrix
    from retort.design.factors import FactorRegistry
    from retort.design.generator import generate_design
    from retort.storage.database import create_tables, get_engine, get_session_factory
    from retort.storage.models import (
        DesignMatrix, DesignMatrixCell, DesignMatrixRow, FactorLevel,
    )

    db_path = tmp_path / "retort.db"
    engine = get_engine(db_path)
    create_tables(engine)
    session = get_session_factory(engine)()

    registry = FactorRegistry()
    registry.add("language", ["python", "go"])
    registry.add("model", ["opus", "sonnet"])
    design = generate_design(registry, "screening")

    matrix_id, mapping = _persist_design_matrix(
        session, registry, design, "screening", _StubWorkspaceConfig(),
    )
    session.commit()

    # Matrix row created
    matrix = session.query(DesignMatrix).filter(DesignMatrix.id == matrix_id).one()
    assert matrix.name == "test-exp-screening"

    # FactorLevel rows created for every (factor, level) pair
    levels = {(fl.factor_name, fl.level_name)
              for fl in session.query(FactorLevel).all()}
    assert ("language", "python") in levels
    assert ("language", "go") in levels
    assert ("model", "opus") in levels
    assert ("model", "sonnet") in levels

    # One DesignMatrixRow per design row
    rows = session.query(DesignMatrixRow).filter(
        DesignMatrixRow.matrix_id == matrix_id,
    ).all()
    assert len(rows) == design.num_runs

    # Cells exist linking rows to factor levels
    cells = session.query(DesignMatrixCell).count()
    assert cells == len(rows) * 2  # 2 factors per row

    # Mapping covers every config
    assert len(mapping) == design.num_runs

    session.close()
    engine.dispose()


def test_persist_design_matrix_rejects_row_collision(tmp_path: Path):
    # Regression: design rows are keyed by POSITION, so a second --design whose
    # row N holds a different cell than the persisted matrix's row N used to be
    # silently remapped onto that row and overwrote its runs via
    # uq_run_replicate — the collision that clobbered 30 runs in exp-15 when a
    # new --design reused run indices 0-9 that already held other models. A
    # drifted row must now ERROR, not overwrite.
    import click
    import pytest

    from retort.run.persist import _persist_design_matrix
    from retort.design.factors import FactorRegistry
    from retort.design.generator import generate_design
    from retort.storage.database import create_tables, get_engine, get_session_factory

    db_path = tmp_path / "retort.db"
    engine = get_engine(db_path)
    create_tables(engine)

    reg_a = FactorRegistry()
    reg_a.add("language", ["python", "go"])
    reg_a.add("model", ["opus", "sonnet"])
    s1 = get_session_factory(engine)()
    _persist_design_matrix(
        s1, reg_a, generate_design(reg_a, "screening"), "screening",
        _StubWorkspaceConfig(),
    )
    s1.commit()
    s1.close()

    # A different roster at the same row positions must be refused, not merged.
    reg_b = FactorRegistry()
    reg_b.add("language", ["python", "go"])
    reg_b.add("model", ["glm", "kimi"])
    s2 = get_session_factory(engine)()
    with pytest.raises(click.ClickException, match="already exists"):
        _persist_design_matrix(
            s2, reg_b, generate_design(reg_b, "screening"), "screening",
            _StubWorkspaceConfig(),
        )
    s2.close()

    # Control: re-persisting the SAME roster still works (legit resume).
    s3 = get_session_factory(engine)()
    _persist_design_matrix(
        s3, reg_a, generate_design(reg_a, "screening"), "screening",
        _StubWorkspaceConfig(),
    )
    s3.commit()
    s3.close()
    engine.dispose()


def test_persist_design_matrix_idempotent(tmp_path: Path):
    """Re-running --resume must not duplicate the matrix or its rows."""
    from retort.run.persist import _persist_design_matrix
    from retort.design.factors import FactorRegistry
    from retort.design.generator import generate_design
    from retort.storage.database import create_tables, get_engine, get_session_factory
    from retort.storage.models import DesignMatrix, DesignMatrixRow, FactorLevel

    db_path = tmp_path / "retort.db"
    engine = get_engine(db_path)
    create_tables(engine)
    session = get_session_factory(engine)()

    registry = FactorRegistry()
    registry.add("language", ["python", "go"])
    registry.add("model", ["opus", "sonnet"])
    design = generate_design(registry, "screening")

    id1, map1 = _persist_design_matrix(
        session, registry, design, "screening", _StubWorkspaceConfig(),
    )
    session.commit()
    id2, map2 = _persist_design_matrix(
        session, registry, design, "screening", _StubWorkspaceConfig(),
    )
    session.commit()

    assert id1 == id2  # same matrix
    assert map1 == map2  # same row IDs
    # No duplicate matrices, rows, or factor levels
    assert session.query(DesignMatrix).count() == 1
    assert session.query(DesignMatrixRow).count() == design.num_runs
    assert session.query(FactorLevel).count() == 4  # 2 factors x 2 levels

    session.close()
    engine.dispose()


class TestRowsOption:
    def test_parse_rows(self):
        from retort.cli import _parse_rows
        assert _parse_rows(None) is None
        assert _parse_rows("3") == {3}
        assert _parse_rows("0-2, 5") == {0, 1, 2, 5}

    @pytest.mark.parametrize("bad", ["x", "3-1", "-1", "1-"])
    def test_parse_rows_rejects_bad_specs(self, bad):
        import click

        from retort.cli import _parse_rows
        with pytest.raises(click.ClickException):
            _parse_rows(bad)


class TestShardLogic:
    def test_no_shard_owns_everything(self):
        from retort.cli import _parse_shard, _shard_owns
        idx, total = _parse_shard(None)
        assert (idx, total) == (0, 1)
        assert _shard_owns("anything", 1, idx, total)

    def test_shard_partition_covers_everything(self):
        from retort.cli import _shard_owns
        # 100 (config_key, rep) pairs across 4 shards → each cell owned
        # by exactly one shard.
        keys = [(f"k{i}", r) for i in range(20) for r in range(1, 6)]
        ownership = {k: 0 for k in keys}
        for i in range(4):
            for k, r in keys:
                if _shard_owns(k, r, i, 4):
                    ownership[(k, r)] += 1
        assert all(v == 1 for v in ownership.values())

    def test_invalid_shard_format(self):
        import pytest as _pt
        from retort.cli import _parse_shard
        from click.exceptions import ClickException
        for bad in ["0", "1/0", "-1/4", "5/4", "x/4"]:
            with _pt.raises(ClickException):
                _parse_shard(bad)


def test_export_csv_excludes_failed_by_default(tmp_path: Path):
    import json

    from retort.storage.database import create_tables, get_engine, get_session_factory
    from retort.storage.models import ExperimentRun, RunStatus

    db_path = tmp_path / "retort.db"
    engine = get_engine(db_path)
    create_tables(engine)
    session = get_session_factory(engine)()
    session.add(ExperimentRun(
        replicate=1, status=RunStatus.completed,
        run_config_json=json.dumps({"language": "python"}),
    ))
    session.add(ExperimentRun(
        replicate=1, status=RunStatus.failed,
        run_config_json=json.dumps({"language": "rust"}),
    ))
    session.commit()
    session.close()
    engine.dispose()

    runner = CliRunner()
    # Default — failed excluded
    result = runner.invoke(cli, ["export", "csv", "--db", str(db_path)])
    assert result.exit_code == 0
    assert "python" in result.output
    assert "rust" not in result.output

    # --include-failed — both present
    result = runner.invoke(cli, ["export", "csv", "--db", str(db_path), "--include-failed"])
    assert result.exit_code == 0
    assert "python" in result.output
    assert "rust" in result.output


class TestEvaluateCommand:
    """Tests for `retort evaluate` bulk evaluation."""

    def _make_workspace(self, tmp_path: Path) -> Path:
        """Create a minimal workspace.yaml."""
        cfg = tmp_path / "workspace.yaml"
        cfg.write_text(
            "experiment:\n"
            "  name: test\n"
            "  visibility: private\n"
            "factors:\n"
            "  language:\n"
            "    levels: [python]\n"
            "responses:\n"
            "  - code_quality\n"
            "tasks:\n"
            "  - source: bundled://hello\n"
            "evaluation:\n"
            "  enabled: true\n"
            "  model: claude-haiku-4-5\n"
        )
        return cfg

    def test_no_args_error(self, tmp_path: Path):
        cfg = self._make_workspace(tmp_path)
        runner = CliRunner()
        result = runner.invoke(cli, ["evaluate", "--config", str(cfg)])
        assert result.exit_code != 0
        assert "Provide at least one RUN_DIR" in result.output

    def test_both_run_dirs_and_experiment_dir_error(self, tmp_path: Path):
        cfg = self._make_workspace(tmp_path)
        run_a = tmp_path / "run-a"
        run_a.mkdir()
        runner = CliRunner()
        result = runner.invoke(
            cli,
            ["evaluate", str(run_a), "--experiment-dir", str(tmp_path), "--config", str(cfg)],
        )
        assert result.exit_code != 0
        assert "not both" in result.output

    def test_experiment_dir_no_runs_folder(self, tmp_path: Path):
        cfg = self._make_workspace(tmp_path)
        runner = CliRunner()
        result = runner.invoke(
            cli, ["evaluate", "--experiment-dir", str(tmp_path), "--config", str(cfg)]
        )
        assert result.exit_code != 0
        assert "No runs/ directory" in result.output

    def test_experiment_dir_empty_runs(self, tmp_path: Path):
        cfg = self._make_workspace(tmp_path)
        (tmp_path / "runs").mkdir()
        runner = CliRunner()
        result = runner.invoke(
            cli, ["evaluate", "--experiment-dir", str(tmp_path), "--config", str(cfg)]
        )
        assert result.exit_code != 0
        assert "No rep directories" in result.output

    def test_experiment_dir_calls_evaluation_for_each_run(self, tmp_path: Path, monkeypatch):
        cfg = self._make_workspace(tmp_path)
        runs_root = tmp_path / "runs"
        runs_root.mkdir()
        # CLI walks two levels: runs/<cell>/<rep> — rep dirs start with "rep"
        cell_a = runs_root / "cell-a"
        cell_b = runs_root / "cell-b"
        cell_a.mkdir()
        cell_b.mkdir()
        rep_a = cell_a / "rep0"
        rep_b = cell_b / "rep0"
        rep_a.mkdir()
        rep_b.mkdir()

        called = []

        def _fake_eval(run_dir, eval_config, visibility, *, force=False, local_agents=None):
            called.append(run_dir)

        monkeypatch.setattr("retort.commands.scoring._run_auto_evaluation", _fake_eval)

        runner = CliRunner()
        result = runner.invoke(
            cli, ["evaluate", "--experiment-dir", str(tmp_path), "--config", str(cfg)]
        )
        assert result.exit_code == 0, result.output
        assert set(called) == {rep_a, rep_b}

    def test_multiple_run_dirs_calls_evaluation_for_each(self, tmp_path: Path, monkeypatch):
        cfg = self._make_workspace(tmp_path)
        run_a = tmp_path / "run-a"
        run_b = tmp_path / "run-b"
        run_a.mkdir()
        run_b.mkdir()

        called = []

        def _fake_eval(run_dir, eval_config, visibility, *, force=False, local_agents=None):
            called.append(run_dir)

        monkeypatch.setattr("retort.commands.scoring._run_auto_evaluation", _fake_eval)

        runner = CliRunner()
        result = runner.invoke(
            cli,
            ["evaluate", str(run_a), str(run_b), "--config", str(cfg)],
        )
        assert result.exit_code == 0, result.output
        assert set(called) == {run_a, run_b}

    def test_single_run_dir_still_works(self, tmp_path: Path, monkeypatch):
        cfg = self._make_workspace(tmp_path)
        run_a = tmp_path / "run-a"
        run_a.mkdir()

        called = []

        def _fake_eval(run_dir, eval_config, visibility, *, force=False, local_agents=None):
            called.append(run_dir)

        monkeypatch.setattr("retort.commands.scoring._run_auto_evaluation", _fake_eval)

        runner = CliRunner()
        result = runner.invoke(cli, ["evaluate", str(run_a), "--config", str(cfg)])
        assert result.exit_code == 0, result.output
        assert called == [run_a]


class TestDesignGenerateCommand:
    """Tests for `retort design generate`."""

    def _make_workspace(self, tmp_path: Path, fraction: float | None = None) -> Path:
        cfg = tmp_path / "workspace.yaml"
        fraction_line = f"  fraction: {fraction}\n" if fraction is not None else ""
        cfg.write_text(
            "experiment:\n"
            "  name: test\n"
            "factors:\n"
            "  language:\n"
            "    levels: [python, typescript, go, rust, java, clojure]\n"
            "  model:\n"
            "    levels: [opus-4-6, opus-4-7]\n"
            "  tooling:\n"
            "    levels: [none, beads]\n"
            "responses:\n"
            "  - code_quality\n"
            "tasks:\n"
            "  - source: bundled://rest-api-crud\n"
            "design:\n"
            f"{fraction_line}"
            "  screening_resolution: 3\n"
        )
        return cfg

    def test_generate_outputs_csv(self, tmp_path: Path):
        cfg = self._make_workspace(tmp_path)
        runner = CliRunner()
        result = runner.invoke(
            cli,
            ["design", "generate", "--phase", "screening", "--config", str(cfg), "-o", str(tmp_path / "design.csv")],
        )
        assert result.exit_code == 0, result.output
        assert (tmp_path / "design.csv").exists()

    def test_generate_stdout_csv(self, tmp_path: Path):
        cfg = self._make_workspace(tmp_path)
        runner = CliRunner()
        result = runner.invoke(
            cli,
            ["design", "generate", "--phase", "screening", "--config", str(cfg)],
        )
        assert result.exit_code == 0, result.output
        # Output should contain CSV header
        assert "language" in result.output

    def test_generate_with_fraction_reduces_rows(self, tmp_path: Path):
        """design.fraction = 0.25 should produce 6 rows for 6×2×2 design."""
        cfg = self._make_workspace(tmp_path, fraction=0.25)
        out_csv = tmp_path / "design.csv"
        runner = CliRunner()
        result = runner.invoke(
            cli,
            ["design", "generate", "--phase", "screening", "--config", str(cfg), "-o", str(out_csv)],
        )
        assert result.exit_code == 0, result.output
        assert out_csv.exists()
        import pandas as pd
        df = pd.read_csv(out_csv, index_col="run")
        assert len(df) == 6

    def test_generate_fraction_summary_in_output(self, tmp_path: Path):
        cfg = self._make_workspace(tmp_path, fraction=0.25)
        runner = CliRunner()
        result = runner.invoke(
            cli,
            ["design", "generate", "--phase", "screening", "--config", str(cfg), "-o", str(tmp_path / "d.csv")],
        )
        assert result.exit_code == 0, result.output
        assert "6/24" in result.output


class TestRunDesignFlag:
    """Tests for `retort run --design`."""

    def _make_workspace(self, tmp_path: Path) -> Path:
        cfg = tmp_path / "workspace.yaml"
        cfg.write_text(
            "experiment:\n"
            "  name: test\n"
            "factors:\n"
            "  language:\n"
            "    levels: [python, typescript, go]\n"
            "  model:\n"
            "    levels: [opus, sonnet]\n"
            "responses:\n"
            "  - code_quality\n"
            "tasks:\n"
            "  - source: bundled://rest-api-crud\n"
            "playpen:\n"
            "  runner: local\n"
            "  replicates: 1\n"
        )
        return cfg

    def _make_design_csv(self, tmp_path: Path) -> Path:
        """Write a minimal 2-row design CSV."""
        import pandas as pd
        df = pd.DataFrame([
            {"language": "python", "model": "opus"},
            {"language": "typescript", "model": "sonnet"},
        ])
        path = tmp_path / "design.csv"
        df.to_csv(path, index_label="run")
        return path

    def test_dry_run_with_design_csv(self, tmp_path: Path):
        """--design csv + --dry-run should list only the CSV rows."""
        cfg = self._make_workspace(tmp_path)
        design_csv = self._make_design_csv(tmp_path)
        runner = CliRunner()
        result = runner.invoke(
            cli,
            [
                "run",
                "--phase", "screening",
                "--config", str(cfg),
                "--design", str(design_csv),
                "--dry-run",
            ],
        )
        assert result.exit_code == 0, result.output
        # Should see exactly 2 run entries in dry-run output
        assert result.output.count("[RUN ]") == 2

    def test_rows_runs_only_the_given_design_positions(self, tmp_path: Path):
        """--rows 1 lists only the second CSV row: a driver can run one cell at a
        time (and hold one back from the daily scan) with row positions stable."""
        cfg = self._make_workspace(tmp_path)
        design_csv = self._make_design_csv(tmp_path)
        result = CliRunner().invoke(cli, [
            "run", "--phase", "screening", "--config", str(cfg),
            "--design", str(design_csv), "--rows", "1", "--dry-run",
        ])
        assert result.exit_code == 0, result.output
        assert result.output.count("[RUN ]") == 1
        run_lines = [l for l in result.output.splitlines() if "[RUN ]" in l]
        assert "typescript" in run_lines[0] and "python" not in run_lines[0]

    def test_design_csv_must_exist(self, tmp_path: Path):
        """--design pointing to a missing file should fail with exit code != 0."""
        cfg = self._make_workspace(tmp_path)
        runner = CliRunner()
        result = runner.invoke(
            cli,
            [
                "run",
                "--phase", "screening",
                "--config", str(cfg),
                "--design", str(tmp_path / "nonexistent.csv"),
                "--dry-run",
            ],
        )
        assert result.exit_code != 0

    def test_design_csv_overrides_fraction(self, tmp_path: Path):
        """--design csv should be used even if workspace has design.fraction set."""
        cfg = tmp_path / "workspace.yaml"
        cfg.write_text(
            "experiment:\n"
            "  name: test\n"
            "factors:\n"
            "  language:\n"
            "    levels: [python, typescript, go]\n"
            "  model:\n"
            "    levels: [opus, sonnet]\n"
            "responses:\n"
            "  - code_quality\n"
            "tasks:\n"
            "  - source: bundled://rest-api-crud\n"
            "playpen:\n"
            "  runner: local\n"
            "  replicates: 1\n"
            "design:\n"
            "  fraction: 0.25\n"
        )
        design_csv = self._make_design_csv(tmp_path)
        runner = CliRunner()
        result = runner.invoke(
            cli,
            [
                "run",
                "--phase", "screening",
                "--config", str(cfg),
                "--design", str(design_csv),
                "--dry-run",
            ],
        )
        assert result.exit_code == 0, result.output
        # CSV has 2 rows, not the fraction-reduced count
        assert result.output.count("[RUN ]") == 2

    def test_dry_run_accepts_configured_local_agents(self, tmp_path: Path):
        """Spec1 local harness profiles should pass run planning."""
        cfg = tmp_path / "workspace.yaml"
        cfg.write_text(
            "experiment:\n"
            "  name: test\n"
            "factors:\n"
            "  language:\n"
            "    levels: [python, go]\n"
            "  agent:\n"
            "    levels: [qwen-local, pi-dense]\n"
            "  model:\n"
            "    levels: [moe, dense]\n"
            "  thinking:\n"
            "    levels: [off, minimal]\n"
            "responses:\n"
            "  - code_quality\n"
            "tasks:\n"
            "  - source: bundled://rest-api-crud\n"
            "playpen:\n"
            "  runner: local\n"
            "  replicates: 1\n"
            "  local_agents:\n"
            "    qwen-local:\n"
            "      harness: omp\n"
            "    pi-dense:\n"
            "      harness: omp\n"
            "      model: dense\n"
        )

        runner = CliRunner()
        result = runner.invoke(
            cli,
            ["run", "--phase", "screening", "--config", str(cfg), "--dry-run"],
        )

        assert result.exit_code == 0, result.output
        assert "agent': 'qwen-local'" in result.output
        assert "agent': 'pi-dense'" in result.output

    def test_dry_run_accepts_codex_harness(self, tmp_path: Path):
        cfg = tmp_path / "workspace.yaml"
        cfg.write_text(
            "factors:\n"
            "  language:\n"
            "    levels: [python, go]\n"
            "  agent:\n"
            "    levels: [codex, codex-default]\n"
            "  framework:\n"
            "    levels: [fastapi, stdlib]\n"
            "responses: [code_quality]\n"
            "tasks:\n"
            "  - source: bundled://rest-api-crud\n"
            "playpen:\n"
            "  runner: local\n"
            "  replicates: 1\n"
            "  local_agents:\n"
            "    codex:\n"
            "      harness: codex\n"
            "      model: gpt-5.6-terra\n"
            "    codex-default:\n"
            "      harness: codex\n"
        )

        result = CliRunner().invoke(
            cli, ["run", "--phase", "screening", "--config", str(cfg), "--dry-run"]
        )

        assert result.exit_code == 0, result.output
        assert "agent': 'codex'" in result.output


class TestPromptFactor:
    """Tests for the prompt factor and file injection."""

    def _make_workspace_with_prompt(self, tmp_path: Path, prompt_levels: list[str]) -> Path:
        cfg = tmp_path / "workspace.yaml"
        levels_yaml = "[" + ", ".join(prompt_levels) + "]"
        cfg.write_text(
            "experiment:\n"
            "  name: test\n"
            "factors:\n"
            "  language:\n"
            "    levels: [python, go]\n"
            "  prompt:\n"
            f"    levels: {levels_yaml}\n"
            "responses:\n"
            "  - code_quality\n"
            "tasks:\n"
            "  - source: bundled://rest-api-crud\n"
            "playpen:\n"
            "  runner: local\n"
            "  replicates: 1\n"
        )
        return cfg

    def test_none_level_needs_no_file(self, tmp_path: Path):
        """prompt: none must work even when prompts_dir is None (no prompts/ directory)."""
        from retort.playpen.local_runner import LocalRunner
        from retort.playpen.runner import StackConfig, TaskSpec

        runner = LocalRunner(prompts_dir=None)
        stack = StackConfig(language="python", agent="claude-code", framework="unknown",
                            extra={"prompt": "none"})
        task = TaskSpec(name="t", description="d", prompt="Do the thing.")

        cmd = runner._build_agent_command(stack, task)
        assert cmd is not None
        # Base prompt only — no extra text from a file
        prompt_arg = cmd[cmd.index("-p") + 1]
        assert "none" not in prompt_arg  # level name itself should not appear

    def test_named_prompt_injected_into_command(self, tmp_path: Path):
        """A named prompt level appends the file text to the agent prompt."""
        from retort.playpen.local_runner import LocalRunner
        from retort.playpen.runner import StackConfig, TaskSpec

        prompts_dir = tmp_path / "prompts"
        prompts_dir.mkdir()
        (prompts_dir / "concise.md").write_text("Be concise. Minimise token usage.")

        runner = LocalRunner(prompts_dir=prompts_dir)
        stack = StackConfig(language="python", agent="claude-code", framework="unknown",
                            extra={"prompt": "concise"})
        task = TaskSpec(name="t", description="d", prompt="Do the thing.")

        cmd = runner._build_agent_command(stack, task)
        assert cmd is not None
        prompt_arg = cmd[cmd.index("-p") + 1]
        assert "Be concise" in prompt_arg

    def test_missing_prompt_file_raises(self, tmp_path: Path):
        """A non-none prompt level with no matching file must raise FileNotFoundError."""
        import pytest
        from retort.playpen.local_runner import LocalRunner
        from retort.playpen.runner import StackConfig, TaskSpec

        prompts_dir = tmp_path / "prompts"
        prompts_dir.mkdir()  # directory exists but file does not

        runner = LocalRunner(prompts_dir=prompts_dir)
        stack = StackConfig(language="python", agent="claude-code", framework="unknown",
                            extra={"prompt": "tdd"})
        task = TaskSpec(name="t", description="d", prompt="Do the thing.")

        with pytest.raises(FileNotFoundError, match="tdd"):
            runner._build_agent_command(stack, task)

    def test_no_prompts_dir_with_named_level_raises(self, tmp_path: Path):
        """Named prompt level with no prompts_dir configured must raise immediately."""
        import pytest
        from retort.playpen.local_runner import LocalRunner
        from retort.playpen.runner import StackConfig, TaskSpec

        runner = LocalRunner(prompts_dir=None)
        stack = StackConfig(language="python", agent="claude-code", framework="unknown",
                            extra={"prompt": "verbose"})
        task = TaskSpec(name="t", description="d", prompt="Do the thing.")

        with pytest.raises(FileNotFoundError, match="prompts directory"):
            runner._build_agent_command(stack, task)


def test_playpen_accepts_local_agent_defaults():
    from retort.config.loader import load_workspace_dict

    cfg = load_workspace_dict(
        {
            "factors": {"language": {"levels": ["python"]}},
            "responses": ["code_quality"],
            "tasks": [{"source": "bundled://rest-api-crud"}],
            "playpen": {
                "runner": "local",
                "model": "moe",
                "thinking": "minimal",
                "local_agents": {
                    "qwen-local": {
                        "harness": "omp",
                        "model": "dense",
                        "thinking": False,
                    },
                },
            },
        }
    )

    assert cfg.playpen.model == "moe"
    assert cfg.playpen.thinking == "minimal"
    assert cfg.playpen.local_agents["qwen-local"].harness == "omp"
    assert cfg.playpen.local_agents["qwen-local"].model == "dense"
    assert cfg.playpen.local_agents["qwen-local"].thinking == "off"


class TestCostLimitEnforcement:
    """Tests for cost_limit_usd enforcement in retort run."""

    def _make_workspace(self, tmp_path: Path, cost_limit: float | None = None) -> Path:
        cfg = tmp_path / "workspace.yaml"
        limit_line = f"  cost_limit_usd: {cost_limit}\n" if cost_limit is not None else ""
        cfg.write_text(
            "experiment:\n"
            "  name: test\n"
            "factors:\n"
            "  language:\n"
            "    levels: [python, go]\n"
            "  model:\n"
            "    levels: [opus, sonnet]\n"
            "responses:\n"
            "  - code_quality\n"
            "tasks:\n"
            "  - source: bundled://rest-api-crud\n"
            "playpen:\n"
            "  runner: local\n"
            "  replicates: 1\n"
            + limit_line
        )
        return cfg

    def _patch_runner(self, monkeypatch, cost_per_run: float = 0.04):
        """Patch LocalRunner + helpers so no real execution happens."""
        from retort.playpen.runner import RunArtifacts, TaskSpec
        from retort.scoring.collector import ScoreVector

        monkeypatch.setattr(
            "retort.playpen.local_runner.LocalRunner.provision",
            lambda *a, **k: "env-1",
        )
        monkeypatch.setattr(
            "retort.playpen.local_runner.LocalRunner.execute",
            lambda *a, **k: RunArtifacts(
                exit_code=0,
                duration_seconds=0.1,
                token_count=10,
                metadata={"total_cost_usd": str(cost_per_run)},
            ),
        )
        monkeypatch.setattr(
            "retort.playpen.local_runner.LocalRunner.teardown",
            lambda *a, **k: None,
        )
        monkeypatch.setattr(
            "retort.scoring.collector.ScoreCollector.collect",
            lambda *a, **k: ScoreVector(scores=[]),
        )
        # See TestRunExecutionPath._patch: `retort run` preflights the judge, and
        # these tests are about the cost limit, not the judge.
        monkeypatch.setattr("retort.cli._eval_tooling_preflight",
                            lambda *a, **k: (True, "stubbed for test"))
        monkeypatch.setattr(
            "retort.playpen.task_loader.load_task",
            lambda source: TaskSpec(name="test", description="test task", prompt="Do it."),
        )

    def test_run_aborts_when_cost_limit_exceeded(self, tmp_path: Path, monkeypatch):
        """Accumulated cost exceeding cost_limit_usd aborts the run with a clear error."""
        # 2 runs at $0.04 each = $0.08 > $0.05 limit; should abort after first run
        cfg = self._make_workspace(tmp_path, cost_limit=0.05)
        self._patch_runner(monkeypatch, cost_per_run=0.04)

        runner = CliRunner()
        result = runner.invoke(cli, ["run", "--phase", "screening", "--config", str(cfg)])

        assert result.exit_code != 0
        assert "cost_limit_usd" in result.output

    def test_run_aborts_when_token_limit_exceeded(self, tmp_path: Path, monkeypatch):
        """token_limit aborts even at $0 reported cost — the guardrail for agents
        (omp via OpenRouter) that report tokens but no dollar cost, where
        cost_limit_usd is blind. 10 tokens/run, 2 runs > 15-token limit."""
        cfg = tmp_path / "workspace.yaml"
        cfg.write_text(
            "experiment:\n  name: test\n"
            "factors:\n  language:\n    levels: [python, go]\n"
            "  model:\n    levels: [opus, sonnet]\n"
            "responses:\n  - code_quality\n"
            "tasks:\n  - source: bundled://rest-api-crud\n"
            "playpen:\n  runner: local\n  replicates: 1\n  token_limit: 15\n"
        )
        self._patch_runner(monkeypatch, cost_per_run=0.0)  # $0 cost — only tokens

        runner = CliRunner()
        args = ["run", "--phase", "screening", "--config", str(cfg)]
        result = runner.invoke(cli, args)

        assert result.exit_code != 0
        assert "token_limit" in result.output

    def test_run_completes_when_no_cost_limit(self, tmp_path: Path, monkeypatch):
        """Without cost_limit_usd, all runs complete regardless of accumulated cost."""
        cfg = self._make_workspace(tmp_path)  # no cost_limit
        self._patch_runner(monkeypatch, cost_per_run=100.0)

        runner = CliRunner()
        result = runner.invoke(cli, ["run", "--phase", "screening", "--config", str(cfg)])

        assert result.exit_code == 0, result.output
        assert "cost_limit_usd" not in result.output


class TestConformanceGate:
    """A run whose tests never executed (test_coverage == 0) is not a valid
    success — the gate marks it failed rather than a zero-scored completion."""

    @staticmethod
    def _scores(**metrics):
        from types import SimpleNamespace
        return SimpleNamespace(
            scores=[SimpleNamespace(metric_name=k, value=v) for k, v in metrics.items()]
        )

    def test_tests_ran_passes(self):
        from retort.run.evaluate import _tests_did_not_run
        assert _tests_did_not_run(self._scores(test_coverage=1.0, code_quality=0.8)) is False

    def test_tests_did_not_run_fails(self):
        from retort.run.evaluate import _tests_did_not_run
        assert _tests_did_not_run(self._scores(test_coverage=0.0, code_quality=0.0)) is True

    def test_partial_coverage_is_not_gated(self):
        from retort.run.evaluate import _tests_did_not_run
        assert _tests_did_not_run(self._scores(test_coverage=0.46)) is False

    def test_no_test_coverage_metric_no_gate(self):
        from retort.run.evaluate import _tests_did_not_run
        assert _tests_did_not_run(self._scores(code_quality=0.8)) is False


class TestSecondOpinionGate:
    """The opus second-opinion spec gate: pass if the first eval reaches 1.0;
    else take one more opinion; fail only if both fall short."""

    @staticmethod
    def _patch(monkeypatch, covs):
        # Patch the seams where their CALLER lives. _spec_conformance_passes
        # resolves these by bare name in retort.run.evaluate; a patch on
        # retort.cli only rebinds the re-export and never reaches it.
        import retort.run.evaluate as evaluate
        seq = list(covs)
        calls = {"n": 0}

        def fake_eval(*a, **k):
            calls["n"] += 1

        monkeypatch.setattr(evaluate, "_run_auto_evaluation", fake_eval)
        monkeypatch.setattr(evaluate, "_read_requirement_coverage", lambda run_dir: seq.pop(0))
        return calls

    def test_first_pass_short_circuits(self, monkeypatch, tmp_path):
        from retort.run.evaluate import _spec_conformance_passes
        calls = self._patch(monkeypatch, [1.0])
        passed, cov = _spec_conformance_passes(tmp_path, object(), "public")
        assert passed is True and cov == 1.0 and calls["n"] == 1

    def test_second_opinion_rescues(self, monkeypatch, tmp_path):
        from retort.run.evaluate import _spec_conformance_passes
        calls = self._patch(monkeypatch, [0.83, 1.0])
        passed, cov = _spec_conformance_passes(tmp_path, object(), "public")
        assert passed is True and cov == 1.0 and calls["n"] == 2

    def test_both_fail(self, monkeypatch, tmp_path):
        from retort.run.evaluate import _spec_conformance_passes
        calls = self._patch(monkeypatch, [0.83, 0.92])
        passed, cov = _spec_conformance_passes(tmp_path, object(), "public")
        assert passed is False and cov == 0.92 and calls["n"] == 2  # best of the two

    def test_both_none_inconclusive(self, monkeypatch, tmp_path):
        from retort.run.evaluate import _spec_conformance_passes
        calls = self._patch(monkeypatch, [None, None])
        verdict, cov = _spec_conformance_passes(tmp_path, object(), "public")
        assert verdict is None and cov is None and calls["n"] == 2

    def test_one_real_one_none_is_inconclusive(self, monkeypatch, tmp_path):
        # One real short eval + one that couldn't run -> inconclusive, NOT a fail
        # (the usage-limit case that must not record a false failure).
        from retort.run.evaluate import _spec_conformance_passes
        calls = self._patch(monkeypatch, [0.83, None])
        verdict, cov = _spec_conformance_passes(tmp_path, object(), "public")
        assert verdict is None and cov == 0.83 and calls["n"] == 2


class TestReevaluatePersist:
    """Non-destructive persistence of requirement_coverage onto archived runs."""

    @staticmethod
    def _make_db(path):
        import sqlite3, json
        con = sqlite3.connect(path)
        con.execute("CREATE TABLE experiment_runs (id INTEGER PRIMARY KEY, replicate INTEGER, "
                    "status TEXT, finished_at TEXT, run_config_json TEXT)")
        con.execute("CREATE TABLE run_results (id INTEGER PRIMARY KEY, run_id INTEGER, "
                    "metric_name TEXT, value REAL)")
        cfg = json.dumps({"language": "go", "model": "claude-opus-4-8", "tooling": "none"})
        con.execute("INSERT INTO experiment_runs (id, replicate, status, finished_at, run_config_json) "
                    "VALUES (1, 2, 'completed', '2026-06-01', ?)", (cfg,))
        con.execute("INSERT INTO run_results (run_id, metric_name, value) VALUES (1, 'code_quality', 0.9)")
        con.commit(); con.close()

    def test_persist_and_detect(self, tmp_path):
        from retort.run.persist import _persist_requirement_coverage, _run_has_requirement_coverage
        db = tmp_path / "retort.db"
        self._make_db(db)
        cfg = {"language": "go", "model": "claude-opus-4-8", "tooling": "none"}
        assert _run_has_requirement_coverage(db, cfg, 2) is False
        assert _persist_requirement_coverage(db, cfg, 2, 0.917) is True
        assert _run_has_requirement_coverage(db, cfg, 2) is True
        import sqlite3
        v = sqlite3.connect(db).execute(
            "SELECT value FROM run_results WHERE metric_name='requirement_coverage'").fetchone()[0]
        assert v == 0.917

    def test_persist_is_idempotent_replace(self, tmp_path):
        from retort.run.persist import _persist_requirement_coverage
        db = tmp_path / "retort.db"
        self._make_db(db)
        cfg = {"language": "go", "model": "claude-opus-4-8", "tooling": "none"}
        _persist_requirement_coverage(db, cfg, 2, 0.5)
        _persist_requirement_coverage(db, cfg, 2, 1.0)  # replace, not duplicate
        import sqlite3
        rows = sqlite3.connect(db).execute(
            "SELECT value FROM run_results WHERE metric_name='requirement_coverage'").fetchall()
        assert rows == [(1.0,)]

    def test_persist_no_match_returns_false(self, tmp_path):
        from retort.run.persist import _persist_requirement_coverage
        db = tmp_path / "retort.db"
        self._make_db(db)
        cfg = {"language": "rust", "model": "x", "tooling": "none"}  # no such run
        assert _persist_requirement_coverage(db, cfg, 2, 1.0) is False

    @staticmethod
    def _make_db_no_tooling(path):
        """A run whose run_config_json has NO tooling key (exp-7/8 shape)."""
        import sqlite3, json
        con = sqlite3.connect(path)
        con.execute("CREATE TABLE experiment_runs (id INTEGER PRIMARY KEY, replicate INTEGER, "
                    "status TEXT, finished_at TEXT, run_config_json TEXT)")
        con.execute("CREATE TABLE run_results (id INTEGER PRIMARY KEY, run_id INTEGER, "
                    "metric_name TEXT, value REAL)")
        cfg = json.dumps({"language": "erlang", "model": "claude-opus-4-7"})  # no tooling
        con.execute("INSERT INTO experiment_runs (id, replicate, status, finished_at, run_config_json) "
                    "VALUES (1, 1, 'completed', '2026-06-04', ?)", (cfg,))
        con.commit(); con.close()

    def test_tooling_free_design_matches(self, tmp_path):
        """Regression: a design without a tooling factor must still match.

        run_config is {language, model} with no tooling; the matcher used to do
        `json_extract(...,'$.tooling') = NULL` (never true in SQL), so reevaluate
        found 0 runs and persisted nothing for exp-7/8. The IS NULL fix restores
        matching.
        """
        from retort.run.persist import (
            _run_completed_exists,
            _run_has_requirement_coverage,
            _persist_requirement_coverage,
            _factor_match_sql,
        )
        db = tmp_path / "retort.db"
        self._make_db_no_tooling(db)
        cfg = {"language": "erlang", "model": "claude-opus-4-7"}  # no tooling key

        # the SQL fragment uses IS NULL for the absent tooling factor
        where, params = _factor_match_sql(cfg)
        assert "tooling') IS NULL" in where
        assert params == ["erlang", "claude-opus-4-7"]

        assert _run_completed_exists(db, cfg, 1) is True
        assert _run_has_requirement_coverage(db, cfg, 1) is False
        assert _persist_requirement_coverage(db, cfg, 1, 1.0) is True
        assert _run_has_requirement_coverage(db, cfg, 1) is True

    def test_tooling_free_config_does_not_match_tooled_run(self, tmp_path):
        """A {language,model} query must NOT match a row that has tooling set
        (IS NULL only matches genuinely-absent tooling)."""
        from retort.run.persist import _run_completed_exists
        db = tmp_path / "retort.db"
        self._make_db(db)  # this run HAS tooling=none
        cfg = {"language": "go", "model": "claude-opus-4-8"}  # no tooling key
        assert _run_completed_exists(db, cfg, 2) is False


def test_run_config_from_cell_name_parses_all_factors():
    """Cell-name parsing must generalise over factors (not just lang/model/tooling)."""
    from retort.run.persist import _run_config_from_cell_name
    assert _run_config_from_cell_name("language=go_model=sonnet_prompt=ATDD") == {
        "language": "go", "model": "sonnet", "prompt": "ATDD"}
    # model values with '-' and '.' must stay intact (not split on them)
    assert _run_config_from_cell_name(
        "language=python_model=opus-4.8-fast_prompt=TDD") == {
        "language": "python", "model": "opus-4.8-fast", "prompt": "TDD"}
    # legacy tooling factor still parses
    assert _run_config_from_cell_name("language=go_model=sonnet_tooling=beads") == {
        "language": "go", "model": "sonnet", "tooling": "beads"}
    # keys must NOT swallow the '_' separator (the _model bug)
    rc = _run_config_from_cell_name("language=go_model=sonnet_prompt=ATDD")
    assert all(not k.startswith("_") for k in rc)
    assert _run_config_from_cell_name("not-a-cell") is None


def test_factor_match_sql_matches_every_factor():
    """The WHERE must constrain ALL factors, incl. prompt — not just lang/model/tooling."""
    from retort.run.persist import _factor_match_sql
    where, params = _factor_match_sql(
        {"language": "go", "model": "sonnet", "prompt": "ATDD"})
    # prompt must appear (the bug: ignored -> matched all prompt variants)
    assert "$.prompt" in where and "ATDD" in params
    assert "$.language" in where and "go" in params
    assert "$.model" in where and "sonnet" in params
    # tooling is matched as JSON null when absent (exp-7/8 fix preserved)
    assert "$.tooling') IS NULL" in where


def test_run_row_exists_distinguishes_orphan(tmp_path: Path):
    """Orphan detection underpins the reevaluate health-check: a prompt-factor
    run must match its own row and NOT a different prompt's row."""
    import json

    from retort.run.persist import _run_row_exists
    db = tmp_path / "retort.db"
    con = sqlite3.connect(db)
    con.execute(
        "CREATE TABLE experiment_runs (id INTEGER PRIMARY KEY, "
        "run_config_json TEXT, replicate INTEGER, status TEXT)")
    con.execute(
        "INSERT INTO experiment_runs (run_config_json, replicate, status) "
        "VALUES (?,?,?)",
        (json.dumps({"language": "go", "model": "sonnet", "prompt": "ATDD"}),
         1, "completed"))
    con.commit()
    con.close()
    rc = {"language": "go", "model": "sonnet", "prompt": "ATDD"}
    assert _run_row_exists(db, rc, 1)
    # different prompt = orphan (the bug matched it anyway, ignoring prompt)
    assert not _run_row_exists(db, {**rc, "prompt": "TDD"}, 1)
    # different replicate = not found
    assert not _run_row_exists(db, rc, 2)


def test_diagnose_classifies_tooling_false_failure(tmp_path: Path):
    """diagnose must re-test a failed run's archive and, when it now passes,
    classify it TOOLING (a scorer false-failure), not GENUINE."""
    import json
    import shutil as _sh

    import pytest
    if _sh.which("go") is None:
        pytest.skip("go toolchain not installed")
    exp = tmp_path
    cell = "language=go_model=sonnet"
    rep = exp / "runs" / cell / "rep1"
    rep.mkdir(parents=True)
    (rep / "go.mod").write_text("module ex\ngo 1.21\n")
    (rep / "calc.go").write_text(
        "package main\nfunc Add(a, b int) int { return a + b }\nfunc main() {}\n")
    (rep / "calc_test.go").write_text(
        "package main\nimport \"testing\"\n\n"
        "func TestAdd(t *testing.T) {\n\tif Add(1, 2) != 3 {\n\t\tt.Fail()\n\t}\n}\n")
    db = exp / "retort.db"
    con = sqlite3.connect(db)
    con.execute("CREATE TABLE experiment_runs (id INTEGER PRIMARY KEY, "
                "run_config_json TEXT, replicate INTEGER, status TEXT, "
                "error_message TEXT)")
    con.execute("CREATE TABLE run_results (run_id INTEGER, metric_name TEXT, "
                "value REAL)")
    con.execute("INSERT INTO experiment_runs (run_config_json, replicate, status, "
                "error_message) VALUES (?,?,?,?)",
                (json.dumps({"language": "go", "model": "sonnet"}), 1, "failed",
                 "tests did not run (test_coverage=0)"))
    con.execute("INSERT INTO run_results VALUES (1, 'test_coverage', 0.0)")
    con.commit()
    con.close()
    result = CliRunner().invoke(cli, ["diagnose", "--experiment-dir", str(exp)])
    assert result.exit_code == 0, result.output
    assert "1 TOOLING, 0 GENUINE" in result.output
    assert "[TOOLING" in result.output


def test_diagnose_names_an_output_token_limit_stop(tmp_path: Path):
    """exp-105b: Qwen4's reasoning used the whole output budget on every continuation.
    diagnose said "failed (no recorded reason)"; it must name the stop and its counts."""
    import json

    exp = tmp_path
    rep = exp / "runs" / "language=typescript_model=q4" / "rep1-failed"
    rep.mkdir(parents=True)
    (rep / "index.ts").write_text("export {}\n")            # it wrote code: not HARNESS
    (rep / "_agent_stdout.log").write_text(
        "⚠️ **No visible answer was produced.** The model hit its output-token limit on "
        "every continuation attempt\n")
    (rep / ".hermes_usage.json").write_text(json.dumps({"api_calls": 37, "output_tokens": 212784}))
    con = sqlite3.connect(exp / "retort.db")
    con.execute("CREATE TABLE experiment_runs (id INTEGER PRIMARY KEY, run_config_json TEXT, "
                "replicate INTEGER, status TEXT, error_message TEXT)")
    con.execute("CREATE TABLE run_results (run_id INTEGER, metric_name TEXT, value REAL)")
    con.execute("INSERT INTO experiment_runs (run_config_json, replicate, status, error_message) "
                "VALUES (?,?,?,?)",
                (json.dumps({"language": "typescript", "model": "q4"}), 1, "crashed", None))
    con.executemany("INSERT INTO run_results VALUES (1, ?, ?)",
                    [("_cost_usd", 0.0), ("_duration_seconds", 4995.0), ("test_coverage", 1.0)])
    con.commit()
    con.close()
    result = CliRunner().invoke(cli, ["diagnose", "--experiment-dir", str(exp)])
    assert result.exit_code == 0, result.output
    assert "1 GENUINE" in result.output
    assert "output-token limit" in result.output
    assert "37 API calls, 212784 output tokens" in result.output
    assert "no recorded reason" not in result.output


def test_agent_stop_cause_is_none_without_a_known_message(tmp_path: Path):
    from retort.run.workspace import _agent_stop_cause
    (tmp_path / "_agent_stdout.log").write_text("all done\n")
    assert _agent_stop_cause(tmp_path) is None
    (tmp_path / "_agent_stderr.log").write_text("🔁 ... Repetition Detected ...")
    assert _agent_stop_cause(tmp_path).startswith("repetition loop")


def test_diagnose_flags_interrupted_usage_casualty(tmp_path: Path):
    """A failed run that burned ~$0 and finished instantly is classified
    INTERRUPTED (usage limit / kill), not a GENUINE model failure."""
    import json

    from retort.cli import main as _cli  # noqa: F401
    exp = tmp_path
    (exp / "runs").mkdir()
    db = exp / "retort.db"
    con = sqlite3.connect(db)
    con.execute("CREATE TABLE experiment_runs (id INTEGER PRIMARY KEY, "
                "run_config_json TEXT, replicate INTEGER, status TEXT, "
                "error_message TEXT)")
    con.execute("CREATE TABLE run_results (run_id INTEGER, metric_name TEXT, "
                "value REAL)")
    con.execute("INSERT INTO experiment_runs (run_config_json, replicate, status, "
                "error_message) VALUES (?,?,?,?)",
                (json.dumps({"language": "rust", "model": "sonnet"}), 1, "failed",
                 ""))
    # ~$0 cost, near-instant, no coverage = the interruption signature
    con.executemany("INSERT INTO run_results VALUES (1, ?, ?)",
                    [("_cost_usd", 0.0), ("_duration_seconds", 4.0),
                     ("test_coverage", 0.0)])
    con.commit()
    con.close()
    result = CliRunner().invoke(cli, ["diagnose", "--experiment-dir", str(exp)])
    assert result.exit_code == 0, result.output
    assert "INTERRUPTED" in result.output
    assert "0 GENUINE" in result.output


# ---------------------------------------------------------------------------
# Self-repair helpers + the `recover` command (previously uncovered — the code
# the cli.py -> commands/ split will move, so it needs a safety net first).
# ---------------------------------------------------------------------------

def _make_failed_run_db(db_path: Path, cfg: dict, replicate: int, *, status="failed",
                        req_cov=None):
    """A retort.db (real ORM schema) with one non-passing experiment_run."""
    import json
    from retort.storage.database import create_tables, get_engine, get_session_factory
    from retort.storage.models import ExperimentRun, RunResult, RunStatus

    engine = get_engine(db_path)
    create_tables(engine)
    session = get_session_factory(engine)()
    run = ExperimentRun(replicate=replicate, status=getattr(RunStatus, status),
                        run_config_json=json.dumps(cfg), error_message="tests did not run")
    session.add(run)
    session.flush()
    session.add(RunResult(run_id=run.id, metric_name="test_coverage", value=0.0))
    if req_cov is not None:
        session.add(RunResult(run_id=run.id, metric_name="requirement_coverage", value=req_cov))
    session.commit()
    session.close()
    engine.dispose()


def test_repair_prior_run_finds_and_skips(tmp_path: Path):
    from retort.run.workspace import _repair_prior_run

    cfg = {"language": "go", "model": "sonnet"}
    _make_failed_run_db(tmp_path / "retort.db", cfg, 1, status="failed", req_cov=0.9)
    # archived code for the failed cell
    rep = tmp_path / "runs" / "language=go_model=sonnet" / "rep1"
    rep.mkdir(parents=True)
    (rep / "calc.go").write_text("package main\n")
    (rep / "TASK.md").write_text("do it")  # a skip-listed file, not "code"

    prior = _repair_prior_run(str(tmp_path), "go", 1)
    assert prior is not None
    assert prior["dir"] == rep and prior["status"] == "failed" and prior["req_cov"] == 0.9

    # no such (language, replicate) → None
    assert _repair_prior_run(str(tmp_path), "go", 2) is None
    # a run that already passed (req_cov 1.0) → nothing to repair
    _make_failed_run_db(tmp_path / "passed.db", {"language": "rust", "model": "x"}, 1,
                        status="completed", req_cov=1.0)
    (tmp_path / "runs" / "language=rust_model=x" / "rep1").mkdir(parents=True)
    (tmp_path / "runs" / "language=rust_model=x" / "rep1" / "a.rs").write_text("fn main(){}")
    assert _repair_prior_run(str(tmp_path / "passed.db"), "rust", 1) is None


def test_seed_repair_workspace_seeds_code_and_feedback(tmp_path: Path):
    import json
    from retort.run.workspace import _seed_repair_workspace

    prior_dir = tmp_path / "prior"
    prior_dir.mkdir()
    (prior_dir / "calc.go").write_text("package main\nfunc Add(a,b int) int { return a }\n")
    (prior_dir / "stack.json").write_text("{}")  # skip-listed, must NOT copy
    (prior_dir / "assessment.json").write_text(
        json.dumps({"top_findings": [{"title": "Add is wrong"}]}))

    reqs = tmp_path / "REQUIREMENTS.json"
    reqs.write_text(json.dumps({"requirements": [
        {"id": "R1", "requirement": "Add must sum", "how_to_verify": "go test"}]}))

    env = tmp_path / "env"
    env.mkdir()
    (env / "TASK.md").write_text("Original task text.")
    _seed_repair_workspace(env, {"dir": prior_dir, "status": "failed", "req_cov": 0.9}, reqs)

    assert (env / "calc.go").read_text().startswith("package main")  # code seeded
    assert not (env / "stack.json").exists()                          # skip-listed excluded
    fb = (env / "FEEDBACK.md").read_text()
    assert "R1" in fb and "Add must sum" in fb                        # requirement checklist
    assert "requirement_coverage 0.90" in fb                          # verdict
    assert "Add is wrong" in fb                                       # assessment finding
    assert (env / "REQUIREMENTS.json").exists()                       # checklist copied in
    assert (env / "TASK.md").read_text().startswith("# REPAIR TASK")  # banner prepended
    assert "Original task text." in (env / "TASK.md").read_text()     # original kept


def test_nonpassing_languages(tmp_path: Path):
    from retort.commands.scoring import _nonpassing_languages
    import json
    db = tmp_path / "retort.db"
    con = sqlite3.connect(db)
    con.execute("CREATE TABLE experiment_runs (id INTEGER PRIMARY KEY, run_config_json TEXT, status TEXT)")
    rows = [("python", "completed"), ("go", "failed"), ("rust", "crashed"),
            ("go", "completed"), ("java", "failed")]
    for lang, st in rows:
        con.execute("INSERT INTO experiment_runs (run_config_json, status) VALUES (?,?)",
                    (json.dumps({"language": lang}), st))
    con.commit(); con.close()
    # go has a failed AND a completed cell → still listed; python (all completed) excluded
    assert _nonpassing_languages(tmp_path) == ["go", "java", "rust"]
    # missing db → empty, no crash
    assert _nonpassing_languages(tmp_path / "nope") == []


def test_recover_chains_diagnose_and_rescore(tmp_path: Path):
    """`recover --no-reevaluate` runs diagnose then rescore --only-failed, and a
    tooling false-failure (go code that actually builds) flips to completed."""
    import shutil as _sh
    import pytest
    if _sh.which("go") is None:
        pytest.skip("go toolchain not installed")

    exp = tmp_path
    rep = exp / "runs" / "language=go_model=sonnet" / "rep1"
    rep.mkdir(parents=True)
    (rep / "go.mod").write_text("module ex\ngo 1.21\n")
    (rep / "calc.go").write_text(
        "package main\nfunc Add(a, b int) int { return a + b }\nfunc main() {}\n")
    (rep / "calc_test.go").write_text(
        "package main\nimport \"testing\"\n\n"
        "func TestAdd(t *testing.T) {\n\tif Add(1, 2) != 3 {\n\t\tt.Fail()\n\t}\n}\n")
    _make_failed_run_db(exp / "retort.db", {"language": "go", "model": "sonnet"}, 1)
    (exp / "workspace.yaml").write_text(
        "experiment:\n  name: test\n  visibility: private\n"
        "factors:\n  language:\n    levels: [go]\n"
        "responses:\n  - code_quality\n  - test_coverage\n"
        "tasks:\n  - source: bundled://rest-api-crud\n")

    result = CliRunner().invoke(cli, ["recover", "--experiment-dir", str(exp), "--no-reevaluate"])
    assert result.exit_code == 0, result.output
    assert "diagnose" in result.output and "rescore" in result.output
    # rescore recovered the tooling false-failure → status flipped to completed
    con = sqlite3.connect(exp / "retort.db")
    status = con.execute("SELECT status FROM experiment_runs").fetchone()[0]
    con.close()
    assert status == "completed"


def test_reevaluate_persists_coverage_offline(tmp_path: Path, monkeypatch):
    """`retort reevaluate` iterates archived cells, matches DB rows, and persists
    requirement_coverage — exercised with the judge model mocked out."""
    import retort.commands.scoring as clic

    cfg = {"language": "go", "model": "sonnet"}
    _make_failed_run_db(tmp_path / "retort.db", cfg, 1, status="completed")  # completed, no coverage yet
    rep = tmp_path / "runs" / "language=go_model=sonnet" / "rep1"
    rep.mkdir(parents=True)
    (rep / "calc.go").write_text("package main\n")
    (tmp_path / "workspace.yaml").write_text(
        "experiment:\n  name: test\n  visibility: private\n"
        "factors:\n  language:\n    levels: [go]\n"
        "responses:\n  - code_quality\n"
        "tasks:\n  - source: bundled://rest-api-crud\n"
        "evaluation:\n  enabled: true\n  model: claude-haiku-4-5\n")

    monkeypatch.setattr(clic, "_eval_tooling_preflight", lambda *a, **k: (True, "ok"))
    monkeypatch.setattr(clic, "_spec_conformance_passes", lambda *a, **k: (True, 1.0))

    result = CliRunner().invoke(cli, ["reevaluate", "--experiment-dir", str(tmp_path)])
    assert result.exit_code == 0, result.output
    v = sqlite3.connect(tmp_path / "retort.db").execute(
        "SELECT value FROM run_results WHERE metric_name='requirement_coverage'").fetchone()
    assert v is not None and v[0] == 1.0


def test_reevaluate_keep_passing_never_rejudges_a_settled_pass(tmp_path: Path, monkeypatch):
    """#60: `recover` re-judged a 1.00 run to 0.92 — judge variance overwrote a
    pass. With --keep-passing a 1.0 run is skipped; a sub-1.0 run is still re-judged."""
    import retort.commands.scoring as clic
    from retort.run.persist import _persist_requirement_coverage

    db = tmp_path / "retort.db"
    _make_failed_run_db(db, {"language": "go", "model": "sonnet"}, 1, status="completed")
    (tmp_path / "runs" / "language=go_model=sonnet" / "rep1").mkdir(parents=True)
    (tmp_path / "workspace.yaml").write_text(
        "experiment:\n  name: test\n  visibility: private\n"
        "factors:\n  language:\n    levels: [go]\n"
        "responses:\n  - code_quality\n"
        "tasks:\n  - source: bundled://rest-api-crud\n")
    monkeypatch.setattr(clic, "_eval_tooling_preflight", lambda *a, **k: (True, "ok"))
    monkeypatch.setattr(clic, "_spec_conformance_passes", lambda *a, **k: (False, 0.92))

    def cov():
        return sqlite3.connect(db).execute(
            "SELECT value FROM run_results WHERE metric_name='requirement_coverage'").fetchone()[0]

    args = ["reevaluate", "--experiment-dir", str(tmp_path), "--force", "--keep-passing"]
    _persist_requirement_coverage(db, {"language": "go", "model": "sonnet"}, 1, 1.0)
    assert CliRunner().invoke(cli, args).exit_code == 0
    assert cov() == 1.0  # settled pass left alone

    _persist_requirement_coverage(db, {"language": "go", "model": "sonnet"}, 1, 0.5)
    assert CliRunner().invoke(cli, args).exit_code == 0
    assert cov() == 0.92  # a non-pass is still refreshed


def test_csharp_without_test_framework_is_not_recoverable(tmp_path: Path):
    """#74: a hand-rolled `--test` runner has no framework for `dotnet test` to
    discover, so diagnose must not promise a rescore recovery for it."""
    from retort.commands.scoring import _csharp_has_test_framework

    (tmp_path / "App.csproj").write_text(
        '<Project><Target Name="T" BeforeTargets="VSTest"><Exec Command="dotnet run -- --test"/>'
        "</Target></Project>")
    (tmp_path / "obj").mkdir()
    (tmp_path / "obj" / "stale.csproj").write_text('<PackageReference Include="xunit" />')
    assert _csharp_has_test_framework(tmp_path) is False

    (tmp_path / "tests").mkdir()
    (tmp_path / "tests" / "App.Tests.csproj").write_text(
        '<Project><ItemGroup><PackageReference Include="xunit" Version="2.9.0" />'
        "</ItemGroup></Project>")
    assert _csharp_has_test_framework(tmp_path) is True


def test_every_command_is_registered_and_imports():
    """Refactor guard: invoke --help on every command and subcommand. If the
    cli.py -> commands/ split ever fails to import or register one, its --help
    exits non-zero here. Cheap, comprehensive wiring check across the whole CLI."""
    import click as _click
    runner = CliRunner()

    def walk(cmd, path):
        # a group: recurse into its subcommands
        if isinstance(cmd, _click.Group):
            # the group itself responds to --help
            res = runner.invoke(cli, path + ["--help"])
            assert res.exit_code == 0, f"{' '.join(path) or 'retort'} --help failed:\n{res.output}"
            for name, sub in cmd.commands.items():
                walk(sub, path + [name])
        else:
            res = runner.invoke(cli, path + ["--help"])
            assert res.exit_code == 0, f"{' '.join(path)} --help failed:\n{res.output}"

    walk(cli, [])
    # sanity: we actually walked a non-trivial number of commands
    assert len(cli.commands) >= 10


class TestRunExecutionPath:
    """Cover the `run` command's execute -> score -> gate -> persist -> archive
    loop (the core that stays in cli.py). The runner/scorer/spec-gate are mocked
    so no agent or judge runs; the assertions are on the observable DB + archive."""

    def _ws(self, tmp_path: Path, evaluation: bool = False) -> Path:
        cfg = tmp_path / "workspace.yaml"
        cfg.write_text(
            "experiment:\n  name: test\n  visibility: private\n"
            "factors:\n  language:\n    levels: [python, go]\n"
            "  model:\n    levels: [opus, sonnet]\n"
            "responses:\n  - code_quality\n  - test_coverage\n"
            "tasks:\n  - source: bundled://rest-api-crud\n"
            "playpen:\n  runner: local\n  replicates: 1\n"
            + ("evaluation:\n  enabled: true\n  model: claude-haiku-4-5\n" if evaluation else ""))
        return cfg

    def _design1(self, tmp_path: Path) -> Path:
        """A one-row design so exactly one cell runs."""
        import pandas as pd
        path = tmp_path / "design.csv"
        pd.DataFrame([{"language": "python", "model": "opus"}]).to_csv(path, index_label="run")
        return path

    def _patch(self, monkeypatch, tmp_path, scores, *, spec=(True, 1.0), exit_code=0):
        from retort.playpen.runner import RunArtifacts, TaskSpec
        pp = tmp_path / "pp"
        (pp / "src").mkdir(parents=True, exist_ok=True)
        (pp / "src" / "app.py").write_text("x = 1\n")
        monkeypatch.setattr("retort.playpen.local_runner.LocalRunner.provision", lambda *a, **k: "env-1")
        monkeypatch.setattr("retort.playpen.local_runner.LocalRunner.execute",
            lambda *a, **k: RunArtifacts(output_dir=pp, exit_code=exit_code, duration_seconds=0.1,
                                         token_count=100, metadata={"total_cost_usd": "0.02"}))
        monkeypatch.setattr("retort.playpen.local_runner.LocalRunner.teardown", lambda *a, **k: None)
        monkeypatch.setattr("retort.scoring.collector.ScoreCollector.collect", lambda *a, **k: scores)
        monkeypatch.setattr("retort.playpen.task_loader.load_task",
            lambda source: TaskSpec(name="t", description="d", prompt="Do it."))
        monkeypatch.setattr("retort.cli._spec_conformance_passes", lambda *a, **k: spec)
        # `retort run` now preflights the JUDGE — one trivial `claude -p` — so a
        # dead judge costs nothing instead of a whole grid recorded with
        # requirement_coverage NULL. These tests exercise the gate path, not the
        # judge, and their temp workspace has no evaluate-run skill, so stub it.
        monkeypatch.setattr("retort.cli._eval_tooling_preflight",
                            lambda *a, **k: (True, "stubbed for test"))

    @staticmethod
    def _sv(**metrics):
        from retort.scoring.collector import ScoreResult, ScoreVector
        return ScoreVector(scores=[ScoreResult(metric_name=k, value=v) for k, v in metrics.items()])

    def _db_rows(self, tmp_path: Path):
        con = sqlite3.connect(tmp_path / "retort.db")
        status = con.execute("SELECT status FROM experiment_runs").fetchone()
        vals = dict(con.execute(
            "SELECT metric_name, value FROM run_results r "
            "JOIN experiment_runs e ON r.run_id = e.id").fetchall())
        con.close()
        return (status[0] if status else None), vals

    def test_successful_run_persists_completed_scores_and_archives(self, tmp_path, monkeypatch):
        cfg = self._ws(tmp_path, evaluation=True)
        self._patch(monkeypatch, tmp_path,
                    self._sv(code_quality=0.9, test_coverage=1.0), spec=(True, 1.0))
        result = CliRunner().invoke(cli, ["run", "--phase", "screening", "--config", str(cfg),
                                          "--design", str(self._design1(tmp_path))])
        assert result.exit_code == 0, result.output
        status, vals = self._db_rows(tmp_path)
        assert status == "completed"
        assert vals["code_quality"] == 0.9
        assert vals["requirement_coverage"] == 1.0            # spec gate verdict persisted
        # archive of the run's code was written under runs/
        runs = tmp_path / "runs"
        assert runs.exists() and any(runs.rglob("app.py"))

    def test_gate_marks_failed_when_tests_did_not_run(self, tmp_path, monkeypatch):
        cfg = self._ws(tmp_path, evaluation=False)
        self._patch(monkeypatch, tmp_path, self._sv(test_coverage=0.0, code_quality=0.0))
        result = CliRunner().invoke(
            cli, ["run", "--phase", "screening", "--config", str(cfg),
                  "--design", str(self._design1(tmp_path)), "--no-second-chance"])
        assert result.exit_code == 0, result.output
        status, _ = self._db_rows(tmp_path)
        assert status == "failed"            # conformance gate: tests_did_not_run -> failed

    def test_wrong_answers_are_recorded_failed_in_the_db(self, tmp_path, monkeypatch):
        """factual_accuracy<1.0 must reach the DB status, not just the console.

        The regression this pins: `factual_failed` drove `run_ok` — the console
        verdict and the rep<N>-failed archive name — but was left out of the
        `conformance_failed` argument that sets the stored status. A run that
        answered the 2019 Série A table wrongly printed "— FAIL", archived as
        `rep1-failed`, and was recorded as **completed**. The monitor and every
        downstream query read the DB, so the gate fired everywhere except the
        one place that counts.
        """
        cfg = self._ws(tmp_path, evaluation=False)
        self._patch(monkeypatch, tmp_path,
                    self._sv(test_coverage=1.0, code_quality=1.0, factual_accuracy=0.0))
        result = CliRunner().invoke(
            cli, ["run", "--phase", "screening", "--config", str(cfg),
                  "--design", str(self._design1(tmp_path)), "--no-second-chance"])
        assert result.exit_code == 0, result.output
        status, _ = self._db_rows(tmp_path)
        assert status == "failed"

    def test_correct_answers_are_still_recorded_completed(self, tmp_path, monkeypatch):
        cfg = self._ws(tmp_path, evaluation=False)
        self._patch(monkeypatch, tmp_path,
                    self._sv(test_coverage=1.0, code_quality=1.0, factual_accuracy=1.0))
        result = CliRunner().invoke(
            cli, ["run", "--phase", "screening", "--config", str(cfg),
                  "--design", str(self._design1(tmp_path)), "--no-second-chance"])
        assert result.exit_code == 0, result.output
        status, _ = self._db_rows(tmp_path)
        assert status == "completed"

    def test_a_task_without_golden_answers_is_not_gated(self, tmp_path, monkeypatch):
        """No factual_accuracy recorded at all must not fail the run."""
        cfg = self._ws(tmp_path, evaluation=False)
        self._patch(monkeypatch, tmp_path, self._sv(test_coverage=1.0, code_quality=1.0))
        result = CliRunner().invoke(
            cli, ["run", "--phase", "screening", "--config", str(cfg),
                  "--design", str(self._design1(tmp_path)), "--no-second-chance"])
        assert result.exit_code == 0, result.output
        status, _ = self._db_rows(tmp_path)
        assert status == "completed"

    def test_agent_crash_is_recorded_crashed(self, tmp_path, monkeypatch):
        cfg = self._ws(tmp_path, evaluation=False)
        self._patch(monkeypatch, tmp_path, self._sv(test_coverage=1.0), exit_code=1)
        result = CliRunner().invoke(cli, ["run", "--phase", "screening", "--config", str(cfg),
                                          "--design", str(self._design1(tmp_path))])
        assert result.exit_code == 0, result.output
        status, _ = self._db_rows(tmp_path)
        assert status == "crashed"           # agent did not succeed -> crashed (retried on --resume)


def test_is_rep_dir_excludes_siblings():
    """Regression (issue #44): evaluate/reevaluate/rescore must select ONLY exact
    rep<N> dirs, never sibling dirs that merely start with 'rep' — else a preserved
    dead attempt gets judged and races its score onto the real replicate's row."""
    from retort.run.persist import _is_rep_dir
    assert _is_rep_dir("rep1") and _is_rep_dir("rep12")
    for bad in ("rep3-failed", "rep3-failed-attempt1", "rep2-old", "rep1.bak", "reports", "rep"):
        assert not _is_rep_dir(bad), bad


def test_archive_replace_existing_preserves_prior_as_failed(tmp_path: Path):
    """Regression (issue #42): a retry/second-try must archive the workspace whose
    scores are persisted, preserving the prior attempt as rep<N>-failed — not keep
    the stale prior archive under rep<N>."""
    from retort.run.workspace import _archive_run_workspace
    from retort.playpen.runner import RunArtifacts

    runs = tmp_path / "runs"
    cfg = {"language": "python", "model": "opus"}

    def _art(d, code):
        d.mkdir(parents=True, exist_ok=True)
        return RunArtifacts(output_dir=d, exit_code=code, duration_seconds=1.0)

    # attempt 1: agent succeeded but gate-failed -> archived to rep1 (no -failed suffix)
    a1 = tmp_path / "a1" / "src"
    a1.mkdir(parents=True); (a1 / "v1.py").write_text("attempt1")
    d1 = _archive_run_workspace(runs, cfg, 1, _art(tmp_path / "a1", 0))
    assert d1.name == "rep1" and (d1 / "src" / "v1.py").exists()

    # retry with replace_existing -> rep1 holds attempt 2; attempt 1 preserved as rep1-failed
    a2 = tmp_path / "a2" / "src"
    a2.mkdir(parents=True); (a2 / "v2.py").write_text("attempt2")
    d2 = _archive_run_workspace(runs, cfg, 1, _art(tmp_path / "a2", 0), replace_existing=True)
    assert d2.name == "rep1"
    assert (d2 / "src" / "v2.py").exists() and not (d2 / "src" / "v1.py").exists()
    assert (runs / "language=python_model=opus" / "rep1-failed" / "src" / "v1.py").exists()

    # without replace_existing -> idempotent (does not overwrite)
    a3 = tmp_path / "a3" / "src"
    a3.mkdir(parents=True); (a3 / "v3.py").write_text("attempt3")
    d3 = _archive_run_workspace(runs, cfg, 1, _art(tmp_path / "a3", 0))
    assert not (d3 / "src" / "v3.py").exists()


def test_live_context_tokens_imports_turn_context(tmp_path):
    """Regression: `_live_context_tokens` referenced `_turn_context` without
    importing it (lost in the cli.py split). The path was dormant until the run-
    process detection was fixed to match by cwd, then `retort monitor` on an
    in-flight cloud cell crashed with NameError. Feed a claude stream-json
    assistant usage line and assert it computes context (prompt + both caches)."""
    from retort.run.liveness import _live_context_tokens
    (tmp_path / "_agent_stdout.log").write_text(
        '{"type":"assistant","message":{"usage":{"input_tokens":100,'
        '"cache_read_input_tokens":2000,"cache_creation_input_tokens":400,'
        '"output_tokens":50}}}\n'
    )
    latest, peak = _live_context_tokens(tmp_path, None, None)
    # context = 100 + 2000 + 400 (output excluded); no NameError.
    assert latest == 2500 and peak == 2500


def test_retort_run_pids_matches_by_cwd(tmp_path, monkeypatch):
    """Regression: a `retort run` launched from INSIDE the experiment dir names
    the experiment nowhere in argv, so the old argv-only pgrep found nothing —
    `--watch` exited immediately and the running cell was hidden. Match by the
    process cwd instead."""
    from retort.run.liveness import _retort_run_pids_for

    exp_dir = tmp_path / "experiment-99-demo" / "bookshop"
    exp_dir.mkdir(parents=True)
    db = exp_dir / "retort.db"
    db.write_text("")  # only .parent is used

    # A run whose argv is fully relative (no slug / dir-name), cwd == exp_dir.
    cmd = "/x/.venv/bin/retort run --phase screening --config workspace.yaml --design design.csv"

    def fake_run(args, **kwargs):
        import subprocess
        if args[0] == "pgrep":
            out = "4242\n"
        elif args[0] == "ps":
            out = cmd + "\n"
        elif args[0] == "lsof":
            out = f"p4242\nn{exp_dir.resolve()}\n"  # -Fn: cwd line starts with 'n'
        else:
            out = ""
        return subprocess.CompletedProcess(args, 0, out, "")

    monkeypatch.setattr("subprocess.run", fake_run)
    assert _retort_run_pids_for(db) == ["4242"]

    # A different experiment's run (cwd elsewhere, no slug in argv) must NOT match.
    other = tmp_path / "elsewhere"
    other.mkdir()

    def fake_run_other(args, **kwargs):
        import subprocess
        out = ""
        if args[0] == "pgrep":
            out = "4242\n"
        elif args[0] == "ps":
            out = cmd + "\n"
        elif args[0] == "lsof":
            out = f"p4242\nn{other.resolve()}\n"
        return subprocess.CompletedProcess(args, 0, out, "")

    monkeypatch.setattr("subprocess.run", fake_run_other)
    assert _retort_run_pids_for(db) == []


def test_repair_prior_run_finds_model_slash_nested_archive(tmp_path):
    """Regression: --repair-from located `runs/*language=X*/repN`, but a model id
    with a slash (mlxlocal/mlx-community--…) nests the rep dir one level deeper,
    so the lookup found no code and silently returned None → the repair run would
    seed nothing (a silent null). Recurse to find the nested archive."""
    import json as _json
    import sqlite3
    from retort.run.workspace import _repair_prior_run

    exp = tmp_path / "experiment-x" / "bookshop"
    runs = exp / "runs"
    # the slash-nested layout the local 80B produces
    cell = (runs / "agent=hermes-local_language=rust_model=mlxlocal"
                 / "mlx-community--Qwen3-Coder-Next-4bit_prompt=neutral_stack=m80")
    rep = cell / "rep2"
    (rep / "src").mkdir(parents=True)
    (rep / "Cargo.toml").write_text("[package]\nname='x'\n")
    (rep / "src" / "main.rs").write_text("fn main() {}\n")

    db = sqlite3.connect(exp / "retort.db")
    db.execute("CREATE TABLE experiment_runs (id INTEGER PRIMARY KEY, status TEXT, "
               "replicate INT, run_config_json TEXT)")
    db.execute("CREATE TABLE run_results (run_id INT, metric_name TEXT, value REAL)")
    db.execute("INSERT INTO experiment_runs VALUES (1,'completed',2,?)",
               (_json.dumps({"language": "rust"}),))
    db.execute("INSERT INTO run_results VALUES (1,'requirement_coverage',0.9167)")
    db.commit(); db.close()

    pr = _repair_prior_run(str(exp), "rust", 2)
    assert pr is not None, "nested archive not found"
    assert pr["dir"].name == "rep2" and abs(pr["req_cov"] - 0.9167) < 1e-6
    # a rep that already passed (req_cov 1.0) is not repairable
    assert _repair_prior_run(str(exp), "rust", 9) is None  # no such rep


def test_conformance_seams_must_be_patched_on_evaluate_not_cli(monkeypatch, tmp_path):
    """A stub on a CALLER's binding does not reach _spec_conformance_passes.

    The gate calls _run_auto_evaluation and _read_requirement_coverage by bare
    name inside retort.run.evaluate. Commands import their own binding
    (``from retort.run.evaluate import _run_auto_evaluation``), so patching
    that copy — on retort.commands.scoring or retort.cli — never reaches the
    gate. That mistake once let a unit suite make billed judge calls. This pins
    the working seam.
    """
    import retort.commands.scoring as scoring
    import retort.run.evaluate as evaluate

    seen = {"evaluate": 0, "scoring": 0}
    monkeypatch.setattr(evaluate, "_read_requirement_coverage", lambda run_dir: 1.0)
    monkeypatch.setattr(evaluate, "_run_auto_evaluation",
                        lambda *a, **k: seen.__setitem__("evaluate", seen["evaluate"] + 1))
    monkeypatch.setattr(scoring, "_run_auto_evaluation",
                        lambda *a, **k: seen.__setitem__("scoring", seen["scoring"] + 1))

    passed, cov = evaluate._spec_conformance_passes(tmp_path, object(), "public")
    assert passed is True and cov == 1.0
    assert seen["scoring"] == 0, "the gate must not read a command module's binding"
    assert seen["evaluate"] == 1


def test_command_seams_must_be_patched_on_the_command_module(monkeypatch, tmp_path):
    """The counterpart: a stub on the DEFINING module does not reach a command.

    ``retort evaluate`` looks ``_run_auto_evaluation`` up in
    retort.commands.scoring (its own import binding), so a test stubbing the
    command must patch it there. Patching retort.run.evaluate leaves the
    command calling the real judge.
    """
    import retort.commands.scoring as scoring
    import retort.run.evaluate as evaluate

    sentinel = object()
    monkeypatch.setattr(evaluate, "_run_auto_evaluation", sentinel)
    assert scoring._run_auto_evaluation is not sentinel


class TestRunnerSelectionFailsClosed:
    """`retort run` must never simulate a cell through a default, a typo, or
    the reserved `cloud` name. Before this, every name that matched nothing
    fell through to DockerRunner, whose no-docker path INVENTED results."""

    def _ws(self, tmp_path: Path, playpen: str) -> Path:
        cfg = tmp_path / "workspace.yaml"
        cfg.write_text(
            "experiment:\n  name: test\n  visibility: private\n"
            "factors:\n  language:\n    levels: [python, go]\n"
            "  model:\n    levels: [opus, sonnet]\n"
            "responses:\n  - code_quality\n"
            "tasks:\n  - source: bundled://rest-api-crud\n"
            "playpen:\n" + playpen + "  replicates: 1\n"
            "evaluation:\n  enabled: false\n")
        return cfg

    def _design(self, tmp_path: Path) -> Path:
        import pandas as pd
        path = tmp_path / "design.csv"
        pd.DataFrame([{"language": "python", "model": "opus"}]).to_csv(
            path, index_label="run")
        return path

    def _stub(self, monkeypatch):
        from retort.playpen.runner import TaskSpec
        monkeypatch.setattr(
            "retort.playpen.task_loader.load_task",
            lambda source: TaskSpec(name="t", description="d", prompt="Do it."))

    def _run(self, cfg: Path, design: Path):
        return CliRunner().invoke(cli, ["run", "--phase", "screening",
                                        "--config", str(cfg), "--design", str(design)])

    @staticmethod
    def _no_cell_ran(tmp_path: Path) -> bool:
        # `runs/` itself is created during setup; a cell leaves a rep* dir.
        return not list((tmp_path / "runs").rglob("rep*"))

    def test_cloud_name_is_refused(self, tmp_path, monkeypatch):
        self._stub(monkeypatch)
        res = self._run(self._ws(tmp_path, "  runner: cloud\n"), self._design(tmp_path))
        assert res.exit_code != 0
        assert "no implementation" in res.output and "cloud" in res.output
        assert self._no_cell_ran(tmp_path)

    def test_docker_without_binary_is_refused(self, tmp_path, monkeypatch):
        self._stub(monkeypatch)
        monkeypatch.setattr("retort.cli.shutil.which", lambda name: None)
        res = self._run(self._ws(tmp_path, "  runner: docker\n"), self._design(tmp_path))
        assert res.exit_code != 0
        assert "not on PATH" in res.output
        assert self._no_cell_ran(tmp_path)

    def test_schema_and_init_default_to_local(self, tmp_path):
        from retort.config.loader import load_workspace
        from retort.config.schema import PlaypenConfig
        assert PlaypenConfig().runner.value == "local"
        res = CliRunner().invoke(cli, ["init", str(tmp_path / "fresh")])
        assert res.exit_code == 0, res.output
        cfg = load_workspace(tmp_path / "fresh" / "workspace.yaml")
        assert cfg.playpen.runner.value == "local"

def test_failed_rerun_replaces_the_failed_archive_and_keeps_the_earlier_one(tmp_path):
    """#55: a cell that fails again on --resume archives the NEW attempt at rep<N>-failed
    (the one whose scores the DB records) and keeps the earlier failure as .prev1."""
    from retort.run.workspace import _archive_run_workspace
    from retort.playpen.runner import RunArtifacts
    runs = tmp_path / "runs"; cfg = {"language": "python"}
    def attempt(name, marker):
        d = tmp_path / name; d.mkdir(); (d / "out.txt").write_text(marker)
        return RunArtifacts(output_dir=d, stdout="", stderr="", exit_code=1, duration_seconds=1.0)
    first = _archive_run_workspace(runs, cfg, 1, attempt("a1", "first"), visibility="private")
    second = _archive_run_workspace(runs, cfg, 1, attempt("a2", "second"), visibility="private")
    assert second == first and (second / "out.txt").read_text() == "second"
    assert (second.parent / "rep1-failed.prev1" / "out.txt").read_text() == "first"


def test_analyze_runs_anova_on_csv(tmp_path: Path):
    """`retort analyze` reaches the ANOVA and residual code.

    It used to call helpers missing from ``retort.cli`` and crash.
    """
    import itertools
    import random

    rng = random.Random(0)
    rows = ["mode,model,tokens"]
    cells = itertools.product(["a", "b"], ["x", "y"], range(4))
    for mode, model, _rep in cells:
        base = 1000 * (2 if mode == "b" else 1) * (3 if model == "y" else 1)
        rows.append(f"{mode},{model},{base * rng.uniform(0.9, 1.1):.1f}")
    data = tmp_path / "data.csv"
    data.write_text("\n".join(rows) + "\n")

    result = CliRunner().invoke(
        cli,
        [
            "analyze", "--data", str(data), "-r", "tokens",
            "-f", "mode", "-f", "model", "--residuals",
        ],
    )
    assert result.exit_code == 0, result.output
    assert "Response: tokens" in result.output
    assert "Significant" in result.output


@pytest.mark.parametrize("module", [
    "_group", "analysis", "metaharness", "monitoring", "rebuild",
    "reporting", "scoring", "utility", "workspace",
])
def test_command_module_imports_on_its_own(module):
    """Each command module imports cleanly in a fresh interpreter.

    commands/ used to reach helpers through ``retort.cli`` re-exports, which
    made ``import retort.commands.scoring`` alone a circular ImportError and let
    a lint sweep silently prune names a command still used. They now import
    from the defining module and take their group from commands._group, so a
    missing name fails right here, at import.
    """
    import subprocess

    res = subprocess.run(
        [sys.executable, "-c", f"import retort.commands.{module}"],
        capture_output=True, text=True,
    )
    assert res.returncode == 0, res.stderr
