"""Minimal MCP server over stdio (newline-delimited JSON-RPC 2.0).

Implements the MCP methods needed for tool use: ``initialize``, ``ping``,
``tools/list`` and ``tools/call``. Tools wrap the Dataset queries and the
natural-language ``ask`` entry point. Only the Python standard library is used.
"""

from __future__ import annotations

import json
import sys
from datetime import date
from typing import Any, Callable, TextIO

from . import __version__
from .dataset import Dataset, UnknownEntityError
from .nl import ask
from .normalize import parse_date
from .render import (
    format_clubs,
    format_head_to_head,
    format_matches,
    format_players,
    format_ranking,
    format_season_stats,
    format_standings,
    format_team_record,
)

PROTOCOL_VERSION = "2024-11-05"
SERVER_INFO = {"name": "brazilian-soccer-mcp", "version": __version__}

_STR = {"type": "string"}
_INT = {"type": "integer"}
_DATE = {"type": "string", "description": "YYYY-MM-DD, DD/MM/YYYY or ISO datetime"}
_VENUE = {"type": "string", "enum": ["any", "home", "away"]}
_COMPETITION = {"type": "string", "description": "Brasileirão, Copa do Brasil, Copa Libertadores (or Série B/C)"}


def _tool(name: str, description: str, properties: dict, required: list[str] | None = None) -> dict:
    return {
        "name": name,
        "description": description,
        "inputSchema": {"type": "object", "properties": properties, "required": required or []},
    }


TOOLS = [
    _tool("ask", "Answer a natural-language question about Brazilian soccer data.",
          {"question": _STR}, ["question"]),
    _tool("search_matches", "Find matches by team, opponent, competition, season, dates and venue.",
          {"team": _STR, "opponent": _STR, "competition": _COMPETITION, "season": _INT,
           "start_date": _DATE, "end_date": _DATE, "venue": _VENUE, "limit": _INT}),
    _tool("team_record", "Win/draw/loss record, goals and win rate for a team.",
          {"team": _STR, "season": _INT, "competition": _COMPETITION, "venue": _VENUE}, ["team"]),
    _tool("head_to_head", "Head-to-head record between two teams.",
          {"team_a": _STR, "team_b": _STR, "competition": _COMPETITION, "season": _INT},
          ["team_a", "team_b"]),
    _tool("standings", "League table calculated from match results for a competition and season.",
          {"competition": _COMPETITION, "season": _INT}, ["competition", "season"]),
    _tool("season_stats", "Aggregate statistics (goals per match, home/draw/away rates).",
          {"season": _INT, "competition": _COMPETITION}),
    _tool("biggest_wins", "Largest winning margins in the dataset.",
          {"season": _INT, "competition": _COMPETITION, "limit": _INT}),
    _tool("rank_teams", "Teams ranked by win rate at home, away or overall.",
          {"venue": _VENUE, "season": _INT, "competition": _COMPETITION, "min_matches": _INT,
           "limit": _INT}),
    _tool("search_players", "Search FIFA player data by name, nationality, club, position or rating.",
          {"name": _STR, "nationality": _STR, "club": _STR,
           "position": {"type": "string", "description": "Position code (e.g. ST) or group: goalkeeper, defender, midfielder, forward"},
           "min_overall": _INT, "sort_by": {"type": "string", "enum": ["overall", "potential", "age", "name"]},
           "limit": _INT}),
    _tool("players_by_club", "Clubs ranked by number of players (optionally of one nationality).",
          {"nationality": _STR, "limit": _INT}),
]


class ToolError(Exception):
    """Invalid tool arguments reported back to the client as a tool error."""


def _text(content: str) -> dict:
    return {"content": [{"type": "text", "text": content}], "isError": False}


def _opt_date(args: dict, key: str) -> date | None:
    value = args.get(key)
    if value in (None, ""):
        return None
    try:
        return parse_date(str(value))
    except ValueError as exc:
        raise ToolError(str(exc)) from exc


def _require(args: dict, key: str) -> Any:
    value = args.get(key)
    if value in (None, ""):
        raise ToolError(f"'{key}' is required")
    return value


def _int(args: dict, key: str, default: int | None = None) -> int | None:
    value = args.get(key, default)
    if value is None:
        return None
    if isinstance(value, bool) or not isinstance(value, (int, float, str)):
        raise ToolError(f"'{key}' must be an integer")
    try:
        return int(value)
    except ValueError as exc:
        raise ToolError(f"'{key}' must be an integer") from exc


def _tool_ask(ds: Dataset, a: dict) -> str:
    return ask(ds, str(_require(a, "question")))


def _tool_search_matches(ds: Dataset, a: dict) -> str:
    limit = _int(a, "limit", 20)
    matches = ds.search_matches(
        team=a.get("team") or None, opponent=a.get("opponent") or None,
        competition=a.get("competition") or None, season=_int(a, "season"),
        start=_opt_date(a, "start_date"), end=_opt_date(a, "end_date"),
        venue=a.get("venue") or "any",
    )
    return format_matches(matches[:limit], total=len(matches))


