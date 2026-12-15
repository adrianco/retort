"""metaharness ramp: climb a ladder, escalating only the cells that failed."""
from __future__ import annotations

import csv
import json
import sqlite3
from pathlib import Path

import pytest
import yaml

from retort import metaharness_ramp as ramp

LADDER = [
    {"agent": "hermes-local", "model": "llamacpp/Qwen4-35B-A3B-mtp", "effort": "default", "stack": "q4mtp"},
    {"agent": "codex", "model": "gpt-6-luna", "effort": "low"},
    {"agent": "claude-code", "model": "claude-haiku-5-5", "effort": "low"},
]


def _exp(tmp_path: Path, success=None, languages=("rust", "go")) -> Path:
    (tmp_path / "workspace.yaml").write_text("experiment: {name: t}\n")
    spec = {"languages": list(languages), "prompt": "neutral", "rungs": LADDER}
    if success:
        spec["success"] = success
    (tmp_path / "ramp.yaml").write_text(yaml.safe_dump(spec))
    (tmp_path / "stacks.yaml").write_text("presets: {}\n")
    (tmp_path / "prompts").mkdir()
    (tmp_path / "prompts" / "neutral.md").write_text("x\n")
    return tmp_path


def _fake_runner(outcomes):
    """outcomes[(model, language)] = (status, {metric: value}); records each rung's design."""
    seen = []

    def run(rung_dir):
        rows = list(csv.DictReader((rung_dir / "design.csv").open()))
        seen.append([(r["model"], r["language"]) for r in rows])
        con = sqlite3.connect(rung_dir / "retort.db")
        con.executescript(
            "CREATE TABLE IF NOT EXISTS experiment_runs (id INTEGER PRIMARY KEY, status TEXT,"
            " error_message TEXT, run_config_json TEXT);"
            "CREATE TABLE IF NOT EXISTS run_results (run_id INTEGER, metric_name TEXT, value REAL);")
        for r in rows:
            status, metrics = outcomes[(r["model"], r["language"])]
            if status == "completed":   # a real completed run carries its coverage
                metrics = {"requirement_coverage": 1.0, **metrics}
            cfg = {k: r[k] for k in ramp.DESIGN_COLUMNS[1:]}
            cur = con.execute("INSERT INTO experiment_runs (status, error_message, run_config_json)"
                              " VALUES (?, ?, ?)", (status, "Timeout after 9000s", json.dumps(cfg)))
            for k, v in metrics.items():
                con.execute("INSERT INTO run_results VALUES (?, ?, ?)", (cur.lastrowid, k, v))
        con.commit()
        con.close()
        return 0

    return run, seen


def test_escalates_only_the_residual_and_stops_at_first_success(tmp_path):
    exp = _exp(tmp_path)
    run, seen = _fake_runner({
        ("llamacpp/Qwen4-35B-A3B-mtp", "rust"): ("failed", {}),
        ("llamacpp/Qwen4-35B-A3B-mtp", "go"): ("completed", {"_cost_usd": 0.0}),
        ("gpt-6-luna", "rust"): ("crashed", {}),
        ("claude-haiku-5-5", "rust"): ("completed", {"_cost_usd": 0.4, "_duration_seconds": 600}),
    })
    r = ramp.ramp(exp, runner=run, echo=lambda *_: None)
    # go solved on rung 0, so only rust climbs; the ladder stops once nothing is left
    assert seen == [[("llamacpp/Qwen4-35B-A3B-mtp", "rust"), ("llamacpp/Qwen4-35B-A3B-mtp", "go")],
                    [("gpt-6-luna", "rust")], [("claude-haiku-5-5", "rust")]]
    assert r["minimum"] == {"go": "hermes-local:llamacpp/Qwen4-35B-A3B-mtp@default[q4mtp]",
                            "rust": "claude-code:claude-haiku-5-5@low"}
    luna = r["rungs"][1]["cells"][0]
    assert not luna["succeeded"] and "crashed" in luna["reason"] and "harness" in luna["reason"]
    assert r["cost_usd_total"] == pytest.approx(0.4)
    assert json.loads((exp / "ramp.json").read_text())["minimum"] == r["minimum"]


