"""MCP server for Brazilian soccer data.

Exposes the query layer as MCP tools over stdio. When the official ``mcp``
SDK is installed it uses FastMCP; otherwise a small hand-rolled JSON-RPC
stdio implementation serves the same tools (``initialize``,
``tools/list``, ``tools/call``, ``ping``, ``prompts/list``), so the server
still works with zero third-party dependencies. Both paths dispatch through
:func:`call_tool`, which is what the tests exercise directly.

Run:  python -m brazil_soccer.server   (data dir via BRAZIL_DATA_DIR env,
default ``data/kaggle``)
"""
from __future__ import annotations

import json
import os
import sys
from pathlib import Path

from . import queries as q
from .data import SoccerData
from .nl import answer_question

SERVER_NAME = "brazilian-soccer"
SERVER_VERSION = "1.0.0"

# name -> (description, {param: json-schema type}, handler(data, kwargs)->dict)
def _tools():
    return {
        "search_matches": ("Search matches by team, opponent, competition, season or date range.",
            {"team": "string", "opponent": "string", "competition": "string",
             "season": "integer", "date_from": "string", "date_to": "string", "limit": "integer"},
            lambda d, a: q.search_matches(d, team=a.get("team"), opponent=a.get("opponent"),
                competition=a.get("competition"), season=a.get("season"),
                date_from=a.get("date_from"), date_to=a.get("date_to"), limit=a.get("limit", 50))),
        "head_to_head": ("Head-to-head record and match list between two teams.",
            {"team_a": "string", "team_b": "string", "competition": "string", "limit": "integer"},
            lambda d, a: q.head_to_head(d, a["team_a"], a["team_b"],
                competition=a.get("competition"), limit=a.get("limit", 50))),
        "last_match_between": ("Most recent match between two teams.",
            {"team_a": "string", "team_b": "string", "competition": "string"},
            lambda d, a: q.last_match_between(d, a["team_a"], a["team_b"], a.get("competition"))),
        "team_stats": ("Win/loss/draw and goal record for a team, optionally home/away only.",
            {"team": "string", "competition": "string", "season": "integer",
             "home_only": "boolean", "away_only": "boolean"},
            lambda d, a: q.team_stats(d, a["team"], competition=a.get("competition"),
                season=a.get("season"), home_only=bool(a.get("home_only")), away_only=bool(a.get("away_only")))),
        "team_competitions": ("Competitions a team has played in, with match counts.",
            {"team": "string"}, lambda d, a: q.team_competitions(d, a["team"])),
        "standings": ("League standings calculated from match results for a competition/season.",
            {"competition": "string", "season": "integer", "limit": "integer"},
            lambda d, a: q.standings(d, a["competition"], a["season"], limit=a.get("limit", 20))),
        "competition_stats": ("Averages, win/draw rates and biggest wins for a competition.",
            {"competition": "string", "season": "integer"},
            lambda d, a: q.competition_stats(d, a["competition"], a.get("season"))),
        "best_record": ("Teams with the best home (or away) win rate, minimum 5 matches.",
            {"competition": "string", "season": "integer", "home_only": "boolean"},
            lambda d, a: q.best_record(d, competition=a.get("competition"), season=a.get("season"),
                home_only=a.get("home_only", True))),
        "most_goals_team": ("Teams that scored the most goals in a competition/season.",
            {"competition": "string", "season": "integer"},
            lambda d, a: q.most_goals_team(d, a["competition"], a.get("season"))),
        "finals": ("Final matches for Copa Libertadores (stage=final) or Copa do Brasil (round 8).",
            {"competition": "string", "season": "integer"},
            lambda d, a: q.finals(d, a["competition"], a.get("season"))),
        "derbies": ("Matches between traditional rival pairs.",
            {"season": "integer", "limit": "integer"},
            lambda d, a: q.derbies(d, season=a.get("season"), limit=a.get("limit", 50))),
        "season_comparison": ("Side-by-side competition statistics for two seasons.",
            {"competition": "string", "season_a": "integer", "season_b": "integer"},
            lambda d, a: q.season_comparison(d, a["competition"], a["season_a"], a["season_b"])),
        "search_players": ("Search FIFA player data by name, nationality, club, position or rating.",
            {"name": "string", "nationality": "string", "club": "string",
             "position": "string", "min_overall": "integer", "limit": "integer"},
            lambda d, a: q.search_players(d, name=a.get("name"), nationality=a.get("nationality"),
                club=a.get("club"), position=a.get("position"), min_overall=a.get("min_overall"),
                limit=a.get("limit", 25))),
        "top_players": ("Highest-rated players, optionally filtered by nationality/club/position.",
            {"nationality": "string", "club": "string", "position": "string", "limit": "integer"},
            lambda d, a: q.top_players(d, nationality=a.get("nationality"), club=a.get("club"),
                position=a.get("position"), limit=a.get("limit", 10))),
        "players_by_position": ("Players in a position group (forwards/defenders/midfielders/goalkeepers) at a club.",
            {"club": "string", "group": "string"},
            lambda d, a: q.players_by_position_group(d, a["club"], a.get("group", "forwards"))),
        "answer_question": ("Answer a natural-language question about Brazilian soccer.",
            {"question": "string"}, lambda d, a: answer_question(d, a["question"])),
        "dataset_info": ("Files loaded, match/player counts and per-competition coverage.",
            {}, lambda d, a: {"files_loaded": d.files_loaded, "match_count": len(d.matches),
                "player_count": len(d.players), "competitions": d.competitions()}),
    }


