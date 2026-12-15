"""tooling=ruvnet-brain: one MCP server, added the same way to every harness."""
from __future__ import annotations

import json
import tomllib
from pathlib import Path

import pytest

from retort.analysis.agent_context import CLEARED, ENABLED, classify_transcript
from retort.playpen import tooling_mcp
from retort.playpen.prompt_plugins import claude_isolation_args

BASE = ("--strict-mcp-config", "--mcp-config", '{"mcpServers":{}}',
        "--setting-sources", "project,local")


@pytest.fixture
def registry(tmp_path: Path) -> Path:
    root = tmp_path / "plugin" / "9.9.9"
    root.mkdir(parents=True)
    (root / ".mcp.json").write_text(json.dumps({"mcpServers": {"ruvnet-brain": {
        "command": "node", "args": ["${CLAUDE_PLUGIN_ROOT}/mcp/server.mjs"]}}}))
    reg = tmp_path / "installed_plugins.json"
    reg.write_text(json.dumps({"plugins": {"ruvnet-brain@ruvnet-brain": [
        {"installPath": str(root), "version": "9.9.9", "gitCommitSha": "abc123"}]}}))
    return reg


@pytest.fixture(autouse=True)
def _fake_registry(registry, monkeypatch):
    monkeypatch.setattr(tooling_mcp, "_REGISTRY", registry)


def test_server_resolves_plugin_root_and_records_version(registry):
    s = tooling_mcp.server_for("ruvnet-brain")
    root = str(registry.parent / "plugin" / "9.9.9")
    assert s["command"] == "node"
    assert s["args"] == [f"{root}/mcp/server.mjs"]
    assert s["env"]["CLAUDE_PLUGIN_ROOT"] == root
    assert (s["plugin_version"], s["git_commit"]) == ("9.9.9", "abc123")


def test_other_tooling_levels_add_no_server():
    assert tooling_mcp.server_for("none") is None
    assert tooling_mcp.server_for("graphify") is None
    assert tooling_mcp.server_for(None) is None


def test_missing_plugin_fails_loudly(tmp_path, monkeypatch):
    reg = tmp_path / "empty.json"
    reg.write_text('{"plugins": {}}')
    monkeypatch.setattr(tooling_mcp, "_REGISTRY", reg)
    with pytest.raises(FileNotFoundError):
        tooling_mcp.server_for("ruvnet-brain")


def test_claude_gets_only_that_server_and_stays_strict():
    args = claude_isolation_args("neutral", BASE, tooling="ruvnet-brain")
    assert "--strict-mcp-config" in args and "--plugin-dir" not in args
    cfg = json.loads(args[args.index("--mcp-config") + 1])
    assert list(cfg["mcpServers"]) == ["ruvnet-brain"]
    assert claude_isolation_args("neutral", BASE, tooling="none") == list(BASE)


def test_codex_config_toml_parses():
    s = tooling_mcp.server_for("ruvnet-brain")
    cfg = tomllib.loads(tooling_mcp.codex_config_toml(s))
    srv = cfg["mcp_servers"]["ruvnet-brain"]
    assert srv["command"] == "node" and srv["args"] == s["args"]
    assert srv["env"]["CLAUDE_PLUGIN_ROOT"] == s["env"]["CLAUDE_PLUGIN_ROOT"]


def test_clean_codex_home_carries_server_only_when_asked(tmp_path):
    from retort.playpen.local_runner import _make_clean_codex_home
    real = tmp_path / "real"
    real.mkdir()
    with_srv = _make_clean_codex_home(tmp_path / "a", real, tooling="ruvnet-brain")
    assert "ruvnet-brain" in (with_srv / "config.toml").read_text()
    without = _make_clean_codex_home(tmp_path / "b", real, tooling="none")
    assert not (without / "config.toml").exists()


def test_hermes_server_added_then_removed_owner_servers_kept():
    cfg = {"mcp_servers": {"owners-own": {"command": "x"}}}
    assert tooling_mcp.set_hermes_mcp(cfg, tooling_mcp.server_for("ruvnet-brain"))
    assert set(cfg["mcp_servers"]) == {"owners-own", "ruvnet-brain"}
    assert tooling_mcp.set_hermes_mcp(cfg, None)
    assert set(cfg["mcp_servers"]) == {"owners-own"}
    assert not tooling_mcp.set_hermes_mcp(cfg, None)  # idempotent

    bare: dict = {}
    tooling_mcp.set_hermes_mcp(bare, tooling_mcp.server_for("ruvnet-brain"))
    tooling_mcp.set_hermes_mcp(bare, None)
    assert "mcp_servers" not in bare


def test_prompt_names_the_tool_and_says_extend_not_rebuild():
    from types import SimpleNamespace
    from retort.playpen.local_runner import _build_agent_prompt
    stack = SimpleNamespace(language="rust", extra={"tooling": "ruvnet-brain"})
    p = _build_agent_prompt(stack, "")
    assert "search_ruvnet" in p and "Leverage and extend ruVector" in p
    plain = _build_agent_prompt(SimpleNamespace(language="rust", extra={}), "")
    assert "search_ruvnet" not in plain


def _claude_log(path: Path, tools: list[str], calls: list[str]) -> Path:
    lines = [json.dumps({"type": "system", "subtype": "init", "tools": tools})]
    for c in calls:
        lines.append(json.dumps({"type": "assistant", "message": {"content": [
            {"type": "tool_use", "id": "t", "name": c, "input": {}}]}}))
    path.write_text("\n".join(lines) + "\n")
    return path


def test_treatment_calls_are_not_a_host_leak_but_only_for_that_run(tmp_path):
    log = _claude_log(tmp_path / "o.log", ["Bash", "mcp__ruvnet-brain__search_ruvnet"],
                      ["mcp__ruvnet-brain__search_ruvnet"])
    treated = classify_transcript(log, frozenset({"ruvnet-brain"}))
    assert treated["agent_context"] == CLEARED and treated["mcp_calls"] == 0
    # The same transcript WITHOUT the tooling level is a leak (exp-57..60).
    assert classify_transcript(log)["agent_context"] == ENABLED


def test_codex_treatment_call_not_counted(tmp_path):
    ev = {"type": "item.completed", "item": {"type": "mcp_tool_call",
                                             "server": "ruvnet-brain", "tool": "search_ruvnet"}}
    log = tmp_path / "c.log"
    log.write_text(json.dumps({"type": "thread.started"}) + "\n" + json.dumps(ev) + "\n")
    assert classify_transcript(log, frozenset({"ruvnet-brain"}))["mcp_calls"] == 0
    assert classify_transcript(log)["mcp_calls"] == 1
