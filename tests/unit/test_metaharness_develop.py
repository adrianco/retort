"""metaharness develop: stage plan, priors from optimal.json, stage verdicts, attempt plumbing."""
from __future__ import annotations

import json
import sqlite3
from pathlib import Path

import pytest
import yaml

from retort import metaharness_develop as md
from retort.run.workspace import _seed_continue_workspace

MODELS = {
    "local": {"agent": "hermes-local", "model": "mlxlocal/coder", "stack": "m80", "efforts": [], "cost": 0},
    "haiku": {"agent": "claude-code", "model": "claude-haiku-5-5", "cost": {"low": 1, "medium": 2}},
}
ROUTING = {"agents": [{"prefix": "claude-", "agent": "claude-code"},
                      {"prefix": "mlxlocal/", "agent": "hermes-local"}]}


def test_requirement_ranges_expand():
    assert md._expand_requirements(["R1-R3", "R34"]) == ["R1", "R2", "R3", "R34"]


def test_ladder_tries_every_effort_before_the_next_model():
    ids = [r["id"] for r in md.ladder_for(MODELS, ["local", "haiku"], ["low", "medium"])]
    assert ids == ["hermes-local:mlxlocal/coder", "claude-code:claude-haiku-5-5@low",
                   "claude-code:claude-haiku-5-5@medium"]


def test_priors_map_optimal_routes_onto_ladder_rungs():
    optimal = {"generated_at": "t", "routes": {"crud": {
        "go": {"local": {"stack": "Coder", "models": ["mlxlocal/coder"], "effort": "default", "pass": 1.0, "n": 3, "cost": 0},
               "cloud": {"stack": "Haiku", "models": ["claude-haiku-5-5"], "effort": "low", "pass": 1.0, "n": 6, "cost": 0.01}},
        "rust": {"cloud": {"stack": "Haiku", "models": ["claude-haiku-5-5"], "effort": "low", "pass": 1.0, "n": 7, "cost": 0.02}},
    }}}
    pri = md.priors_from_optimal(optimal, "crud", MODELS, ROUTING)
    assert [(p["problemKey"], p["rungId"]) for p in pri] == [
        ("crud:go", "hermes-local:mlxlocal/coder"), ("crud:go", "claude-code:claude-haiku-5-5@low"),
        ("crud:rust", "claude-code:claude-haiku-5-5@low")]
    assert all(p["success"] for p in pri)


def _exp(tmp_path: Path) -> Path:
    (tmp_path / "prompts").mkdir()
    for s in ("a", "b"):
        (tmp_path / "prompts" / f"stage-{s}.md").write_text("scope")
    (tmp_path / "workspace.yaml").write_text(yaml.safe_dump({"experiment": {"name": "x"}}))
    (tmp_path / "develop.yaml").write_text(yaml.safe_dump({
        "task": "t", "models": MODELS, "budget_usd": 5,
        "stages": [{"name": "a", "language": "rust", "requirements": ["R1-R2"], "ladder": ["haiku"]},
                   {"name": "b", "language": "lean", "requirements": ["R3"], "continue_from": "a"}],
    }))
    return tmp_path


def test_resolve_builds_stages_with_problem_keys_and_handoff(tmp_path):
    plan = md.resolve(_exp(tmp_path))
    a, b = plan["stages"]
    assert a["problemKey"] == "t:rust" and a["requirements"] == ["R1", "R2"]
    assert [r["id"] for r in a["ladder"]] == ["claude-code:claude-haiku-5-5@low", "claude-code:claude-haiku-5-5@medium"]
    assert b["dependsOn"] == "a" and b["seed"] == "best-failed"
    assert plan["priors"] == [] and plan["budget"] == 5


def test_resolve_refuses_a_stage_without_its_prompt(tmp_path):
    exp = _exp(tmp_path)
    (exp / "prompts" / "stage-b.md").unlink()
    with pytest.raises(md.DevelopError, match="stage-b.md"):
        md.resolve(exp)