def test_second_try_pass_is_not_an_unattended_success(tmp_path):
    exp = _exp(tmp_path, languages=("rust",))
    run, seen = _fake_runner({
        ("llamacpp/Qwen4-35B-A3B-mtp", "rust"): ("completed", {"_second_try": 1.0}),
        ("gpt-6-luna", "rust"): ("completed", {}),
    })
    r = ramp.ramp(exp, runner=run, echo=lambda *_: None)
    assert len(seen) == 2
    assert "second try" in r["rungs"][0]["cells"][0]["reason"]
    assert r["minimum"]["rust"] == "codex:gpt-6-luna@low"


def test_coverage_rule_and_nothing_succeeds(tmp_path):
    exp = _exp(tmp_path, success={"rule": "coverage", "min": 0.6}, languages=("rust",))
    run, _ = _fake_runner({
        ("llamacpp/Qwen4-35B-A3B-mtp", "rust"): ("failed", {"requirement_coverage": 0.2}),
        ("gpt-6-luna", "rust"): ("failed", {"requirement_coverage": 0.59}),
        ("claude-haiku-5-5", "rust"): ("crashed", {"requirement_coverage": 0.9}),
    })
    r = ramp.ramp(exp, runner=run, echo=lambda *_: None)
    assert r["minimum"] == {"rust": None}           # a crashed run never succeeds
    assert "0.59 < 0.6" in r["rungs"][1]["cells"][0]["reason"]


def test_coverage_rule_passes_a_failed_gate_run_above_the_bar(tmp_path):
    exp = _exp(tmp_path, success={"rule": "coverage", "min": 0.6}, languages=("rust",))
    run, seen = _fake_runner({
        ("llamacpp/Qwen4-35B-A3B-mtp", "rust"): ("failed", {"requirement_coverage": 0.7}),
    })
    r = ramp.ramp(exp, runner=run, echo=lambda *_: None)
    assert len(seen) == 1 and r["minimum"]["rust"].startswith("hermes-local")


def test_start_rung_judges_earlier_rungs_from_the_db_without_rerunning(tmp_path):
    exp = _exp(tmp_path, languages=("rust",))
    run, seen = _fake_runner({
        ("llamacpp/Qwen4-35B-A3B-mtp", "rust"): ("failed", {}),
        ("gpt-6-luna", "rust"): ("completed", {}),
    })
    ramp.ramp(exp, runner=run, echo=lambda *_: None)          # rungs 0 and 1 recorded
    seen.clear()
    r = ramp.ramp(exp, runner=run, start_rung=2, echo=lambda *_: None)
    assert seen == []                                          # nothing rerun
    assert r["minimum"]["rust"] == "codex:gpt-6-luna@low"


def test_dry_run_writes_designs_and_runs_nothing(tmp_path):
    exp = _exp(tmp_path)
    r = ramp.ramp(exp, dry_run=True, runner=lambda *a: pytest.fail("ran"), echo=lambda *_: None)
    assert len(r["rungs"]) == 3 and all(x["dry_run"] for x in r["rungs"])
    rows = list(csv.DictReader((exp / "rung2-claude-haiku-5-5" / "design.csv").open()))
    assert [(x["agent"], x["model"], x["stack"]) for x in rows] == [
        ("claude-code", "claude-haiku-5-5", "none")] * 2
    assert not (exp / "ramp.json").exists()


@pytest.mark.parametrize("bad, msg", [
    ({"rungs": []}, "no rungs"),
    ({"rungs": LADDER, "languages": []}, "no languages"),
    ({"rungs": LADDER, "languages": ["rust"], "success": {"rule": "vibes"}}, "pass or coverage"),
    ({"rungs": LADDER, "languages": ["rust"], "success": {"rule": "coverage"}}, "success.min"),
    ({"rungs": [{"agent": "x"}], "languages": ["rust"]}, "bad rung"),
])
def test_spec_validation(tmp_path, bad, msg):
    (tmp_path / "ramp.yaml").write_text(yaml.safe_dump(bad))
    with pytest.raises(ramp.RampError, match=msg):
        ramp.load_spec(tmp_path / "ramp.yaml")



