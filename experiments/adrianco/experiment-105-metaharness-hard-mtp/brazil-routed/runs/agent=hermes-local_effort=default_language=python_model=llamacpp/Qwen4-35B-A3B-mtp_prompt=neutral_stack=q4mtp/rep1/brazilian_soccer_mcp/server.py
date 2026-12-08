"""MCP server exposing the Brazilian soccer datasets as tools, resources and prompts.

Run with::

    python -m brazilian_soccer_mcp          # stdio transport (default)
    python -m brazilian_soccer_mcp sse      # SSE transport
    python -m brazilian_soccer_mcp streamable-http

The server is built on the official MCP Python SDK (``mcp`` >= 2.0, where
``FastMCP`` was renamed ``MCPServer``). All tools return JSON-serializable
dicts; domain problems (unknown team, ambiguous name, bad date) are returned
as ``{"error": ..., "suggestions"/"candidates": ...}`` payloads instead of
protocol errors so the connected LLM can self-correct.
"""

from __future__ import annotations

import functools
import json
import sys
from typing import Any

from mcp.server import MCPServer
from mcp.types import PromptMessage, TextContent

from . import __version__
from .normalize import RIVALRIES
from .store import QueryError, SoccerStore

INSTRUCTIONS = """\
Brazilian soccer knowledge base (demo/non-commercial).

Datasets: Brasileirão Série A (2003-2023), Copa do Brasil (2012-2023), Copa
Libertadores (2013-2022), extended match statistics for Série A/B/C and the
Copa do Brasil (2014-2023), and the FIFA player database (18k players).

Guidance for answering questions:
- Team names are normalized: "Palmeiras-SP", "Palmeiras" and "Sociedade
  Esportiva Palmeiras" all resolve to "Palmeiras". Ambiguous names (e.g.
  "Botafogo") resolve to the most prominent club; use a state qualifier
  ("Botafogo (PB)") when you mean a smaller club.
- League tables and season summaries are computed from match results of a
  single authoritative source file per season; the response says which.
- Standings exist only for league competitions (Brasileirão, Série B/C).
  For cup outcomes use find_finals.
- The datasets do not contain individual goal-scorer information, so
  "top scorers" can only be answered at team level (most goals scored).
- Cross-file queries work: player clubs (FIFA) and match results live in
  different files; use search_players + team_record together when needed.
"""


def _guard(fn):
    """Turn QueryError/ValueError into an error payload dict."""

    @functools.wraps(fn)
    def wrapper(*args: Any, **kwargs: Any) -> Any:
        try:
            return fn(*args, **kwargs)
        except QueryError as exc:
            return exc.payload
        except ValueError as exc:
            return {"error": str(exc)}

    return wrapper


