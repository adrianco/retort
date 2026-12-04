"""metaharness as the routing agent: trained on optimal.json, decided by the real router."""
from __future__ import annotations

import csv
import json
import shutil

import pytest

from retort import metaharness_router as mr

SPEC = {
    "k": 1, "quality_bar": 1.0,
    "agents": [{"prefix": "claude-", "agent": "claude-code"},
               {"prefix": "gpt-", "agent": "codex"},
               {"prefix": "mlxlocal/", "agent": "hermes-local"}],
    "local_presets": {"mlxlocal/m80": "m80"},
}

LOCAL = {"stack": "Local 80B", "models": ["mlxlocal/m80"], "effort": "default",
         "cost": 0.0, "pass": 1.0, "n": 3}


def _cloud(stack, model, effort, cost, n=3):
    return {"stack": stack, "models": [model], "effort": effort, "cost": cost, "pass": 1.0, "n": n}


FEED = {
    "generated_at": "2026-12-04T00:00:00Z", "master_db_runs": 10,
    "routes": {"rest-api-crud": {
        "python": {"local": LOCAL, "cloud": _cloud("Cheap", "claude-cheap", "low", 0.01)},
        "go": {"local": None, "cloud": _cloud("Cheap", "claude-cheap", "low", 0.03)},
        "rust": {"local": None, "cloud": _cloud("Dear", "gpt-dear", "high", 0.50, n=1)},
        "cobol": None,                       # nothing measured clears the bar
    }},
}


def _feed(tmp_path):
    p = tmp_path / "optimal.json"
    p.write_text(json.dumps(FEED))
    return mr.load_feed(p)


def test_candidates_are_the_stack_effort_pairs_optimal_json_routes_to(tmp_path):
    cands = mr.candidates(_feed(tmp_path), "rest-api-crud")
    assert sorted(cands) == ["Cheap@low", "Dear@high", "Local 80B@default"]
    assert cands["Local 80B@default"].kind == "local"


def test_examples_and_costs_come_from_the_feed_only(tmp_path):
    langs = ["go", "python", "rust"]
    problem, _, _ = mr.training_problem(_feed(tmp_path), "rest-api-crud", langs, SPEC)
    by_id = {c["id"]: c for c in problem["candidates"]}
    # quality = the cell's pass where the candidate IS the route, else an explicit 0
    # (not listed = not shown to qualify; never borrowed from a neighbouring language)
    assert [e["quality"] for e in by_id["Local 80B@default"]["examples"]] == [0.0, 1.0, 0.0]
    assert [e["quality"] for e in by_id["Dear@high"]["examples"]] == [0.0, 0.0, 1.0]
    # cost = mean of the candidate's routed-cell costs
    assert by_id["Cheap@low"]["costPerMTok"] == pytest.approx(0.02)
    assert by_id["Local 80B@default"]["costPerMTok"] == 0.0


def test_receipt_records_which_optimal_json_it_was_trained_on(tmp_path):
    feed = _feed(tmp_path)
    assert feed["_source"]["generated_at"] == "2026-12-04T00:00:00Z"
    assert len(feed["_source"]["sha256"]) == 64


def test_feed_without_routes_is_refused(tmp_path):
    p = tmp_path / "optimal.json"
    p.write_text("{}")
    with pytest.raises(mr.RoutingError, match="routing-json"):
        mr.load_feed(p)


def test_local_model_without_a_preset_is_refused():
    c = mr.Candidate("x@default", "X", "local", ("mlxlocal/unknown",), "default")
    with pytest.raises(mr.RoutingError, match="local_presets"):
        mr.execution(c, SPEC)


needs_node = pytest.mark.skipif(
    shutil.which("node") is None
    or not (mr.BRIDGE.parent / "node_modules" / "@metaharness" / "router").exists(),
    reason="node or @metaharness/router not installed (npm ci in scripts/metaharness-router)")


@needs_node
def test_real_router_prefers_local_then_cheapest_cloud(tmp_path):
    receipt = mr.route(_feed(tmp_path), "rest-api-crud", ["go", "python", "rust"], SPEC)
    assert receipt["router"]["package"] == "@metaharness/router"
    picks = {c["language"]: c["candidate"] for c in receipt["cells"]}
    assert picks == {"go": "Cheap@low", "python": "Local 80B@default", "rust": "Dear@high"}
    assert all(c["met_bar"] for c in receipt["cells"])
    assert receipt["differs_from_feed"] == []

    mr.write_design(receipt, tmp_path / "design.csv")
    rows = list(csv.DictReader((tmp_path / "design.csv").open()))
    assert [(r["language"], r["agent"], r["model"], r["effort"], r["stack"]) for r in rows] == [
        ("go", "claude-code", "claude-cheap", "low", "none"),
        ("python", "hermes-local", "mlxlocal/m80", "default", "m80"),
        ("rust", "codex", "gpt-dear", "high", "none"),
    ]


@needs_node
def test_language_with_no_qualifying_route_is_flagged_not_hidden(tmp_path):
    receipt = mr.route(_feed(tmp_path), "rest-api-crud", ["cobol", "go"], SPEC)
    cobol = receipt["cells"][0]
    assert cobol["language"] == "cobol" and cobol["met_bar"] is False


def test_configured_routing_agent_loads():
    spec = mr.load_spec()
    assert spec["agents"] and "mlxlocal/mlx-community--Qwen3-Coder-Next-4bit" in spec["local_presets"]


def test_benchmark_cost_table_prices_fixed_and_routed_stacks_separately():
    import sqlite3

    from retort.reporting import metaharness_cost as mc

    conn = sqlite3.connect(":memory:")
    conn.execute("CREATE TABLE runs (experiment TEXT, task TEXT, language TEXT, model TEXT, "
                 "effort TEXT, prompt TEXT, requirement_coverage REAL, cost_usd REAL, "
                 "duration_seconds REAL)")
    rows = [("e1", "rest-api-crud", lang, "dear", "low", "neutral", 1.0, 1.0, 60.0)
            for lang in ("go", "python")]
    rows += [("e2", "rest-api-crud", "go", "mlxlocal/x", None, "neutral", 0.0, 0.0, 600.0),
             ("e2", "rest-api-crud", "python", "mlxlocal/x", None, "neutral", 1.0, 0.0, 600.0)]
    # the routed experiment: a $0 local python cell + a cheap cloud go cell
    rows += [("adrianco/experiment-99-metaharness-router-x", "rest-api-crud", "python",
              "mlxlocal/x", None, "neutral", 1.0, 0.0, 300.0),
             ("adrianco/experiment-99-metaharness-router-x", "rest-api-crud", "go",
              "dear", "low", "neutral", 1.0, 0.25, 60.0)]
    conn.executemany("INSERT INTO runs VALUES (?,?,?,?,?,?,?,?,?)", rows)
    table = mc.metaharness_cost_table(conn)
    assert "| dear @ low | 2/2 | 1.00 | $2.00 |" in table           # routed go run NOT counted
    assert "mlxlocal/x @ default" not in table                      # local is not a fixed row
    assert "| **metaharness-routed (measured)** | 2/2 | 1.00 | $0.25 |" in table
