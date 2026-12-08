"""MCP server exposing the Brazilian soccer knowledge base.

Built on the official Python MCP SDK (``mcp`` >= 2.x, ``MCPServer`` — the
v2 name for what was ``FastMCP`` in v1). Runs over stdio by default:

    python -m soccer_mcp            # or: brazilian-soccer-mcp

Tools mirror the query categories required by TASK.md (match queries,
team queries, player queries, competition queries, statistical analysis)
plus ``nl_query`` for direct natural-language questions and
``dataset_overview`` for discovery. Every tool returns a JSON-serialisable
dict; user-facing errors (unknown team, ambiguous name, ...) come back as
``{"error": ...}`` payloads with candidate lists so an LLM client can
self-correct instead of seeing a protocol-level failure.
"""

from __future__ import annotations

from typing import Any

from mcp.server.mcpserver import MCPServer

from . import queries
from .data_store import SoccerStore, get_store
from .nl_query import nl_query
from .queries import QueryError

INSTRUCTIONS = """Brazilian Soccer Knowledge Graph — query Brazilian club \
football data (Brasileirão/Série A 2003-2023, Copa do Brasil 2012-2021, \
Copa Libertadores 2013-2022, Série B/C, plus a FIFA player database) with \
typed tools.

Guidance for clients:
- Start with dataset_overview() to discover coverage (files, seasons, \
competitions).
- Team names are normalised across datasets: "Palmeiras", "Palmeiras-SP" \
and "Palmeiras - SP" all resolve to the same club. Ambiguous names \
(e.g. bare "Atlético") return candidate lists in the error payload.
- Use search_matches for match lookups, get_team_record/head_to_head for \
team stats, get_standings/competition_summary for league tables, \
search_players/get_player for the FIFA database, nl_query for direct \
natural-language questions.
- Standings and aggregates are calculated from match results; matches \
with unrecorded scores ("NA") are excluded and reported separately. \
Player-level top scorers are not available in the data.
"""