def call_tool(data: SoccerData, name: str, arguments: dict | None = None) -> dict:
    """Dispatch one MCP tool call. Raises KeyError/ValueError with a clear message."""
    tools = _tools()
    if name not in tools:
        raise KeyError(f"Unknown tool: {name}. Available: {', '.join(sorted(tools))}")
    return tools[name][2](data, arguments or {})


def tool_schemas() -> list[dict]:
    schemas = []
    for name, (desc, props, _handler) in _tools().items():
        schemas.append({
            "name": name, "description": desc,
            "inputSchema": {"type": "object",
                            "properties": {k: {"type": v} for k, v in props.items()},
                            "required": []},
        })
    return schemas


def _result(result: dict) -> dict:
    return {"content": [{"type": "text", "text": result.get("text") or json.dumps(result, ensure_ascii=False, default=str)}],
            "structuredContent": result}


def run_sdk(data: SoccerData) -> None:
    from mcp.server.fastmcp import FastMCP

    mcp = FastMCP(SERVER_NAME)

    @mcp.tool()
    def search_matches(team: str | None = None, opponent: str | None = None,
                       competition: str | None = None, season: int | None = None,
                       date_from: str | None = None, date_to: str | None = None,
                       limit: int = 50) -> dict:
        """Search matches by team, opponent, competition, season or date range."""
        return _result(call_tool(data, "search_matches", locals()))

    @mcp.tool()
    def head_to_head(team_a: str, team_b: str, competition: str | None = None, limit: int = 50) -> dict:
        """Head-to-head record and match list between two teams."""
        return _result(call_tool(data, "head_to_head", locals()))

    @mcp.tool()
    def team_stats(team: str, competition: str | None = None, season: int | None = None,
                   home_only: bool = False, away_only: bool = False) -> dict:
        """Win/loss/draw and goal record for a team, optionally home/away only."""
        return _result(call_tool(data, "team_stats", locals()))

    @mcp.tool()
    def standings(competition: str, season: int, limit: int = 20) -> dict:
        """League standings calculated from match results for a competition/season."""
        return _result(call_tool(data, "standings", locals()))

    @mcp.tool()
    def search_players(name: str | None = None, nationality: str | None = None,
                       club: str | None = None, position: str | None = None,
                       min_overall: int | None = None, limit: int = 25) -> dict:
        """Search FIFA player data by name, nationality, club, position or rating."""
        return _result(call_tool(data, "search_players", locals()))

    @mcp.tool()
    def answer_question(question: str) -> dict:
        """Answer a natural-language question about Brazilian soccer."""
        return _result(call_tool(data, "answer_question", locals()))

    @mcp.tool()
    def dataset_info() -> dict:
        """Files loaded, match/player counts and per-competition coverage."""
        return _result(call_tool(data, "dataset_info", {}))

    mcp.run()


def run_stdio_fallback(data: SoccerData) -> None:
    """Minimal MCP JSON-RPC over stdio (newline-delimited)."""
    def send(obj: dict) -> None:
        sys.stdout.write(json.dumps(obj, ensure_ascii=False) + "\n")
        sys.stdout.flush()

    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue
        try:
            msg = json.loads(line)
        except json.JSONDecodeError:
            continue
        mid, method, params = msg.get("id"), msg.get("method"), msg.get("params") or {}
        if method == "initialize":
            send({"jsonrpc": "2.0", "id": mid, "result": {
                "protocolVersion": params.get("protocolVersion", "2024-11-05"),
                "capabilities": {"tools": {}},
                "serverInfo": {"name": SERVER_NAME, "version": SERVER_VERSION}}})
        elif method in ("notifications/initialized", "notifications/cancelled"):
            pass
        elif method == "ping":
            send({"jsonrpc": "2.0", "id": mid, "result": {}})
        elif method == "tools/list":
            send({"jsonrpc": "2.0", "id": mid, "result": {"tools": tool_schemas()}})
        elif method == "tools/call":
            try:
                result = call_tool(data, params.get("name", ""), params.get("arguments") or {})
                send({"jsonrpc": "2.0", "id": mid, "result": _result(result)})
            except Exception as exc:  # noqa: BLE001 - surface as MCP tool error
                send({"jsonrpc": "2.0", "id": mid, "result": {
                    "content": [{"type": "text", "text": str(exc)}], "isError": True}})
        elif method == "prompts/list":
            send({"jsonrpc": "2.0", "id": mid, "result": {"prompts": []}})
        elif mid is not None:
            send({"jsonrpc": "2.0", "id": mid,
                  "error": {"code": -32601, "message": f"Method not found: {method}"}})


def main() -> None:
    data_dir = Path(os.environ.get("BRAZIL_DATA_DIR", "data/kaggle"))
    data = SoccerData.load(data_dir)
    try:
        import mcp  # noqa: F401
    except ImportError:
        run_stdio_fallback(data)
    else:
        try:
            run_sdk(data)
        except ImportError:
            # Installed SDK is a major version without FastMCP (mcp>=2);
            # serve the same tools with the stdio fallback instead.
            run_stdio_fallback(data)


if __name__ == "__main__":
    main()