def _findings(rep: Path, rows: list[dict]) -> None:
    rep.mkdir(parents=True, exist_ok=True)
    (rep / "findings.jsonl").write_text("\n".join(json.dumps(r) for r in rows) + "\n")


def test_stage_verdict_counts_only_the_stage_requirements(tmp_path):
    rep = tmp_path / "rep1"
    _findings(rep, [{"id": "R34", "kind": "requirement_partial", "title": "Lean misses tick"},
                    {"id": "R2", "kind": "requirement_missing", "title": "no flags"},
                    {"id": "lint-1", "kind": "lint_warning", "title": "x"}])
    assert md.stage_verdict(rep, ["R1", "R3"])["unmet"] == []
    v = md.stage_verdict(rep, ["R34"])
    assert v["unmet"] == ["R34"] and "partial" in v["notes"][0]
    assert md.stage_verdict(None, ["R1"]) == {"judged": False, "unmet": ["R1"],
                                              "notes": ["no judge findings for this attempt"]}


def _fake_run(exp: Path, unmet: list[str], status: str = "completed"):
    """A runner that writes what `retort run` would: a retort.db row and an archived rep dir."""
    def run(d: Path, cmd: list[str]) -> int:
        cfg = {r[0]: r[1] for r in zip(*list(__import__("csv").reader((d / "design.csv").open())))}
        cfg.pop("run")
        con = sqlite3.connect(d / "retort.db")
        con.execute("CREATE TABLE experiment_runs (id INTEGER PRIMARY KEY, status TEXT, error_message TEXT, run_config_json TEXT)")
        con.execute("CREATE TABLE run_results (run_id INTEGER, metric_name TEXT, value REAL)")
        con.execute("INSERT INTO experiment_runs VALUES (1, ?, NULL, ?)", (status, json.dumps(cfg)))
        con.executemany("INSERT INTO run_results VALUES (1, ?, ?)",
                        [("_cost_usd", 0.5), ("requirement_coverage", 0.9), ("_duration_seconds", 600)])
        con.commit()
        con.close()
        _findings(d / "runs" / "cell" / "rep1", [{"id": r, "kind": "requirement_missing", "title": f"{r} absent"} for r in unmet])
        run.cmd = cmd
        return 0
    return run


def test_run_attempt_returns_the_routers_attempt_result(tmp_path):
    exp = _exp(tmp_path)
    (exp / md.RESOLVED_FILE).write_text(json.dumps(md.resolve(exp)))
    rung = md.resolve(exp)["stages"][0]["ladder"][0]
    runner = _fake_run(exp, ["R2", "R9"])
    res = md.run_attempt(exp, "a", rung, 0, seed_from=str(tmp_path), runner=runner)
    assert res["success"] is False and res["score"] == 0.5 and res["cost"] == 0.5
    assert "R2 missing" in res["diagnosis"] and "R9" not in res["diagnosis"]
    assert res["result"].endswith("runs/cell/rep1")
    assert "--no-second-chance" in runner.cmd and runner.cmd[-2:] == ["--seed-from", str(tmp_path)]
    assert (exp / "stages" / "a" / "a0-claude-haiku-5-5-low" / "design.csv").exists()

    ok = md.run_attempt(exp, "a", rung, 1, runner=_fake_run(exp, ["R9"]))
    assert ok["success"] is True and ok["score"] == 1.0


def test_run_attempt_crash_is_a_failure_and_no_cell_is_a_harness_error(tmp_path):
    exp = _exp(tmp_path)
    (exp / md.RESOLVED_FILE).write_text(json.dumps(md.resolve(exp)))
    rung = md.resolve(exp)["stages"][0]["ladder"][0]
    crashed = md.run_attempt(exp, "a", rung, 0, runner=_fake_run(exp, [], status="crashed"))
    assert crashed["success"] is False and crashed["diagnosis"].startswith("agent did not complete")
    none = md.run_attempt(exp, "a", rung, 1, runner=lambda d, cmd: 3)
    assert "harness_error" in none
    with pytest.raises(md.DevelopError, match="never reused"):
        md.run_attempt(exp, "a", rung, 1, runner=lambda d, cmd: 0)