def create_server(store: SoccerStore | None = None) -> MCPServer:
    """Build the MCP server, binding every tool to *store*."""
    store = store if store is not None else get_store()
    server: MCPServer = MCPServer(
        name="brazilian-soccer",
        title="Brazilian Soccer MCP Server",
        description="Knowledge-graph interface over Brazilian soccer "
                    "datasets (matches, teams, players, competitions).",
        instructions=INSTRUCTIONS,
        version="1.0.0",
    )

    def guard(fn, *args, **kwargs) -> dict:
        """Run a query function, converting QueryError into a payload."""
        try:
            return fn(store, *args, **kwargs)
        except QueryError as exc:
            payload: dict[str, Any] = {"error": str(exc)}
            if exc.candidates:
                payload["candidates"] = exc.candidates
            return payload

    # -- discovery ----------------------------------------------------------

    @server.tool()
    def dataset_overview() -> dict:
        """Inventory of the datasets: files, match counts, competitions,
        seasons, team/player coverage and knowledge-graph statistics.
        Call this first to discover what the data covers."""
        return guard(queries.dataset_overview)

    # -- match queries ------------------------------------------------------

    @server.tool()
    def search_matches(team: str | None = None,
                       home_team: str | None = None,
                       away_team: str | None = None,
                       competition: str | None = None,
                       season: int | str | None = None,
                       date_from: str | None = None,
                       date_to: str | None = None,
                       venue: str = "any",
                       finals_only: bool = False,
                       source: str | None = None,
                       limit: int = 100,
                       offset: int = 0,
                       order: str = "asc",
                       include_stats: bool = False) -> dict:
        """Find matches by team, competition, season, date range or venue.

        team: any team (home or away). home_team/away_team: constrain the
        fixture. competition: e.g. "Brasileirão", "Copa do Brasil",
        "Libertadores". season: year. date_from/date_to: ISO dates.
        venue: any|home|away (constrains `team`). finals_only: cup finals
        (Copa do Brasil round 8 / Libertadores final). source: limit to one
        CSV file (e.g. "Brasileirao_Matches.csv" or "cup").
        include_stats adds BR-Football extras (corners, shots, attacks).
        Returns total_count plus a page of matches sorted by date.
        """
        return guard(queries.search_matches, team=team, home_team=home_team,
                     away_team=away_team, competition=competition,
                     season=season, date_from=date_from, date_to=date_to,
                     venue=venue, finals_only=finals_only, source=source,
                     limit=limit, offset=offset, order=order,
                     include_stats=include_stats)

    @server.tool()
    def head_to_head(team_a: str, team_b: str,
                     competition: str | None = None, limit: int = 60) -> dict:
        """All matches between two teams with an aggregated win/draw/loss
        record from team_a's perspective, goals, and the most recent
        meeting. Use for 'compare X and Y', 'X vs Y matches',
        'when did X last play Y'."""
        return guard(queries.head_to_head, team_a, team_b,
                     competition=competition, limit=limit)

    @server.tool()
    def get_last_match(team_a: str, team_b: str) -> dict:
        """The most recent match between two teams in the dataset
        (answers 'When did X last play Y?' and 'what was the score?')."""
        return guard(queries.get_last_match, team_a, team_b)

    # -- team queries -------------------------------------------------------

    @server.tool()
    def get_team_record(team: str,
                        competition: str | None = None,
                        season: int | str | None = None,
                        venue: str = "any",
                        source: str | None = None) -> dict:
        """Win/draw/loss record, goals for/against and win rate for a team.

        venue: any|home|away ('What is Corinthians' home record in 2022?'
        -> venue="home", season=2022). Without a competition filter the
        result also includes a per-competition and per-season breakdown.
        """
        return guard(queries.get_team_record, team, competition=competition,
                     season=season, venue=venue, source=source)

    @server.tool()
    def team_network(team: str) -> dict:
        """Knowledge-graph neighbourhood of a team: competitions played
        (with match counts and seasons), traditional rivals (derby edges)
        and FIFA-dataset players at the club."""
        return guard(queries.team_network, team)

    # -- competition queries --------------------------------------------------

    @server.tool()
    def get_standings(competition: str = "Brasileirão (Série A)",
                      season: int | str | None = None,
                      source: str = "auto") -> dict:
        """League table calculated from match results (3 points per win),
        sorted by points, wins, goal difference. Marks the champion (top)
        and the relegation zone (bottom 4). Season 2003-2011 uses the
        historical file, 2012-2022 Brasileirao_Matches.csv, 2023
        BR-Football-Dataset.csv (avoids double counting overlapping
        sources); source="auto" applies that policy automatically.
        Answers 'Who won the YYYY Brasileirão?' and relegation questions
        (bottom of table)."""
        return guard(queries.standings, competition=competition,
                     season=season, source=source)

    @server.tool()
    def competition_summary(competition: str,
                            season: int | str | None = None) -> dict:
        """Aggregates for a competition (optionally one season): match
        count, total and average goals per match, home/draw/away win
        rates, top teams by goals, and the champion for a Brasileirão
        season. Note: player-level top scorers are not inferable from the
        data (no player-goal records)."""
        return guard(queries.competition_summary, competition, season=season)

    @server.tool()
    def teams_by_goals(competition: str, season: int | str,
                       limit: int = 10) -> dict:
        """Rank teams by goals scored in a competition and season
        ('Which team scored the most goals in Serie A 2023?')."""
        return guard(queries.teams_by_goals, competition, season,
                     limit=limit)

    # -- statistical analysis --------------------------------------------------

    @server.tool()
    def biggest_wins(competition: str | None = None,
                     season: int | str | None = None,
                     source: str | None = None,
                     limit: int = 10) -> dict:
        """Matches with the largest goal margin ('biggest wins',
        'goleadas'), optionally within a competition/season/source."""
        return guard(queries.biggest_wins, competition=competition,
                     season=season, source=source, limit=limit)

    @server.tool()
    def record_rankings(venue: str = "home",
                        competition: str | None = None,
                        season: int | str | None = None,
                        min_matches: int = 10,
                        limit: int = 10) -> dict:
        """Rank teams by win rate at a venue ('Which team has the best
        home/away record?'). min_matches filters out small samples."""
        return guard(queries.record_rankings, venue=venue,
                     competition=competition, season=season,
                     min_matches=min_matches, limit=limit)

    @server.tool()
    def season_comparison(year_a: int | str, year_b: int | str,
                          competition: str = "Brasileirão (Série A)") -> dict:
        """Compare two seasons of one competition: matches, goals,
        average goals, home win rate and champion, plus deltas."""
        return guard(queries.season_comparison, year_a, year_b,
                     competition=competition)

    @server.tool()
    def derby_matches(year: int | str | None = None,
                      derby: str | None = None,
                      limit: int = 200) -> dict:
        """Matches between traditional Brazilian rivals (Fla-Flu, Gre-Nal,
        Clássico dos Milhões, Derby Paulista, Atletiba, ...). Filter by
        year ('all derbies in 2023') or by derby name."""
        return guard(queries.derby_matches, year=year, derby=derby,
                     limit=limit)

    # -- player queries ---------------------------------------------------------

    @server.tool()
    def search_players(nationality: str | None = None,
                       club: str | None = None,
                       position: str | None = None,
                       position_group: str | None = None,
                       min_overall: int | None = None,
                       sort_by: str = "overall",
                       limit: int = 25) -> dict:
        """Search the FIFA player database (18,207 players).

        nationality: e.g. "Brazil"/"Brazilian". club: e.g. "Flamengo",
        "Grêmio" (normalised; note the FIFA v19 dataset lacks unlicensed
        Brazilian clubs such as Flamengo/Palmeiras/Corinthians/São Paulo —
        the response says so). position: exact FIFA code ("ST", "LW",
        "GK", ...) or a word ("forward", "midfielder", ...).
        position_group: GK|DF|MF|FW. sort_by: overall|potential|age|name.
        """
        return guard(queries.search_players, nationality=nationality,
                     club=club, position=position,
                     position_group=position_group,
                     min_overall=min_overall, sort_by=sort_by, limit=limit)

    @server.tool()
    def get_player(name: str) -> dict:
        """Look up one player by name (exact match, else closest
        candidates with a fuzzy-match note). Returns rating, club,
        position, physical data and key attributes."""
        return guard(queries.get_player, name)

    @server.tool()
    def players_at_brazilian_clubs(limit: int = 40) -> dict:
        """FIFA players grouped by Brazilian club with counts, average
        ratings and top player ('Brazilian players at Brazilian clubs').
        Explains which well-known clubs the FIFA dataset does not cover."""
        return guard(queries.players_at_brazilian_clubs, limit=limit)

    # -- natural language -------------------------------------------------------

    @server.tool()
    def ask(question: str) -> dict:
        """Answer a natural-language question about Brazilian soccer
        directly (rule-based router over the same query engine): e.g.
        'Who won the 2019 Brasileirão?', 'When did Flamengo last play
        Corinthians?', 'Show me all derbies in 2023'. Returns the
        formatted answer plus the underlying structured data and intent.
        Prefer the typed tools for complex or multi-part queries."""
        try:
            return nl_query(store, question)
        except QueryError as exc:
            return {"error": str(exc)}

    return server


def main() -> None:
    """Console entry point: run the MCP server over stdio."""
    create_server().run()


if __name__ == "__main__":
    main()