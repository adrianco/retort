"""The MCP server exposing the Brazilian soccer knowledge graph.

Built on the official Python MCP SDK (``mcp`` v2, ``MCPServer``).  Each
capability from the specification is exposed as an MCP tool; tools are thin
wrappers around :mod:`soccer_mcp.queries` and return JSON-serialisable dicts.

Run with::

    python -m soccer_mcp          # stdio transport (default)

or import :func:`create_server` to embed the server in another process.
"""

from __future__ import annotations

from typing import Any

from mcp.server import MCPServer

from . import queries
from .data_store import DataStore, get_store

INSTRUCTIONS = """Brazilian Soccer knowledge graph.

Answers natural-language questions about Brazilian soccer using pre-loaded
datasets: Brasileirão Serie A matches (2012-2023), Copa do Brasil (2012-2023),
Copa Libertadores (2013-2022), extended match statistics (2014-2023),
historical Brasileirão (2003-2019) and the FIFA player database.

Team names are normalised automatically ("Palmeiras", "Palmeiras-SP" and
"SE Palmeiras" all match).  Seasons are given as 4-digit years.  Aggregate
statistics use de-duplicated authoritative records only.

Start with dataset_overview to see what is available, then use search_matches,
head_to_head, team_record, standings, search_players and the statistics tools.
"""