def test_seed_continue_copies_code_without_judge_output_and_adds_a_banner(tmp_path):
    src = tmp_path / "rep1"
    (src / "summary").mkdir(parents=True)
    (src / "summary" / "index.md").write_text("judge notes")
    (src / "core").mkdir()
    (src / "core" / "lib.rs").write_text("fn x() {}")
    for name in ("assessment.json", "findings.jsonl", "FEEDBACK.md", "_meta.json"):
        (src / name).write_text("{}")
    env = tmp_path / "env"
    env.mkdir()
    (env / "TASK.md").write_text("Build it.")
    _seed_continue_workspace(env, src)
    assert (env / "core" / "lib.rs").exists()
    assert not any((env / n).exists() for n in ("summary", "assessment.json", "findings.jsonl", "FEEDBACK.md", "_meta.json"))
    task = (env / "TASK.md").read_text()
    assert task.startswith("# CONTINUE AN EXISTING BUILD") and task.endswith("Build it.")


def test_develop_routes_publish_a_stage_winner_only_where_master_db_has_none(tmp_path):
    from retort.reporting.develop_routes import develop_routes, merge

    exp = tmp_path / "adrianco" / "experiment-109-x"
    exp.mkdir(parents=True)
    rung = lambda agent, model, effort=None: {"id": md.rung_id(agent, model, effort), "agent": agent,
                                               "model": model, **({"effort": effort} if effort else {})}
    lean = {"name": "lean", "language": "lean", "requirements": ["R34"], "termination": "success",
            "winner": rung("claude-code", "claude-opus-5-5", "low"),
            "attempts": [{"rung": rung("hermes-local", "mlxlocal/coder"), "success": False, "cost": 0},
                         {"rung": rung("claude-code", "claude-opus-5-5", "low"), "success": True, "cost": 2.5,
                          "retort": {"duration_s": 1200}}]}
    failed = {"name": "go", "language": "go", "requirements": ["R23"], "termination": "ladder_exhausted",
              "attempts": []}
    (exp / "develop.json").write_text(json.dumps({"task": "plaus", "stages": [lean, failed]}))
    learned = develop_routes(tmp_path)
    cell = learned["plaus"]["lean"]
    assert cell["cloud"]["models"] == ["claude-opus-5-5"] and cell["cloud"]["effort"] == "low"
    assert cell["cloud"]["cost"] == 2.5 and cell["cloud"]["minutes"] == 20.0 and cell["local"] is None
    assert cell["scope"] == "stage lean: R34" and "rung 2 of the climb" in cell["source"]
    assert "go" not in learned["plaus"]
    routes = {"plaus": {"rust": {"cloud": {}}}}
    assert merge(routes, {"plaus": {"lean": cell, "rust": cell}}) == ["plaus/lean"]
    assert routes["plaus"]["rust"] == {"cloud": {}}


