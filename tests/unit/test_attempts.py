"""A self-repair run's recorded spend is BOTH attempts, not just the repair.

exp-106 recorded Opus 5.5's plausibility run as $0.76 / 218 s / 18 turns -- the repair
attempt alone. The run actually cost $6.90 / 26.8 min / 92 turns: attempt 1 ($6.14,
74 turns) was recorded nowhere but its archived agent log.
"""
from __future__ import annotations

import inspect
import json
from pathlib import Path

import pytest

from retort.playpen.runner import RunArtifacts
from retort.run.attempts import attempt1_metrics, combine_attempts

A1 = RunArtifacts(exit_code=0, duration_seconds=1390.0, token_count=600_000,
                  metadata={"total_cost_usd": "6.1377634", "num_turns": "74",
                            "max_context_tokens": "120000", "cost_basis": "list",
                            "kill_reason": "", "model": "claude-opus-5-5"})
A2 = RunArtifacts(output_dir=Path("/a2"), exit_code=0, duration_seconds=218.0,
                  token_count=97_820,
                  metadata={"total_cost_usd": "0.7588432", "num_turns": "18",
                            "max_context_tokens": "57696", "cost_basis": "list",
                            "model": "claude-opus-5-5"})


def test_spend_is_summed_and_attempt1_kept():
    r = combine_attempts(A1, A2)
    assert r.duration_seconds == pytest.approx(1608.0)
    assert r.token_count == 697_820
    assert float(r.metadata["total_cost_usd"]) == pytest.approx(6.8966066)
    assert r.metadata["num_turns"] == "92"
    assert r.metadata["max_context_tokens"] == "120000"      # a peak is a max, not a sum
    assert r.output_dir == Path("/a2") and r.exit_code == 0  # the outcome is attempt 2's
    assert dict(attempt1_metrics(r.metadata)) == {
        "_attempt1_cost_usd": pytest.approx(6.1377634),
        "_attempt1_duration_seconds": 1390.0,
        "_attempt1_tokens": 600_000.0,
        "_attempt1_turns": 74.0,
    }
    assert A2.metadata["total_cost_usd"] == "0.7588432"      # inputs not mutated


def test_codex_steps_and_openrouter_ids_combine():
    a1 = RunArtifacts(metadata={"codex_items": "20", "cost_basis": "list-price-per-token",
                                "openrouter_generation_ids": "g1,g2"})
    a2 = RunArtifacts(metadata={"codex_items": "7", "cost_basis": "list-price-per-token",
                                "openrouter_generation_ids": "g3"})
    r = combine_attempts(a1, a2)
    assert r.metadata["codex_items"] == "27"
    assert r.metadata["openrouter_generation_ids"] == "g1,g2,g3"
    assert r.metadata["cost_basis"] == "list-price-per-token"


def test_an_unverified_basis_in_either_attempt_taints_the_total():
    a1 = RunArtifacts(metadata={"total_cost_usd": "1", "cost_basis": "subscription-estimate"})
    a2 = RunArtifacts(metadata={"total_cost_usd": "1", "cost_basis": "list"})
    assert combine_attempts(a1, a2).metadata["cost_basis"] == "subscription-estimate"


def test_missing_attempt1_cost_is_not_invented():
    r = combine_attempts(RunArtifacts(duration_seconds=10.0),
                         RunArtifacts(duration_seconds=5.0, metadata={"total_cost_usd": "0.5"}))
    assert float(r.metadata["total_cost_usd"]) == 0.5
    assert "attempt1_cost_usd" not in r.metadata
    assert r.duration_seconds == 15.0


def test_store_run_result_persists_totals_and_attempt1_share(tmp_path):
    from retort.run.persist import _store_run_result
    from retort.scoring.collector import ScoreVector
    from retort.storage.database import create_tables, get_engine, get_session_factory
    from retort.storage.models import RunResult

    engine = get_engine(tmp_path / "retort.db")
    create_tables(engine)
    session = get_session_factory(engine)()
    _store_run_result(session, {"language": "rust", "model": "claude-opus-5-5"}, "screening",
                      0, 1, combine_attempts(A1, A2), ScoreVector(scores={}),
                      conformance_failed=True, conformance_reason="spec not met",
                      requirement_coverage=0.9429, second_try=True)
    session.commit()
    m = {r.metric_name: r.value for r in session.query(RunResult).all()}
    assert m["_cost_usd"] == pytest.approx(6.8966066)
    assert m["_duration_seconds"] == pytest.approx(1608.0)
    assert m["_turns"] == 92.0 and m["_tokens"] == 697_820.0
    assert m["_attempt1_cost_usd"] == pytest.approx(6.1377634)
    assert m["_attempt1_turns"] == 74.0
    assert m["_second_try"] == 1.0


def test_cli_records_the_combined_attempts_on_a_second_chance():
    # Seam pin: run_experiments must adopt combine_attempts(...), not a2 wholesale.
    from retort import cli
    src = inspect.getsource(cli.run_experiments.callback)   # a click Command
    assert "artifacts, scores = combine_attempts(artifacts, a2), s2" in src
    assert "artifacts, scores = a2, s2" not in src


def test_persist_reexports_verified_cost_bases():
    from retort.run import persist
    assert persist.VERIFIED_COST_BASES == frozenset({"list", "list-price-per-token"})
    assert json.dumps(sorted(persist.VERIFIED_COST_BASES))


def test_store_run_result_persists_hermes_context_telemetry_including_zero(tmp_path):
    """A Hermes run's context telemetry lands as metrics; 0 compactions is a real
    reading (the run never hit its threshold), not a missing one."""
    from retort.run.persist import _store_run_result
    from retort.scoring.collector import ScoreVector
    from retort.storage.database import create_tables, get_engine, get_session_factory
    from retort.storage.models import RunResult

    engine = get_engine(tmp_path / "retort.db")
    create_tables(engine)
    session = get_session_factory(engine)()
    art = RunArtifacts(metadata={
        "max_context_tokens": "74294", "mean_context_tokens": "50005", "compactions": "0",
        "serving_calls": "82", "prefill_seconds": "224.6", "decode_seconds": "1533.4"})
    _store_run_result(session, {"language": "erlang", "model": "llamacpp/m"}, "screening",
                      0, 1, art, ScoreVector(scores={}))
    session.commit()
    m = {r.metric_name: r.value for r in session.query(RunResult).all()}
    assert m["_max_context_tokens"] == 74294.0
    assert m["_mean_context_tokens"] == 50005.0
    assert m["_compactions"] == 0.0
    assert m["_serving_calls"] == 82.0
    assert m["_prefill_seconds"] == 224.6 and m["_decode_seconds"] == 1533.4
