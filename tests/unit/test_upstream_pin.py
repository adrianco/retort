"""#47: pinning the OpenRouter upstream so quantization becomes a designed factor.

OpenRouter fans one model id across upstreams at differing quantization, so an
unpinned brokered run is a mixture over an uncontrolled stack factor. The
``upstream`` factor pins it — but only where the harness can actually pass the
routing through; anywhere else it would be set-but-not-applied, so it is refused.
"""
from __future__ import annotations

import json
from pathlib import Path

import pytest
from click.testing import CliRunner

from retort.config.schema import LocalAgentConfig
from retort.playpen.local_runner import LocalRunner, _upstream_pin
from retort.playpen.runner import StackConfig

MODEL = "openrouter/moonshotai/kimi-k3"


def _runner(tmp_path: Path, harness: str = "opencode") -> LocalRunner:
    return LocalRunner(work_dir=tmp_path,
                       local_agents={"oc": LocalAgentConfig(harness=harness)})


def _stack(upstream: str | None, model: str = MODEL) -> StackConfig:
    extra = {"model": model}
    if upstream is not None:
        extra["upstream"] = upstream
    return StackConfig(language="python", agent="oc", framework="stdlib", extra=extra)


@pytest.mark.parametrize("level,expected", [
    (None, []), ("any", []), ("none", []), ("", []),
    ("fireworks", ["fireworks"]), ("baseten|wafer", ["baseten", "wafer"]),
])
def test_upstream_levels(level, expected):
    assert _upstream_pin(_stack(level)) == expected


def test_opencode_config_carries_the_pin_with_fallbacks_off(tmp_path):
    ws = tmp_path / "ws"
    ws.mkdir()
    _runner(tmp_path)._write_opencode_config(ws, _stack("fireworks"))
    cfg = json.loads((ws / "opencode.json").read_text())
    entry = cfg["provider"]["openrouter"]["models"]["moonshotai/kimi-k3"]
    # allow_fallbacks False is what makes it a pin rather than a preference.
    assert entry["options"]["provider"] == {"only": ["fireworks"], "allow_fallbacks": False}


def test_unpinned_opencode_config_is_unchanged(tmp_path):
    ws = tmp_path / "ws"
    ws.mkdir()
    _runner(tmp_path)._write_opencode_config(ws, _stack("any"))
    cfg = json.loads((ws / "opencode.json").read_text())
    assert cfg["provider"]["openrouter"]["models"]["moonshotai/kimi-k3"] == {}


def test_pin_is_accepted_only_where_it_can_take_effect(tmp_path):
    assert _runner(tmp_path).upstream_pin_problem(_stack("fireworks")) is None
    assert _runner(tmp_path).upstream_pin_problem(_stack("any")) is None
    # omp cannot pass provider routing: the cell would silently run unpinned.
    assert "cannot pass" in _runner(tmp_path, "omp").upstream_pin_problem(_stack("fireworks"))
    # a non-brokered model has no upstream to pin.
    assert "not an openrouter/" in _runner(tmp_path).upstream_pin_problem(
        _stack("fireworks", model="claude-sonnet-5-5"))


def test_run_refuses_an_unappliable_pin_before_any_cell(tmp_path, monkeypatch):
    import pandas as pd

    from retort.cli import main as cli

    cfg = tmp_path / "workspace.yaml"
    cfg.write_text(
        "experiment:\n  name: test\n  visibility: private\n"
        "factors:\n  language:\n    levels: [python, go]\n"
        "  upstream:\n    levels: [fireworks, any]\n"
        "responses:\n  - code_quality\n"
        "tasks:\n  - source: bundled://rest-api-crud\n"
        "playpen:\n  runner: local\n  replicates: 1\n"
        f"  model: {MODEL}\n"
        "  local_agents:\n    oc:\n      harness: omp\n")
    design = tmp_path / "design.csv"
    pd.DataFrame([{"language": "python", "agent": "oc", "upstream": "fireworks"}]
                 ).to_csv(design, index_label="run")
    executed = []
    monkeypatch.setattr("retort.playpen.local_runner.LocalRunner.execute",
                        lambda *a, **k: executed.append(1))
    monkeypatch.setattr("retort.cli._eval_tooling_preflight", lambda *a, **k: (True, "stub"))
    res = CliRunner().invoke(cli, ["run", "--phase", "screening", "--config", str(cfg),
                                   "--design", str(design)])
    assert res.exit_code != 0
    assert "upstream pin cannot take effect" in res.output
    assert not executed
