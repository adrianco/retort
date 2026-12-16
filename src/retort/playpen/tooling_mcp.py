"""Tooling levels whose treatment is an MCP SERVER given to the agent.

Every agent runs isolated from the host (``local_runner.CLAUDE_AGENT_ISOLATION_ARGS``,
the clean per-run ``CODEX_HOME``, and a Hermes config with no ``mcp_servers``).
A tooling level like ``ruvnet-brain`` adds back exactly ONE named MCP server, the
same way for every harness, so the factor means the same thing on Claude Code,
Codex and Hermes:

* claude-code -- merged into ``--mcp-config`` (still ``--strict-mcp-config``; the
  plugin's hooks and skills are NOT loaded: the treatment is the server's tools
  plus the prompt sentence below, not the plugin's prompt injection).
* codex       -- written as ``[mcp_servers.<name>]`` into the run's clean CODEX_HOME.
* hermes      -- written under ``mcp_servers:`` in the Hermes config before the run,
  and REMOVED before any run whose tooling level does not ask for it.

Added 2026-12-15 so agents on plausibility-from-docs can look up how to fetch and
use ruVector (exp-107: every rung missed R29 because none fetched the pinned dep
and each wrote its own in-crate stand-in instead).
"""
from __future__ import annotations

import json
from pathlib import Path
from typing import Any

#: tooling level -> (MCP server name, installed_plugins.json key of the plugin
#: that ships it). The server name is also its tool prefix (``mcp__<name>__``).
TOOLING_MCP: dict[str, tuple[str, str]] = {
    "ruvnet-brain": ("ruvnet-brain", "ruvnet-brain@ruvnet-brain"),
}

#: Hard-coded (not derived from what is installed) for the same reason as
#: prompt_plugins.TREATMENT_MCP_SERVERS: classifying an archived run must not
#: depend on the host today.
TOOLING_TREATMENT_SERVERS: dict[str, frozenset[str]] = {
    "ruvnet-brain": frozenset({"ruvnet-brain"}),
    "agentdb": frozenset({"agentdb"}),
}

#: Tooling levels whose server is a PINNED npm package run with npx, not a Claude plugin.
#: ``agentdb`` (2026-12-16, exp-113): AgentDB's own MCP server over ONE store per
#: experiment, so every attempt and every model reads the same memory. The store path
#: comes from $RETORT_AGENTDB_PATH, set per attempt by `retort metaharness attempt`.
#: Narrowed to four READ tools: AGENTDB_MCP_ALLOW only ADDS to a profile (agentdb
#: 3.10.1 security/mcp-policy.js), so the narrowing is the readonly profile plus a
#: deny list of every other readonly tool. retort itself writes the judged attempts.
AGENTDB_PACKAGE = "agentdb@3.10.1"
AGENTDB_READ_TOOLS = ("reflexion_retrieve", "agentdb_search", "agentdb_get", "agentdb_list")
_AGENTDB_READONLY = (
    "agentdb_rerank_get", "agentdb_rerank_list", "agentdb_rerank_rank", "agentdb_rerank_inspect",
    "agentdb_wsp_get", "agentdb_wsp_list", "agentdb_neural_get", "agentdb_neural_list",
    "agentdb_neural_predict", "agentdb_capabilities", "agentdb_search", "agentdb_pattern_search",
    "agentdb_pattern_stats", "agentdb_stats", "db_stats", "causal_query", "causal_traverse",
    "learning_explain", "learning_metrics", "learning_predict", "recall_with_certificate",
    "reflexion_retrieve", "skill_search", "agentdb_get", "agentdb_list", "agentdb_pattern_get",
    "agentdb_pattern_list", "skill_get", "skill_list",
)
TOOLING_NPX: dict[str, dict[str, Any]] = {
    "agentdb": {
        "name": "agentdb", "package": AGENTDB_PACKAGE, "path_env": "RETORT_AGENTDB_PATH",
        "env": {"AGENTDB_MCP_PROFILE": "readonly",
                "AGENTDB_MCP_DENY": ",".join(t for t in _AGENTDB_READONLY if t not in AGENTDB_READ_TOOLS)},
    },
}

#: Prompt text for a tooling level: tells the agent the tools exist, what they
#: are for, and (user, 2026-12-15) to build ON the RuvNet libraries rather than
#: write a new stand-in. Names the ecosystem, not any task requirement.
TOOLING_PROMPTS: dict[str, str] = {
    "agentdb": (
        " You have an agentdb MCP server: a shared memory of earlier attempts at this "
        "task, each stored with an independent reviewer's findings. Search it with "
        "reflexion_retrieve or agentdb_search, then read each relevant record in full "
        "with agentdb_get (search results show only a short title)."
    ),
    "ruvnet-brain": (
        " You have a ruvnet-brain MCP server whose search_ruvnet tool is a "
        "source-grounded knowledge base for the RuvNet / rUv open-source "
        "ecosystem (ruVector, RVF, AgentDB, ruflo and related repos). When the "
        "task involves one of those projects, use search_ruvnet to find how to "
        "fetch it (e.g. as a git or registry dependency at the pinned version), "
        "build it and call its API. Leverage and extend ruVector and the other "
        "RuvNet libraries: depend on the real library and add what is missing on "
        "top of it -- do not create a new, separate implementation of something "
        "they already provide."
    ),
}

_REGISTRY = Path.home() / ".claude/plugins/installed_plugins.json"


