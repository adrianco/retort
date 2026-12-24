"""MCP server over stdio using newline-delimited JSON-RPC 2.0.

Implements the MCP methods clients need to discover and call tools:
``initialize``, ``notifications/initialized``, ``ping``, ``tools/list``
and ``tools/call``. No third-party dependency, so the server runs with
a bare Python interpreter. Transport is plain stdin/stdout (one JSON
object per line); logs go to stderr only.
"""
import json
import sys
import traceback

from . import __version__
from .store import get_default_store
from .tools import ask

TOOLS = [
    {"name": "search_matches", "description": "Search matches by team, opponent, competition, season and/or date range.",
     "inputSchema": {"type": "object", "properties": {
         "team": {"type": "string"}, "opponent": {"type": "string"}, "home_team": {"type": "string"},
         "away_team": {"type": "string"}, "competition": {"type": "string"}, "season": {"type": "integer"},
         "date_from": {"type": "string"}, "date_to": {"type": "string"}, "stage": {"type": "string"},
         "round": {"type": "string"}, "limit": {"type": "integer", "default": 50}}}},
    {"name": "head_to_head", "description": "Head-to-head record and matches between two teams.",
     "inputSchema": {"type": "object", "required": ["team_a", "team_b"], "properties": {
         "team_a": {"type": "string"}, "team_b": {"type": "string"},
         "competition": {"type": "string"}, "season": {"type": "integer"}}}},
    {"name": "team_statistics", "description": "Wins/draws/losses and goals for a team, optionally by season/competition/home or away.",
     "inputSchema": {"type": "object", "required": ["team"], "properties": {
         "team": {"type": "string"}, "season": {"type": "integer"}, "competition": {"type": "string"},
         "home_only": {"type": "boolean"}, "away_only": {"type": "boolean"}}}},
    {"name": "standings", "description": "League standings calculated from match results for a season and competition.",
     "inputSchema": {"type": "object", "properties": {
         "season": {"type": "integer"}, "competition": {"type": "string", "default": "Brasileirão Serie A"},
         "limit": {"type": "integer", "default": 20}}}},
    {"name": "biggest_wins", "description": "Largest-margin victories, optionally filtered.",
     "inputSchema": {"type": "object", "properties": {
         "competition": {"type": "string"}, "season": {"type": "integer"}, "limit": {"type": "integer", "default": 10}}}},
    {"name": "competition_statistics", "description": "Aggregates for a competition/season: goals, averages, win rates.",
     "inputSchema": {"type": "object", "properties": {"competition": {"type": "string"}, "season": {"type": "integer"}}}},
    {"name": "search_players", "description": "Search FIFA players by name, nationality, club and/or position.",
     "inputSchema": {"type": "object", "properties": {
         "name": {"type": "string"}, "nationality": {"type": "string"}, "club": {"type": "string"},
         "position": {"type": "string"}, "min_overall": {"type": "integer"}, "limit": {"type": "integer", "default": 50}}}},
    {"name": "top_players", "description": "Highest-rated players, optionally by nationality, club or position.",
     "inputSchema": {"type": "object", "properties": {
         "nationality": {"type": "string"}, "club": {"type": "string"}, "position": {"type": "string"},
         "limit": {"type": "integer", "default": 10}}}},
    {"name": "players_by_club", "description": "Players at a club (FIFA data), optionally filtered.",
     "inputSchema": {"type": "object", "required": ["club"], "properties": {
         "club": {"type": "string"}, "nationality": {"type": "string"}, "position": {"type": "string"},
         "limit": {"type": "integer", "default": 50}}}},
    {"name": "last_match_between", "description": "Most recent match between two teams.",
     "inputSchema": {"type": "object", "required": ["team_a", "team_b"], "properties": {
         "team_a": {"type": "string"}, "team_b": {"type": "string"}, "competition": {"type": "string"}}}},
    {"name": "competitions_for_team", "description": "Competitions a team appears in, with match counts.",
     "inputSchema": {"type": "object", "required": ["team"], "properties": {"team": {"type": "string"}}}},
    {"name": "derbies", "description": "Traditional derby matches, optionally by season or date range.",
     "inputSchema": {"type": "object", "properties": {
         "season": {"type": "integer"}, "date_from": {"type": "string"}, "date_to": {"type": "string"},
         "limit": {"type": "integer", "default": 50}}}},
    {"name": "compare_seasons", "description": "Compare aggregate statistics between two seasons.",
     "inputSchema": {"type": "object", "required": ["season_a", "season_b"], "properties": {
         "season_a": {"type": "integer"}, "season_b": {"type": "integer"}, "competition": {"type": "string"}}}},
    {"name": "dataset_summary", "description": "Coverage: files loaded, match/player counts, competitions and date range.",
     "inputSchema": {"type": "object", "properties": {}}},
    {"name": "ask", "description": "Answer a natural-language question about Brazilian soccer in formatted text.",
     "inputSchema": {"type": "object", "required": ["question"], "properties": {"question": {"type": "string"}}}},
]