def create_server(store: SoccerStore | None = None) -> MCPServer:
    """Build the MCP server around a (shared) SoccerStore instance."""
    if store is None:
        store = SoccerStore()

    server: MCPServer = MCPServer(
        name="brazilian-soccer",
        version=__version__,
        description=(
            "Knowledge-graph interface over Brazilian soccer datasets: "
            "matches, teams, players, competitions and statistics."
        ),
        instructions=INSTRUCTIONS,
    )

    # ------------------------------------------------------------------
    # Metadata tools
    # ------------------------------------------------------------------

    @server.tool(description="List the underlying CSV datasets, their row counts, licenses and sources.")
    @_guard
    def list_datasets() -> dict:
        return store.list_datasets()

    @server.tool(description="List all competitions in the data (Brasileirão, Série B/C, Copa do Brasil, Libertadores) with seasons and sources.")
    @_guard
    def list_competitions() -> dict:
        return store.list_competitions()

    @server.tool(description="Details about one competition: seasons, sources, champions (leagues) or final winners (cups).")
    @_guard
    def competition_info(competition: str) -> dict:
        return store.competition_info(competition)

    # ------------------------------------------------------------------
    # Match tools
    # ------------------------------------------------------------------

    @server.tool(description=(
        "Search matches by team (either side), specific home/away pair, competition, "
        "season and/or date range. Team names accept any dataset spelling "
        "('Palmeiras-SP', 'Sociedade Esportiva Palmeiras', ...)."
    ))
    @_guard
    def search_matches(
        team: str | None = None,
        home: str | None = None,
        away: str | None = None,
        opponent: str | None = None,
        competition: str | None = None,
        season: int | None = None,
        date_from: str | None = None,
        date_to: str | None = None,
        limit: int = 50,
    ) -> dict:
        return store.search_matches(
            team=team, home=home, away=away, opponent=opponent,
            competition=competition, season=season,
            date_from=date_from, date_to=date_to, limit=limit,
        )

    @server.tool(description=(
        "Head-to-head record between two clubs: wins/draws/goals in the dataset, "
        "per-competition breakdown and the most recent meetings."
    ))
    @_guard
    def head_to_head(team_a: str, team_b: str, competition: str | None = None, limit: int = 20) -> dict:
        return store.head_to_head(team_a, team_b, competition=competition, limit=limit)

    @server.tool(description=(
        "Team record: matches, wins, draws, losses, goals for/against, points and "
        "win rate. Filter by season, competition and venue ('home'/'away')."
    ))
    @_guard
    def team_record(
        team: str,
        season: int | None = None,
        competition: str | None = None,
        venue: str | None = None,
    ) -> dict:
        return store.team_record(team, season=season, competition=competition, venue=venue)

    @server.tool(description="List teams appearing in the match data, optionally filtered by competition/season, with match counts.")
    @_guard
    def list_teams(competition: str | None = None, season: int | None = None) -> dict:
        return store.list_teams(competition=competition, season=season)

    @server.tool(description="Which competitions (and seasons) a team has played in, across all match files.")
    @_guard
    def team_competitions(team: str) -> dict:
        return store.team_competitions(team)

    # ------------------------------------------------------------------
    # Competition / standings tools
    # ------------------------------------------------------------------

    @server.tool(description=(
        "League standings for a season, computed from match results "
        "(3 points per win). Defaults to the Brasileirão and its latest season. "
        "League competitions only."
    ))
    @_guard
    def league_table(competition: str = "Brasileirão Série A", season: int | None = None) -> dict:
        return store.league_table(competition, season=season)

    @server.tool(description="Aggregate statistics for one competition-season: goals, averages, win rates, champion/final, biggest win.")
    @_guard
    def season_summary(competition: str, season: int | None = None) -> dict:
        return store.season_summary(competition, season=season)

    @server.tool(description="Compare two seasons of the same competition side by side (matches, goals, win rates, champion).")
    @_guard
    def compare_seasons(competition: str, season_a: int, season_b: int) -> dict:
        return store.compare_seasons(competition, season_a, season_b)

    @server.tool(description=(
        "Cup finals with legs and aggregate winners (Copa do Brasil round 8, "
        "Libertadores 'final' stage)."
    ))
    @_guard
    def find_finals(competition: str, season: int | None = None) -> dict:
        return store.find_finals(competition, season=season)

    # ------------------------------------------------------------------
    # Statistics tools
    # ------------------------------------------------------------------

    @server.tool(description=(
        "Aggregated goal/win statistics: goals per match average, home/draw/away "
        "win rates, highest-scoring match. Optionally per competition, season or date range."
    ))
    @_guard
    def goal_statistics(
        competition: str | None = None,
        season: int | None = None,
        date_from: str | None = None,
        date_to: str | None = None,
    ) -> dict:
        return store.goal_statistics(
            competition=competition, season=season,
            date_from=date_from, date_to=date_to,
        )

    @server.tool(description="Biggest victories (by goal margin) in the dataset, optionally per competition/season.")
    @_guard
    def biggest_wins(competition: str | None = None, season: int | None = None, limit: int = 10) -> dict:
        return store.biggest_wins(competition=competition, season=season, limit=limit)

    @server.tool(description=(
        "Rank teams by their record at a venue: best home or away records. "
        "Metric: win_rate | points | points_per_match | goals_for."
    ))
    @_guard
    def best_records(
        venue: str = "home",
        competition: str | None = None,
        season: int | None = None,
        metric: str = "win_rate",
        min_matches: int = 10,
        limit: int = 10,
    ) -> dict:
        return store.best_records(
            venue=venue, competition=competition, season=season,
            metric=metric, min_matches=min_matches, limit=limit,
        )

    # ------------------------------------------------------------------
    # Player tools
    # ------------------------------------------------------------------

    @server.tool(description=(
        "Search the FIFA player database by name fragment, nationality, club, "
        "position and overall rating range. Sorted by rating by default."
    ))
    @_guard
    def search_players(
        name: str | None = None,
        nationality: str | None = None,
        club: str | None = None,
        position: str | None = None,
        min_overall: int | None = None,
        max_overall: int | None = None,
        sort_by: str = "overall",
        limit: int = 25,
    ) -> dict:
        return store.search_players(
            name=name, nationality=nationality, club=club, position=position,
            min_overall=min_overall, max_overall=max_overall,
            sort_by=sort_by, limit=limit,
        )

    @server.tool(description="Full player card (ratings, attributes, club, nationality) for one player by name.")
    @_guard
    def get_player(name: str) -> dict:
        return store.get_player(name)

    @server.tool(description="Highest-rated players, optionally filtered by nationality, club or position.")
    @_guard
    def top_players(
        nationality: str | None = None,
        club: str | None = None,
        position: str | None = None,
        limit: int = 10,
    ) -> dict:
        return store.top_players(nationality=nationality, club=club, position=position, limit=limit)

    @server.tool(description=(
        "Players grouped by Brazilian club (club names resolved against the "
        "Brazilian club alias map), with counts and average ratings."
    ))
    @_guard
    def players_at_brazilian_clubs(nationality: str | None = None) -> dict:
        return store.players_at_brazilian_clubs(nationality=nationality)

    # ------------------------------------------------------------------
    # Rivalry tools
    # ------------------------------------------------------------------

    @server.tool(description="List the traditional Brazilian rivalries (derbies) known to the server.")
    @_guard
    def list_rivalries() -> dict:
        return store.list_rivalries()

    @server.tool(description=(
        "Matches between traditional rivals (Fla-Flu, Gre-Nal, Derby Paulista, ...), "
        "optionally filtered by rivalry, season or competition."
    ))
    @_guard
    def derby_matches(
        rivalry: str | None = None,
        season: int | None = None,
        competition: str | None = None,
        limit: int = 100,
    ) -> dict:
        return store.derby_matches(rivalry=rivalry, season=season, competition=competition, limit=limit)

    # ------------------------------------------------------------------
    # Resources
    # ------------------------------------------------------------------

    @server.resource(
        "brasileirao://datasets",
        name="Dataset catalog",
        description="The CSV datasets backing this server, with sources and licenses.",
        mime_type="application/json",
    )
    def datasets_resource() -> str:
        return json.dumps(store.list_datasets(), indent=2, ensure_ascii=False)

    @server.resource(
        "brasileirao://teams",
        name="Canonical team names",
        description="Canonical team labels the server resolves user queries to.",
        mime_type="application/json",
    )
    def teams_resource() -> str:
        teams = sorted(store.major_labels)
        return json.dumps({"major_clubs": teams}, indent=2, ensure_ascii=False)

    @server.resource(
        "brasileirao://rivalries",
        name="Traditional rivalries",
        description="The derby pairings used by the derby_matches tool.",
        mime_type="application/json",
    )
    def rivalries_resource() -> str:
        return json.dumps(
            {
                "rivalries": [
                    {"team_a": r.team_a, "team_b": r.team_b, "name": r.name, "region": r.region}
                    for r in RIVALRIES
                ]
            },
            indent=2,
            ensure_ascii=False,
        )

    # ------------------------------------------------------------------
    # Prompt
    # ------------------------------------------------------------------

    @server.prompt(
        name="answer_brazilian_soccer_question",
        description="Template for answering a natural-language question about Brazilian soccer with this server's tools.",
    )
    def soccer_question_prompt(question: str) -> list[PromptMessage]:
        text = (
            f"Question: {question}\n\n"
            "Answer using the brazilian-soccer MCP tools. Guidelines:\n"
            "- Use search_matches / head_to_head / team_record for match and team questions.\n"
            "- Use league_table / season_summary / compare_seasons for competition questions.\n"
            "- Use search_players / get_player / top_players for player questions.\n"
            "- Use goal_statistics / biggest_wins / best_records for statistical questions.\n"
            "- Team names are accent- and suffix-insensitive; ambiguous names return candidates.\n"
            "- Cite the season/competition and source file when the data is partial or computed.\n"
            "- If a tool returns an 'error' payload with suggestions, retry with the suggested names."
        )
        return [PromptMessage(role="user", content=TextContent(type="text", text=text))]

    return server


def main(argv: list[str] | None = None) -> None:
    """Entry point: run the MCP server (stdio by default)."""
    args = list(sys.argv[1:] if argv is None else argv)
    transport = args[0] if args else "stdio"
    if transport not in ("stdio", "sse", "streamable-http"):
        print(f"Unknown transport '{transport}'. Use stdio | sse | streamable-http.", file=sys.stderr)
        raise SystemExit(2)
    server = create_server()
    server.run(transport)  # type: ignore[arg-type]


if __name__ == "__main__":
    main()