def create_server(store: DataStore | None = None) -> MCPServer:
    """Create the MCPServer with all tools registered."""
    st = store if store is not None else get_store()
    server: MCPServer = MCPServer(
        name="brazilian-soccer-mcp",
        version="1.0.0",
        instructions=INSTRUCTIONS,
    )

    # -- 1. Match queries --------------------------------------------------

    @server.tool()
    def search_matches(
        team: str | None = None,
        opponent: str | None = None,
        competition: str | None = None,
        season: str | None = None,
        date_from: str | None = None,
        date_to: str | None = None,
        limit: int = 100,
    ) -> dict[str, Any]:
        """Search matches by team, opponent, competition, season or date range.

        Examples: team="Flamengo"; team="Flamengo", opponent="Fluminense";
        competition="Copa do Brasil"; season="2023"; date_from="2023-01-01".
        Competition accepts: Brasileirao/Serie A, Copa do Brasil, Libertadores,
        Serie B, Serie C.
        """
        return queries.search_matches(st, team=team, opponent=opponent,
                                      competition=competition, season=season,
                                      date_from=date_from, date_to=date_to, limit=limit)

    @server.tool()
    def head_to_head(team_a: str, team_b: str,
                     competition: str | None = None,
                     season: str | None = None) -> dict[str, Any]:
        """All matches between two teams, newest first, with a win/draw/loss summary."""
        return queries.head_to_head(st, team_a=team_a, team_b=team_b,
                                    competition=competition, season=season)

    @server.tool()
    def last_match_between(team_a: str, team_b: str) -> dict[str, Any]:
        """Most recent match between two teams ("when did X last play Y?")."""
        return queries.last_match_between(st, team_a=team_a, team_b=team_b)

    @server.tool()
    def derby_matches(year: str | None = None,
                      competition: str | None = None) -> dict[str, Any]:
        """Matches between traditional Brazilian rivals (Fla-Flu, Grenal,
        Clássico dos Milhões, ...), optionally filtered by year."""
        return queries.derby_matches(st, year=year, competition=competition)

    @server.tool()
    def competition_finals(competition: str = "Copa do Brasil",
                           season: str | None = None) -> dict[str, Any]:
        """Final-round matches of a competition. Copa do Brasil rounds are
        numbered 1-8 (round 8 = final); Libertadores uses stage='final'."""
        return queries.competition_finals(st, competition=competition, season=season)

    # -- 2. Team queries ---------------------------------------------------

    @server.tool()
    def team_record(team: str, season: str | None = None,
                    competition: str | None = None,
                    venue: str | None = None) -> dict[str, Any]:
        """Win/draw/loss record, goals for/against and win rate for a team.

        venue: "home" or "away" to restrict to one venue (e.g. "What is
        Corinthians' home record in 2022?" -> venue="home", season="2022").
        """
        return queries.team_record(st, team=team, season=season,
                                   competition=competition, venue=venue)

    @server.tool()
    def team_competitions(team: str) -> dict[str, Any]:
        """Competitions a team has played in, with seasons and match counts."""
        return queries.team_competitions(st, team=team)

    @server.tool()
    def top_scorer_team(competition: str = "Brasileirao",
                        season: str | None = None,
                        n: int = 5) -> dict[str, Any]:
        """Teams ranked by goals scored in a competition/season (the datasets
        do not record individual scorers)."""
        return queries.top_scorer_team(st, competition=competition, season=season, n=n)

    # -- 4. Competition queries ---------------------------------------------

    @server.tool()
    def standings(competition: str = "Brasileirao", season: str = "") -> dict[str, Any]:
        """League table calculated from match results (3 pts win, 1 pt draw),
        sorted by points then goal difference. Season is required."""
        return queries.standings(st, competition=competition, season=season)

    @server.tool()
    def compare_seasons(season_a: str, season_b: str,
                        competition: str | None = None) -> dict[str, Any]:
        """Side-by-side aggregate statistics for two seasons."""
        return queries.compare_seasons(st, season_a=season_a, season_b=season_b,
                                       competition=competition)

    # -- 5. Statistical analysis ---------------------------------------------

    @server.tool()
    def average_goals(competition: str | None = None,
                      season: str | None = None) -> dict[str, Any]:
        """Goals per match averages and home/away win rates, optionally for
        one competition or season."""
        return queries.average_goals(st, competition=competition, season=season)

    @server.tool()
    def biggest_wins(competition: str | None = None, season: str | None = None,
                     n: int = 10) -> dict[str, Any]:
        """Matches with the largest goal margin in the dataset."""
        return queries.biggest_wins(st, competition=competition, season=season, n=n)

    @server.tool()
    def best_team_records(venue: str = "home", competition: str | None = None,
                          season: str | None = None, min_matches: int = 5,
                          n: int = 5) -> dict[str, Any]:
        """Teams with the best win rate at a venue ("home" or "away")."""
        return queries.best_team_records(st, venue=venue, competition=competition,
                                         season=season, min_matches=min_matches, n=n)

    # -- 3. Player queries ----------------------------------------------------

    @server.tool()
    def search_players(name: str | None = None, nationality: str | None = None,
                       club: str | None = None, position: str | None = None,
                       min_overall: int | None = None, limit: int = 25) -> dict[str, Any]:
        """Search the FIFA player database by name, nationality, club or
        position. Position accepts a detail ("LW") or family ("FW"/"MF"/"DF"/"GK")."""
        return queries.search_players(st, name=name, nationality=nationality, club=club,
                                      position=position, min_overall=min_overall, limit=limit)

    @server.tool()
    def top_players(nationality: str | None = None, club: str | None = None,
                    n: int = 10) -> dict[str, Any]:
        """Highest-rated players, optionally filtered by nationality or club."""
        return queries.top_players(st, nationality=nationality, club=club, n=n)

    @server.tool()
    def club_player_summary(club: str | None = None, nationality: str | None = None,
                            min_players: int = 1, n: int = 20) -> dict[str, Any]:
        """Per-club player counts and average ratings, optionally restricted
        to one nationality (e.g. Brazilian players at Brazilian clubs)."""
        return queries.club_player_summary(st, club=club, nationality=nationality,
                                           min_players=min_players, n=n)

    # -- Overview --------------------------------------------------------------

    @server.tool()
    def dataset_overview() -> dict[str, Any]:
        """Summary of loaded datasets: files, competitions, seasons, players."""
        return queries.dataset_overview(st)

    return server


def main() -> None:
    """Entry point: run the server over stdio."""
    create_server().run(transport="stdio")


if __name__ == "__main__":
    main()