_HANDLERS = {
    "search_matches": lambda s, a: s.search_matches(**_filter_kwargs(a)),
    "head_to_head": lambda s, a: s.head_to_head(a["team_a"], a["team_b"],
                                                 competition=a.get("competition"), season=a.get("season")),
    "team_statistics": lambda s, a: s.team_statistics(a["team"], season=a.get("season"),
                                                      competition=a.get("competition"),
                                                      home_only=a.get("home_only", False),
                                                      away_only=a.get("away_only", False)),
    "standings": lambda s, a: s.standings(season=a.get("season"),
                                          competition=a.get("competition", "Brasileirão Serie A"),
                                          limit=a.get("limit", 20)),
    "biggest_wins": lambda s, a: s.biggest_wins(competition=a.get("competition"),
                                                season=a.get("season"), limit=a.get("limit", 10)),
    "competition_statistics": lambda s, a: s.competition_statistics(competition=a.get("competition"),
                                                                    season=a.get("season")),
    "search_players": lambda s, a: s.search_players(name=a.get("name"), nationality=a.get("nationality"),
                                                    club=a.get("club"), position=a.get("position"),
                                                    min_overall=a.get("min_overall"), limit=a.get("limit", 50)),
    "top_players": lambda s, a: s.top_players(nationality=a.get("nationality"), club=a.get("club"),
                                              position=a.get("position"), limit=a.get("limit", 10)),
    "players_by_club": lambda s, a: s.players_by_club(a["club"], nationality=a.get("nationality"),
                                                      position=a.get("position"), limit=a.get("limit", 50)),
    "last_match_between": lambda s, a: s.last_match_between(a["team_a"], a["team_b"], competition=a.get("competition")),
    "competitions_for_team": lambda s, a: s.competitions_for_team(a["team"]),
    "derbies": lambda s, a: s.derbies(season=a.get("season"), date_from=a.get("date_from"),
                                      date_to=a.get("date_to"), limit=a.get("limit", 50)),
    "compare_seasons": lambda s, a: s.compare_seasons(a["season_a"], a["season_b"], competition=a.get("competition")),
    "dataset_summary": lambda s, a: s.dataset_summary(),
    "ask": lambda s, a: {"answer": ask(s, a["question"])},
}


def _filter_kwargs(a):
    return {k: a[k] for k in ("team", "opponent", "home_team", "away_team", "competition", "season",
                              "date_from", "date_to", "stage", "round", "limit") if k in a}


def call_tool(name, arguments=None, store=None):
    store = store or get_default_store()
    if name not in _HANDLERS:
        raise ValueError(f"Unknown tool: {name}")
    return _HANDLERS[name](store, arguments or {})


def handle_request(request, store=None):
    """Pure dispatch: JSON-RPC request dict -> response dict (or None)."""
    if not isinstance(request, dict) or "method" not in request:
        return None
    method, req_id = request["method"], request.get("id")
    params = request.get("params") or {}
    try:
        if method == "initialize":
            result = {"protocolVersion": params.get("protocolVersion", "2024-11-05"),
                      "capabilities": {"tools": {"listChanged": False}},
                      "serverInfo": {"name": "brazilian-soccer-mcp", "version": __version__}}
        elif method == "ping":
            result = {}
        elif method == "tools/list":
            result = {"tools": TOOLS}
        elif method == "tools/call":
            result = {"content": [{"type": "text", "text": json.dumps(
                call_tool(params.get("name"), params.get("arguments") or {}, store), ensure_ascii=False, indent=2)}]}
        elif method.startswith("notifications/"):
            return None
        else:
            return {"jsonrpc": "2.0", "id": req_id, "error": {"code": -32601, "message": f"Method not found: {method}"}}
    except Exception as exc:  # tool errors become JSON-RPC errors, not crashes
        traceback.print_exc(file=sys.stderr)
        return {"jsonrpc": "2.0", "id": req_id, "error": {"code": -32603, "message": str(exc)}}
    return {"jsonrpc": "2.0", "id": req_id, "result": result} if req_id is not None else None


def serve(store=None, stdin=None, stdout=None):
    store = store or get_default_store()
    for line in (stdin or sys.stdin):
        line = line.strip()
        if not line:
            continue
        try:
            request = json.loads(line)
        except json.JSONDecodeError as exc:
            print(json.dumps({"jsonrpc": "2.0", "id": None,
                              "error": {"code": -32700, "message": str(exc)}}), file=stdout or sys.stdout, flush=True)
            continue
        response = handle_request(request, store=store)
        if response is not None:
            print(json.dumps(response, ensure_ascii=False), file=stdout or sys.stdout, flush=True)


def main():
    serve()


if __name__ == "__main__":
    main()