def server_for(tooling: str | None, registry: Path | None = None) -> dict[str, Any] | None:
    """The MCP server a tooling level adds, resolved from the installed plugin.

    Returns ``{name, command, args, env, plugin_version, git_commit, install_path}``
    or None when the level adds no server. Raises FileNotFoundError when the level
    DOES need a server but the plugin is not installed: running anyway would
    measure the prompt sentence alone.
    """
    if tooling in TOOLING_NPX:
        return _npx_server(tooling)
    if not tooling or tooling not in TOOLING_MCP:
        return None
    name, key = TOOLING_MCP[tooling]
    reg = registry or _REGISTRY
    try:
        data = json.loads(reg.read_text())
    except (OSError, ValueError) as exc:
        raise FileNotFoundError(
            f"tooling {tooling!r} needs the {key} plugin, but {reg} is unreadable: {exc}"
        ) from exc
    entries = (data.get("plugins", data) or {}).get(key) or []
    if not entries:
        raise FileNotFoundError(
            f"tooling {tooling!r} needs the {key} plugin, which is not installed "
            f"(no entry in {reg}).")
    entry = entries[-1]
    root = Path(entry["installPath"])
    mcp_file = root / ".mcp.json"
    try:
        spec = json.loads(mcp_file.read_text())["mcpServers"][name]
    except (OSError, ValueError, KeyError) as exc:
        raise FileNotFoundError(
            f"tooling {tooling!r}: {mcp_file} does not declare server {name!r}") from exc

    def sub(s: str) -> str:
        return s.replace("${CLAUDE_PLUGIN_ROOT}", str(root))

    env = {k: sub(v) for k, v in (spec.get("env") or {}).items()}
    # The server finds its own files via CLAUDE_PLUGIN_ROOT under Claude Code;
    # set it explicitly so Codex and Hermes launch it identically.
    env.setdefault("CLAUDE_PLUGIN_ROOT", str(root))
    return {
        "name": name,
        "command": sub(spec["command"]),
        "args": [sub(a) for a in spec.get("args") or []],
        "env": env,
        "plugin_version": entry.get("version"),
        "git_commit": entry.get("gitCommitSha"),
        "install_path": str(root),
    }


def _npx_server(tooling: str) -> dict[str, Any]:
    import os

    spec = TOOLING_NPX[tooling]
    path = os.environ.get(spec["path_env"])
    if not path:
        raise FileNotFoundError(
            f"tooling {tooling!r} needs ${spec['path_env']} (the experiment's shared store); "
            f"`retort metaharness attempt` sets it. Running without it would give every "
            f"attempt an empty memory.")
    return {
        "name": spec["name"], "command": "npx", "args": ["-y", spec["package"], "mcp", "start"],
        "env": {**spec["env"], "AGENTDB_PATH": path},
        "plugin_version": spec["package"], "git_commit": None, "install_path": None,
    }


def claude_servers(server: dict | None) -> dict[str, dict]:
    """``{name: {command, args, env}}`` for a Claude ``--mcp-config`` block."""
    if server is None:
        return {}
    return {server["name"]: {"command": server["command"], "args": server["args"],
                             "env": server["env"]}}


def _toml_str(s: str) -> str:
    return json.dumps(s)  # a JSON string literal is a valid TOML basic string


def codex_config_toml(server: dict) -> str:
    """The ``config.toml`` a clean CODEX_HOME gets for a tooling server."""
    n = server["name"]
    lines = [
        "# Written by retort for an MCP tooling level; the run's CODEX_HOME is",
        "# otherwise empty (isolation). Do not edit.",
        f"[mcp_servers.{_toml_str(n)}]",
        f"command = {_toml_str(server['command'])}",
        "args = [" + ", ".join(_toml_str(a) for a in server["args"]) + "]",
        # The brain's first search may wait for its local worker to load.
        "startup_timeout_sec = 60",
        "tool_timeout_sec = 180",
    ]
    if server["env"]:
        lines.append(f"[mcp_servers.{_toml_str(n)}.env]")
        lines += [f"{_toml_str(k)} = {_toml_str(v)}" for k, v in server["env"].items()]
    return "\n".join(lines) + "\n"


def set_hermes_mcp(cfg: dict, server: dict | None) -> bool:
    """Make a Hermes config dict carry exactly this run's tooling server.

    Removes every retort-managed server (the TOOLING_MCP names) first, so a
    ``tooling=none`` run after a ``ruvnet-brain`` run is isolated again; leaves any
    server the owner configured by hand alone. Returns True if ``cfg`` changed.
    """
    before = json.dumps(cfg.get("mcp_servers"), sort_keys=True)
    servers = dict(cfg.get("mcp_servers") or {})
    for n in [n for n, _ in TOOLING_MCP.values()] + [v["name"] for v in TOOLING_NPX.values()]:
        servers.pop(n, None)
    if server is not None:
        servers[server["name"]] = {"command": server["command"], "args": server["args"],
                                   "env": server["env"], "timeout": 180}
    if servers:
        cfg["mcp_servers"] = servers
    else:
        cfg.pop("mcp_servers", None)
    return json.dumps(cfg.get("mcp_servers"), sort_keys=True) != before


def provenance(tooling_levels: list[str]) -> dict[str, dict]:
    """{tooling level -> server record} for the MCP tooling levels a design runs."""
    out: dict[str, dict] = {}
    for lvl in sorted(set(tooling_levels)):
        if lvl in TOOLING_NPX:
            spec = TOOLING_NPX[lvl]
            out[lvl] = {"name": spec["name"], "command": "npx", "package": spec["package"],
                        "env": spec["env"], "store_env": spec["path_env"],
                        "store": __import__("os").environ.get(spec["path_env"])}
        elif lvl in TOOLING_MCP:
            s = server_for(lvl)
            if s is not None:
                out[lvl] = {k: s[k] for k in ("name", "command", "args", "plugin_version",
                                              "git_commit", "install_path")}
    return out