def test_feedback_and_repair_go_into_this_attempts_prompt_only(tmp_path):
    """ADR-327 decision 5: an attempt is told what earlier attempts missed, and a repair
    builds on the best failed attempt's code with that attempt's findings (evidence + fix)."""
    exp = _exp(tmp_path)
    (exp / md.RESOLVED_FILE).write_text(json.dumps(md.resolve(exp)))
    rung = md.resolve(exp)["stages"][0]["ladder"][1]
    best = tmp_path / "best" / "rep1"
    _findings(best, [{"id": "R2", "kind": "requirement_partial", "title": "no panic recovery",
                      "evidence": "processor.go:83 has no recover()", "suggestion": "defer a recover() that passes UNCHECKED"},
                     {"id": "R9", "kind": "requirement_missing", "title": "not this stage"}])
    feedback = [{"rungId": "claude-code:claude-haiku-5-5@low", "score": 0.5, "source": "this-climb",
                 "diagnosis": "unmet R2 partial: no panic recovery"},
                {"rungId": "hermes-local:x", "score": 0, "source": "memory", "diagnosis": "agent did not complete"}]
    repair_of = {"rung": {"id": "claude-code:claude-haiku-5-5@low"}, "score": 0.5,
                 "diagnosis": "unmet R2 partial", "result": str(best)}
    runner = _fake_run(exp, [])
    res = md.run_attempt(exp, "a", rung, 1, seed_from="/earlier/stage", runner=runner,
                         feedback=feedback, repair_of=repair_of)
    # the repair seeds from the best failed attempt, not the stage's starting point
    assert runner.cmd[-2:] == ["--seed-from", str(best)]
    prompt = (exp / "stages" / "a" / "a1-claude-haiku-5-5-medium" / "prompts" / "stage-a.md").read_text()
    assert prompt.startswith("scope")
    assert "met 1 of this stage's 2 requirements" in prompt
    assert "processor.go:83 has no recover()" in prompt and "defer a recover()" in prompt
    assert "not this stage" not in prompt
    assert "[claude-code:claude-haiku-5-5@low, this run] unmet R2 partial" in prompt
    assert "[hermes-local:x, an earlier run] agent did not complete" in prompt
    # the parent's prompt is untouched; the pass is recorded as a repair
    assert (exp / "prompts" / "stage-a.md").read_text() == "scope"
    assert res["success"] is True and res["diagnosis"].startswith("(repairing claude-code:claude-haiku-5-5@low)")
    assert res["retort"]["repair_of"] == "claude-code:claude-haiku-5-5@low" and res["retort"]["feedback_notes"] == 2


def test_no_feedback_leaves_the_prompt_alone_and_diagnosis_carries_the_judges_fix(tmp_path):
    exp = _exp(tmp_path)
    (exp / md.RESOLVED_FILE).write_text(json.dumps(md.resolve(exp)))
    rung = md.resolve(exp)["stages"][0]["ladder"][0]
    md.run_attempt(exp, "a", rung, 0, runner=_fake_run(exp, []))
    assert (exp / "stages" / "a" / "a0-claude-haiku-5-5-low" / "prompts" / "stage-a.md").read_text() == "scope"
    rep = tmp_path / "r" / "rep1"
    _findings(rep, [{"id": "R1", "kind": "requirement_partial", "title": "t", "suggestion": "do X"}])
    assert md.stage_verdict(rep, ["R1"])["notes"] == ["R1 partial: t (fix: do X)"]
    plan = md.resolve(exp)
    assert plan["repair"] is True and plan["feedback_limit"] == 5


def test_seed_from_starts_a_stage_from_an_existing_build(tmp_path):
    exp = _exp(tmp_path)
    (tmp_path / "earlier" / "rep1").mkdir(parents=True)
    cfg = yaml.safe_load((exp / "develop.yaml").read_text())
    cfg["stages"] = [{**cfg["stages"][0], "seed_from": "earlier/rep1"}]
    (exp / "develop.yaml").write_text(yaml.safe_dump(cfg))
    assert md.resolve(exp)["stages"][0]["seedFrom"] == str((tmp_path / "earlier" / "rep1").resolve())
    cfg["stages"][0]["seed_from"] = "missing"
    (exp / "develop.yaml").write_text(yaml.safe_dump(cfg))
    with pytest.raises(md.DevelopError, match="not a directory"):
        md.resolve(exp)