def test_each_rung_is_its_own_sub_experiment(tmp_path):
    # one retort.db per rung: retort keys design rows by position, and --resume reruns
    # crashed cells, so a shared db would rerun a lower rung's crash on every rung above
    exp = _exp(tmp_path, languages=("rust",))
    run, _ = _fake_runner({
        ("llamacpp/Qwen4-35B-A3B-mtp", "rust"): ("crashed", {}),
        ("gpt-6-luna", "rust"): ("completed", {}),
    })
    r = ramp.ramp(exp, runner=run, echo=lambda *_: None)
    dirs = [x["dir"] for x in r["rungs"]]
    assert dirs == ["rung0-qwen4-35b-a3b-mtp", "rung1-gpt-6-luna"]
    for i, d in enumerate(dirs):
        ws = yaml.safe_load((exp / d / "workspace.yaml").read_text())
        assert ws["experiment"]["name"] == f"t-rung{i}"
        assert (exp / d / "stacks.yaml").is_file() and (exp / d / "prompts" / "neutral.md").is_file()
        assert [x["run"] for x in csv.DictReader((exp / d / "design.csv").open())] == ["0"]
        assert (exp / d / "retort.db").is_file()


def test_completed_status_with_short_coverage_is_not_a_pass(tmp_path):
    # exp-106: `retort recover` left a 0.94-coverage run marked `completed`; the
    # headline pass (optimal.PASS_SQL) is coverage >= 1.0, and so is the ramp's
    exp = _exp(tmp_path, languages=("rust",))
    run, seen = _fake_runner({
        ("llamacpp/Qwen4-35B-A3B-mtp", "rust"): ("completed", {"requirement_coverage": 0.9429}),
        ("gpt-6-luna", "rust"): ("completed", {"factual_accuracy": 0.5}),
        ("claude-haiku-5-5", "rust"): ("completed", {}),
    })
    r = ramp.ramp(exp, runner=run, echo=lambda *_: None)
    assert len(seen) == 3
    assert "0.9429 < 1.0" in r["rungs"][0]["cells"][0]["reason"]
    assert "factual_accuracy" in r["rungs"][1]["cells"][0]["reason"]
    assert r["minimum"]["rust"] == "claude-code:claude-haiku-5-5@low"


def test_ramp_tooling_adds_a_column_only_when_set(tmp_path):
    """A ramp-level `tooling:` (exp-108, ruvnet-brain) reaches every rung's design
    and the cell lookup; without it the design is byte-for-byte as before."""
    import csv
    from retort import metaharness_ramp as mr
    rung = mr.Rung(agent="claude-code", model="claude-haiku-5-5", effort="low")
    plain = mr.write_design(tmp_path / "a.csv", rung, ["rust"], "neutral")
    assert next(csv.reader(plain.open())) == mr.DESIGN_COLUMNS
    assert "tooling" not in mr.run_config(rung, "rust", "neutral")
    tooled = mr.write_design(tmp_path / "b.csv", rung, ["rust"], "neutral", "ruvnet-brain")
    header, row = list(csv.reader(tooled.open()))
    assert header[-1] == "tooling" and row[-1] == "ruvnet-brain"
    assert mr.run_config(rung, "rust", "neutral", "ruvnet-brain")["tooling"] == "ruvnet-brain"
    spec = tmp_path / "ramp.yaml"
    spec.write_text("languages: [rust]\ntooling: ruvnet-brain\nrungs:\n"
                    "  - {agent: claude-code, model: m, effort: low}\n")
    assert mr.load_spec(spec).tooling == "ruvnet-brain"
