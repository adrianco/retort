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
    return p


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
    or not (mr.PACKAGE / "node_modules" / "@metaharness" / "router").exists(),
    reason="node or retort-route deps not installed (npm ci in packages/retort-route)")


@needs_node
def test_real_router_prefers_local_then_cheapest_cloud(tmp_path):
    receipt = mr.route(_feed(tmp_path), "rest-api-crud", ["go", "python", "rust"], SPEC)
    assert receipt["router"]["package"] == "@metaharness/router"
    assert receipt["trained_on"]["generated_at"] == "2026-12-04T00:00:00Z"
    assert len(receipt["trained_on"]["sha256"]) == 64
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
    # (cobol has no candidates of its own: the fallback pick is arbitrary but flagged)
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
    # an evidence screen under a metaharness experiment is NOT a routed benchmark row (exp-105a)
    rows += [("adrianco/experiment-105-metaharness-hard-mtp-brazil-mtp-screen", "rest-api-crud",
              "python", "mlxlocal/x", None, "neutral", 1.0, 0.0, 300.0)]
    conn.executemany("INSERT INTO runs VALUES (?,?,?,?,?,?,?,?,?)", rows)
    table = mc.metaharness_cost_table(conn)
    assert "exp-105" not in table
    assert "| dear @ low | 2/2 | 1.00 | $2.00 |" in table           # routed go run NOT counted
    assert "mlxlocal/x @ default" not in table                      # local is not a fixed row
    assert "| **metaharness-routed, exp-99** | 2/2 | 1.00 | $0.25 |" in table


def test_feed_args_explicit_config_or_discovery():
    # explicit wins; relative paths resolve against the repo; 'published' and URLs pass through
    assert mr._feed_args(["optimal.json", "published"], {}) == [
        "--feed", str(mr.REPO / "optimal.json"), "--feed", "published"]
    assert mr._feed_args(None, {"feed": "https://x/optimal.json"}) == ["--feed", "https://x/optimal.json"]
    # nothing configured -> no flag: the package discovers (local optimal.json first)
    assert mr._feed_args(None, {}) == []


def test_exclusion_table_prices_every_stack_over_the_same_languages():
    import sqlite3

    from retort.reporting import metaharness_cost as mc

    conn = sqlite3.connect(":memory:")
    conn.execute("CREATE TABLE runs (experiment TEXT, task TEXT, language TEXT, model TEXT, "
                 "effort TEXT, prompt TEXT, requirement_coverage REAL, cost_usd REAL, "
                 "duration_seconds REAL)")
    rows = [("e1", "rest-api-crud", lang, "cheap", "low", "neutral", 1.0, 0.01, 60.0)
            for lang in ("go", "python", "csharp")]
    rows += [("adrianco/experiment-99-metaharness-router-x", "rest-api-crud", lang, m, "low",
              "neutral", 1.0, cost, 60.0)
             for lang, m, cost in (("go", "cheap", 0.01), ("python", "mlxlocal/x", 0.0),
                                   ("csharp", "dear", 0.50))]
    conn.executemany("INSERT INTO runs VALUES (?,?,?,?,?,?,?,?,?)", rows)
    table = mc.metaharness_cost_table(conn)
    full, without = table.split("without csharp")
    assert "| **metaharness-routed, exp-99** | 3/3 | 1.00 | $0.51 |" in full
    assert "| **metaharness-routed, exp-99** | 2/2 | 1.00 | $0.01 |" in without
    assert "| cheap @ low | 2/2 | 1.00 | $0.02 |" in without
    assert "****" not in table


def test_evidence_and_time_filters_reach_the_package(monkeypatch, tmp_path):
    captured = {}
    # Stand in for `npm ci` so this runs on a clean checkout, not just a dev box.
    (tmp_path / "node_modules" / "@metaharness" / "router").mkdir(parents=True)
    monkeypatch.setattr(mr, "PACKAGE", tmp_path)

    class P:
        returncode = 0
        stdout = '{"routes": [], "router": {"k": 1, "qualityBar": 1.0}, "trained_on": {"source": "x"}}'
        stderr = ""

    monkeypatch.setattr(mr.subprocess, "run", lambda cmd, **kw: captured.setdefault("cmd", cmd) and P())
    monkeypatch.setattr(mr.shutil, "which", lambda n: "/node")
    mr.call_package([], "rest-api-crud", None, {"min_n": 2, "max_minutes": 60})
    cmd = captured["cmd"]
    assert cmd[cmd.index("--min-n") + 1] == "2" and cmd[cmd.index("--max-minutes") + 1] == "60.0"