def test_a_repair_win_is_published_as_its_repair_chain(tmp_path):
    """exp-110: Haiku medium passed in 1 min for $0.02, but only by repairing Haiku low's
    work ($0.45). The reproducible route is the chain, priced and timed as a whole."""
    from retort.reporting.develop_routes import develop_routes

    exp = tmp_path / "adrianco" / "experiment-110-x"
    exp.mkdir(parents=True)
    lo = {"id": "claude-code:claude-haiku-5-5@low", "agent": "claude-code", "model": "claude-haiku-5-5", "effort": "low"}
    med = {**lo, "id": "claude-code:claude-haiku-5-5@medium", "effort": "medium"}
    go = {"name": "go", "language": "go", "requirements": ["R23", "R24", "R25"], "termination": "success",
          "winner": med,
          "attempts": [{"rung": lo, "success": False, "cost": 0.45, "retort": {"duration_s": 420, "repair_of": None}},
                       {"rung": med, "success": True, "cost": 0.02,
                        "retort": {"duration_s": 60, "repair_of": lo["id"]}}]}
    (exp / "develop.json").write_text(json.dumps({"task": "plaus", "stages": [go]}))
    e = develop_routes(tmp_path)["plaus"]["go"]["cloud"]
    assert e["cost"] == pytest.approx(0.47) and e["minutes"] == 8.0
    assert e["effort"] == "medium" and "repairing claude-code:claude-haiku-5-5@low" in e["stack"]
    assert e["repair_chain"] == [lo["id"], med["id"]]



def test_develop_routes_file_results_under_the_relabelled_task(tmp_path):
    """plausibility-from-docs moved to the v0.1.0 docs on 2026-12-17; exp-109/110 ran the
    pre-release docs, so their develop.yaml now says plausibility-prerelease while their
    develop.json still records the old name. The route must be filed under the relabel, or
    the pre-release results would masquerade as results on the new task."""
    from retort.reporting.develop_routes import develop_routes

    exp = tmp_path / "adrianco" / "experiment-109-x"
    exp.mkdir(parents=True)
    rung = {"id": "claude-code:claude-haiku-5-5@low", "agent": "claude-code", "model": "claude-haiku-5-5", "effort": "low"}
    go = {"name": "go", "language": "go", "requirements": ["R23"], "termination": "success", "winner": rung,
          "attempts": [{"rung": rung, "success": True, "cost": 0.1, "retort": {"duration_s": 60}}]}
    (exp / "develop.json").write_text(json.dumps({"task": "plausibility-from-docs", "stages": [go]}))
    (exp / "develop.yaml").write_text("task: plausibility-prerelease  # relabelled\n")
    assert set(develop_routes(tmp_path)) == {"plausibility-prerelease"}

def test_develop_routes_skip_a_stage_ruled_invalid(tmp_path):
    """exp-122's rust stage ran while the laptop slept: the receipt records a Haiku win, but
    the run measured nothing. develop.yaml's invalid_stages keeps it out of the routes while
    the other stages still publish."""
    from retort.reporting.develop_routes import develop_routes

    exp = tmp_path / "adrianco" / "experiment-122-x"
    exp.mkdir(parents=True)
    rung = {"id": "claude-code:claude-haiku-5-5@low", "agent": "claude-code", "model": "claude-haiku-5-5", "effort": "low"}
    def stage(name):
        return {"name": name, "language": name, "requirements": ["R1"], "termination": "success", "winner": rung,
                "attempts": [{"rung": rung, "success": True, "cost": 0.1, "retort": {"duration_s": 60}}]}
    (exp / "develop.json").write_text(json.dumps({"task": "plaus", "stages": [stage("rust"), stage("go")]}))
    (exp / "develop.yaml").write_text("task: plaus\ninvalid_stages:\n  rust: machine asleep\n")
    assert set(develop_routes(tmp_path)["plaus"]) == {"go"}


def _agentdb_exp(tmp_path: Path, **extra) -> Path:
    exp = _exp(tmp_path)
    raw = yaml.safe_load((exp / "develop.yaml").read_text())
    raw.update({"tooling": "agentdb", "feedback_via": "agentdb", **extra})
    (exp / "develop.yaml").write_text(yaml.safe_dump(raw))
    return exp


