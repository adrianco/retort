"""MCP server for Brazilian soccer data (stdio, or --http for streamable HTTP).

Run:  python server.py [--data-dir data/kaggle] [--http 127.0.0.1:8000]
Tools wrap the stdlib query engine in ``soccer.queries``; data is loaded
once lazily on first tool call so startup stays fast.
"""
from __future__ import annotations

import argparse
import json
import os
from functools import lru_cache

from mcp.server.fastmcp import FastMCP

from soccer import SoccerData
from soccer.formatting import (format_averages, format_h2h, format_matches,
                               format_players, format_standings, format_team_stats)
from soccer.queries import (answer_question, best_records, biggest_wins,
                            competition_averages, competitions_for_team, derbies,
                            head_to_head, last_match, most_goals_team,
                            players_by_club, search_matches, search_players,
                            standings, team_stats, top_players)

mcp = FastMCP("brazilian-soccer")


@lru_cache(maxsize=1)
def _data(data_dir: str = "") -> SoccerData:
    return SoccerData(data_dir or os.environ.get("SOCCER_DATA_DIR", "data/kaggle"))


@mcp.tool()
def dataset_info() -> dict:
    """Report how many matches/players loaded from each CSV file."""
    return _data().dataset_info()


@mcp.tool()
def search_matches_tool(team: str | None = None, home_team: str | None = None,
                        away_team: str | None = None, competition: str | None = None,
                        season: int | None = None, start: str | None = None,
                        end: str | None = None, limit: int = 20) -> list[dict]:
    """Find matches by team, competition, season, or date range (YYYY-MM-DD or DD/MM/YYYY)."""
    return [m.to_dict() for m in search_matches(_data(), team=team, home_team=home_team,
                                                away_team=away_team, competition=competition,
                                                season=season, start=start, end=end, limit=limit)]


@mcp.tool()
def head_to_head_tool(team_a: str, team_b: str, competition: str | None = None,
                      season: int | None = None) -> str:
    """Head-to-head record and recent matches between two teams."""
    return format_h2h(head_to_head(_data(), team_a, team_b, competition=competition, season=season))


@mcp.tool()
def team_statistics(team: str, competition: str | None = None, season: int | None = None,
                    home_only: bool = False, away_only: bool = False) -> str:
    """Wins/draws/losses, goals and win rate for a team, optionally home/away only."""
    return format_team_stats(team_stats(_data(), team, competition=competition, season=season,
                                        home_only=home_only, away_only=away_only))


@mcp.tool()
def get_standings(competition: str, season: int, limit: int = 20) -> str:
    """League standings calculated from match results for a competition and season."""
    return format_standings(competition, season, standings(_data(), competition, season, limit=limit))


@mcp.tool()
def biggest_wins_tool(competition: str | None = None, season: int | None = None, limit: int = 10) -> str:
    """Largest-margin victories, optionally filtered by competition/season."""
    return format_matches(biggest_wins(_data(), competition=competition, season=season, limit=limit),
                          title="Biggest victories")


@mcp.tool()
def competition_statistics(competition: str | None = None, season: int | None = None) -> str:
    """Average goals per match and home/away win rates for a competition/season."""
    return format_averages(competition_averages(_data(), competition=competition, season=season))


@mcp.tool()
def best_records_tool(venue: str = "home", competition: str | None = None,
                      season: int | None = None, min_matches: int = 5, limit: int = 10) -> list[dict]:
    """Teams with the best home or away win rates (minimum matches threshold)."""
    return best_records(_data(), venue=venue, competition=competition, season=season,
                        min_matches=min_matches, limit=limit)


@mcp.tool()
def most_goals_teams(competition: str, season: int, limit: int = 10) -> list[dict]:
    """Teams scoring the most goals in a competition and season."""
    return most_goals_team(_data(), competition, season, limit=limit)


@mcp.tool()
def last_match_tool(team_a: str, team_b: str) -> str:
    """The most recent match between two teams."""
    m = last_match(_data(), team_a, team_b)
    return format_matches([m], title=f"Most recent {team_a} vs {team_b}") if m else "No matches found."


@mcp.tool()
def derby_matches(season: int | None = None, competition: str | None = None, limit: int = 20) -> str:
    """Matches between traditional rival pairs (Fla-Flu, Gre-Nal, ...)."""
    return format_matches(derbies(_data(), season=season, competition=competition, limit=limit),
                          title=f"Derbies{f' in {season}' if season else ''}")


@mcp.tool()
def competitions_for_team_tool(team: str) -> dict:
    """Every competition a team appears in, with match counts and seasons."""
    return competitions_for_team(_data(), team)


@mcp.tool()
def search_players_tool(name: str | None = None, nationality: str | None = None,
                        club: str | None = None, position_group: str | None = None,
                        min_overall: int | None = None, limit: int = 20) -> list[dict]:
    """Search FIFA players by name, nationality, club, or position group
    (goalkeeper / defender / midfielder / forward)."""
    return [p.to_dict() for p in search_players(_data(), name=name, nationality=nationality,
                                                club=club, position_group=position_group,
                                                min_overall=min_overall, limit=limit)]


@mcp.tool()
def top_players_tool(nationality: str | None = None, club: str | None = None,
                     position_group: str | None = None, limit: int = 10) -> str:
    """Highest-rated players, optionally filtered by nationality, club or position group."""
    return format_players(top_players(_data(), nationality=nationality, club=club,
                                      position_group=position_group, limit=limit), title="Top-rated players")


@mcp.tool()
def players_by_club_tool(club: str, limit: int = 50) -> str:
    """Players at a club, highest-rated first."""
    return format_players(players_by_club(_data(), club, limit=limit), title=f"Players at {club}")


@mcp.tool()
def ask_question(question: str) -> str:
    """Answer a natural-language question about Brazilian soccer, e.g.
    'Who won the 2019 Brasileirao?', 'Flamengo vs Fluminense', 'Top Brazilian players'."""
    return answer_question(_data(), question)


@mcp.resource("soccer://info")
def info_resource() -> str:
    return json.dumps(_data().dataset_info(), indent=2)


@mcp.resource("soccer://teams")
def teams_resource() -> str:
    return json.dumps(_data().team_keys(), indent=2)


@mcp.prompt()
def soccer_question(question: str) -> str:
    """Guide for answering Brazilian soccer questions with this server."""
    return (f"Answer this Brazilian soccer question using the available tools "
            f"(search_matches_tool, head_to_head_tool, get_standings, team_statistics, "
            f"search_players_tool, top_players_tool, ask_question): {question}")


def main() -> None:
    ap = argparse.ArgumentParser(description="Brazilian Soccer MCP Server")
    ap.add_argument("--data-dir", default="")
    ap.add_argument("--http", metavar="HOST:PORT", help="serve streamable HTTP instead of stdio")
    args = ap.parse_args()
    _data.cache_clear()
    if args.http:
        host, _, port = args.http.partition(":")
        mcp.settings.host, mcp.settings.port = host or "127.0.0.1", int(port or 8000)
        mcp.run(transport="streamable-http")
    else:
        mcp.run()


if __name__ == "__main__":
    main()
