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
}

#: Prompt text for a tooling level: tells the agent the tools exist, what they
#: are for, and (user, 2026-12-15) to build ON the RuvNet libraries rather than
#: write a new stand-in. Names the ecosystem, not any task requirement.
TOOLING_PROMPTS: dict[str, str] = {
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
    for n, _ in TOOLING_MCP.values():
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
        if lvl in TOOLING_MCP:
            s = server_for(lvl)
            if s is not None:
                out[lvl] = {k: s[k] for k in ("name", "command", "args", "plugin_version",
                                              "git_commit", "install_path")}
    return out