def test_feedback_via_agentdb_needs_the_agentdb_tooling_level(tmp_path):
    exp = _agentdb_exp(tmp_path, tooling="none")
    with pytest.raises(md.DevelopError, match="tooling: agentdb"):
        md.resolve(exp)
    raw = yaml.safe_load((exp / "develop.yaml").read_text())
    raw.update({"tooling": "agentdb", "feedback_via": "email"})
    (exp / "develop.yaml").write_text(yaml.safe_dump(raw))
    with pytest.raises(md.DevelopError, match="prompt or agentdb"):
        md.resolve(exp)


def test_feedback_via_agentdb_points_at_the_store_and_records_the_judges_findings(tmp_path):
    """exp-113: the prompt says WHERE the findings are, never what they say; retort writes
    each judged attempt (evidence + fix) to the one store every attempt reads."""
    exp = _agentdb_exp(tmp_path)
    plan = md.resolve(exp)
    assert plan["feedback_via"] == "agentdb"
    (exp / md.RESOLVED_FILE).write_text(json.dumps(plan))
    assert md.attempt_env(exp, plan)["RETORT_AGENTDB_PATH"] == str(exp / "agentdb.db")
    assert md.attempt_env(exp, {**plan, "feedback_via": "prompt"}) is None
    rung = plan["stages"][0]["ladder"][0]
    recorded: list[dict] = []
    # a cold first attempt: no pointer in its prompt, but its verdict is recorded
    runner = _fake_run(exp, ["R2"])
    res = md.run_attempt(exp, "a", rung, 0, runner=runner, recorder=recorded.append)
    assert (exp / "stages" / "a" / "a0-claude-haiku-5-5-low" / "prompts" / "stage-a.md").read_text() == "scope"
    [ep] = recorded
    assert ep["path"] == str(exp / "agentdb.db") and ep["success"] is False and ep["reward"] == 0.5
    assert ep["task"].startswith("t stage a attempt 0 (claude-code:claude-haiku-5-5@low): unmet R2")
    assert "R2 (missing): R2 absent" in ep["critique"]
    # a repair: the code is seeded, the prompt only points at the store
    md.run_attempt(exp, "a", plan["stages"][0]["ladder"][1], 1, runner=_fake_run(exp, []),
                   recorder=recorded.append,
                   feedback=[{"rungId": rung["id"], "diagnosis": "unmet R2 missing: R2 absent", "source": "this-climb"}],
                   repair_of={"rung": {"id": rung["id"]}, "score": 0.5, "diagnosis": "x", "result": res["result"]})
    prompt = (exp / "stages" / "a" / "a1-claude-haiku-5-5-medium" / "prompts" / "stage-a.md").read_text()
    assert 'whose task starts "t stage a"' in prompt and "agentdb_get" in prompt
    assert "R2 absent" not in prompt and "best earlier attempt" in prompt
    assert recorded[1]["success"] is True and recorded[1]["task"].startswith("t stage a attempt 1")


def test_prompt_extra_is_added_for_that_models_rungs_only(tmp_path):
    exp = _exp(tmp_path)
    raw = yaml.safe_load((exp / "develop.yaml").read_text())
    raw["models"]["haiku"]["prompt_extra"] = "Use delegate_task for one sub-task at a time."
    (exp / "develop.yaml").write_text(yaml.safe_dump(raw))
    plan = md.resolve(exp)
    assert plan["prompt_extra"] == {"claude-haiku-5-5": "Use delegate_task for one sub-task at a time."}
    (exp / md.RESOLVED_FILE).write_text(json.dumps(plan))
    md.run_attempt(exp, "a", plan["stages"][0]["ladder"][0], 0, runner=_fake_run(exp, []))
    prompt = (exp / "stages" / "a" / "a0-claude-haiku-5-5-low" / "prompts" / "stage-a.md").read_text()
    assert prompt == "scope\n\nUse delegate_task for one sub-task at a time.\n"