def _tool_team_record(ds: Dataset, a: dict) -> str:
    record = ds.team_record(str(_require(a, "team")), season=_int(a, "season"),
                            competition=a.get("competition") or None, venue=a.get("venue") or "any")
    return format_team_record(record)


def _tool_head_to_head(ds: Dataset, a: dict) -> str:
    h2h = ds.head_to_head(str(_require(a, "team_a")), str(_require(a, "team_b")),
                          competition=a.get("competition") or None, season=_int(a, "season"))
    return format_head_to_head(h2h)


def _tool_standings(ds: Dataset, a: dict) -> str:
    competition = str(_require(a, "competition"))
    season = _int(a, "season")
    if season is None:
        raise ToolError("'season' is required")
    return format_standings(ds.standings(competition, season), competition, season)


def _tool_season_stats(ds: Dataset, a: dict) -> str:
    season = _int(a, "season")
    competition = a.get("competition") or None
    label = " ".join(filter(None, [competition or "all competitions", str(season or "all seasons")]))
    return format_season_stats(ds.season_stats(season=season, competition=competition), label)


def _tool_biggest_wins(ds: Dataset, a: dict) -> str:
    matches = ds.biggest_wins(season=_int(a, "season"), competition=a.get("competition") or None,
                              limit=_int(a, "limit", 5))
    return "Biggest wins in dataset:\n" + format_matches(matches)


def _tool_rank_teams(ds: Dataset, a: dict) -> str:
    venue = a.get("venue") or "any"
    ranking = ds.rank_teams(venue=venue, season=_int(a, "season"),
                            competition=a.get("competition") or None,
                            min_matches=_int(a, "min_matches", 5), limit=_int(a, "limit", 10))
    return format_ranking(ranking, f"{venue} win rate")


def _tool_search_players(ds: Dataset, a: dict) -> str:
    players = ds.search_players(
        name=a.get("name") or None, nationality=a.get("nationality") or None,
        club=a.get("club") or None, position=a.get("position") or None,
        min_overall=_int(a, "min_overall"), sort_by=a.get("sort_by") or "overall",
        limit=_int(a, "limit", 20),
    )
    return format_players(players)


def _tool_players_by_club(ds: Dataset, a: dict) -> str:
    rows = ds.players_by_club(nationality=a.get("nationality") or None, limit=_int(a, "limit", 10))
    return format_clubs(rows, a.get("nationality") or "all")


HANDLERS: dict[str, Callable[[Dataset, dict], str]] = {
    "ask": _tool_ask,
    "search_matches": _tool_search_matches,
    "team_record": _tool_team_record,
    "head_to_head": _tool_head_to_head,
    "standings": _tool_standings,
    "season_stats": _tool_season_stats,
    "biggest_wins": _tool_biggest_wins,
    "rank_teams": _tool_rank_teams,
    "search_players": _tool_search_players,
    "players_by_club": _tool_players_by_club,
}


def call_tool(ds: Dataset, name: str, arguments: dict) -> dict:
    handler = HANDLERS.get(name)
    try:
        if handler is None:
            raise ToolError(f"Unknown tool: {name}")
        return _text(handler(ds, arguments or {}))
    except (ToolError, UnknownEntityError, ValueError) as exc:
        return {"content": [{"type": "text", "text": str(exc)}], "isError": True}


def _error(req_id: Any, code: int, message: str) -> dict:
    return {"jsonrpc": "2.0", "id": req_id, "error": {"code": code, "message": message}}


def handle_message(ds: Dataset, message: dict) -> dict | None:
    """Process one decoded JSON-RPC message. Returns a response, or None for notifications."""
    if not isinstance(message, dict):
        return _error(None, -32600, "Invalid Request")
    req_id = message.get("id")
    method = message.get("method")
    if method is None:
        return None  # a response from the client; nothing to do
    is_notification = "id" not in message
    params = message.get("params") or {}

    if method == "initialize":
        result: Any = {
            "protocolVersion": PROTOCOL_VERSION,
            "capabilities": {"tools": {}},
            "serverInfo": SERVER_INFO,
        }
    elif method == "ping":
        result = {}
    elif method == "tools/list":
        result = {"tools": TOOLS}
    elif method == "tools/call":
        name = params.get("name")
        if not isinstance(name, str):
            return _error(req_id, -32602, "Missing tool name")
        result = call_tool(ds, name, params.get("arguments") or {})
    elif method.startswith("notifications/"):
        return None
    else:
        return None if is_notification else _error(req_id, -32601, f"Method not found: {method}")

    if is_notification:
        return None
    return {"jsonrpc": "2.0", "id": req_id, "result": result}


def serve(ds: Dataset, stdin: TextIO = sys.stdin, stdout: TextIO = sys.stdout) -> None:
    """Run the request loop until stdin closes."""
    for line in stdin:
        line = line.strip()
        if not line:
            continue
        try:
            message = json.loads(line)
        except json.JSONDecodeError:
            response: dict | None = _error(None, -32700, "Parse error")
        else:
            response = handle_message(ds, message)
        if response is not None:
            stdout.write(json.dumps(response, ensure_ascii=False) + "\n")
            stdout.flush()
