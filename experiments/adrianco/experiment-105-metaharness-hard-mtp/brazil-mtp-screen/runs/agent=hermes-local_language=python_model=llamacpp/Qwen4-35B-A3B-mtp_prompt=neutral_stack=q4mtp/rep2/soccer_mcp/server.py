"""MCP tool definitions, response formatting and the CLI entry point.

``build_server(store)`` wires the query engine (``soccer_mcp.queries``)
and the knowledge graph (``soccer_mcp.graph``) into an :class:`MCPServer`
with twelve tools and six CSV resources.  ``main`` implements::

    python -m soccer_mcp [--data-dir DIR] [--check]
"""

from __future__ import annotations

import argparse
import json
import sys
from typing import Callable, List, Optional

from soccer_mcp import __version__
from soccer_mcp.graph import KnowledgeGraph
from soccer_mcp.loader import DEFAULT_DATA_DIR, SOURCE_INFO, DataStore
from soccer_mcp.mcp import MCPServer, ToolError
from soccer_mcp.normalize import normalize_team_name
from soccer_mcp.queries import (
    COMPETITION_LABELS,
    QueryError,
    biggest_wins,
    club_report,
    head_to_head,
    iter_matches,
    league_stats,
    player_details,
    search_players,
    standings,
    team_record,
    top_scorers_note,
)

SERVER_NAME = "brazilian-soccer-mcp"

# --------------------------------------------------------------------- arg helpers


def _str(args: dict, key: str, default: Optional[str] = None) -> Optional[str]:
    value = args.get(key, default)
    if value is None:
        return None
    if not isinstance(value, (str, int, float)):
        raise QueryError(f"Argument '{key}' must be a string.")
    return str(value)


def _bool(args: dict, key: str, default: bool = False) -> bool:
    value = args.get(key, default)
    if isinstance(value, str):
        return value.strip().lower() in ("1", "true", "yes", "on")
    return bool(value)


def _int(args: dict, key: str, default: Optional[int] = None) -> Optional[int]:
    value = args.get(key, default)
    if value is None or value == "":
        return default
    try:
        return int(value)
    except (TypeError, ValueError):
        raise QueryError(f"Argument '{key}' must be an integer.")


def _limit(args: dict, default: int = 50, cap: int = 500) -> int:
    value = _int(args, "limit", default)
    if value is None:
        value = default
    return max(1, min(value, cap))


# --------------------------------------------------------------------- formatting


def _fmt_date(match_date) -> str:
    return match_date.strftime("%Y-%m-%d") if match_date else "date unknown"


def _match_line(store: DataStore, m) -> str:
    extras = []
    if m.round:
        extras.append(f"round {m.round}")
    if m.stage:
        extras.append(m.stage)
    if m.season and m.season != "NA":
        extras.append(f"season {m.season}")
    suffix = f" ({', '.join(extras)})" if extras else ""
    label = COMPETITION_LABELS.get(m.competition, m.competition)
    return (f"- {_fmt_date(m.date)}: {store.display_name(m.home_team)} "
            f"{m.score()} {store.display_name(m.away_team)} [{label}]{suffix}")


def _pct(value) -> str:
    return f"{value * 100:.1f}%" if isinstance(value, (int, float)) else "n/a"


def _record_block(record: dict, indent: str = "") -> List[str]:
    o = record["overall"]
    played = record["played"]
    lines = [
        f"{indent}- Matches: {o['matches']}"
        + (f" ({o['unknown_score']} with unknown score excluded)" if o["unknown_score"] else ""),
        f"{indent}- Wins: {o['wins']}, Draws: {o['draws']}, Losses: {o['losses']}",
        f"{indent}- Goals For: {o['goals_for']}, Goals Against: {o['goals_against']}"
        f" (difference {o['goals_for'] - o['goals_against']:+d})",
        f"{indent}- Win rate: {_pct(record['win_rate'])} of {played} decided matches",
    ]
    return lines


# --------------------------------------------------------------------- tool handlers


def _tool_list_data_sources(store: DataStore) -> str:
    summary = store.data_summary()
    lines = ["Provided datasets (all loaded and queryable):", ""]
    for source, info in summary["sources"].items():
        seasons = info.get("seasons")
        season_text = f", seasons {seasons[0]}-{seasons[-1]}" if seasons else ""
        lines.append(f"* {info['file']} — {info['rows']:,} rows{season_text}")
        lines.append(f"    {info['label']}")
        lines.append(f"    {info['description']}")
    totals = summary["totals"]
    lines += [
        "",
        f"Totals: {totals['matches_all_sources']:,} match rows across all sources "
        f"({totals['matches_primary']:,} in the deduplicated primary corpus, "
        f"{totals['matches_extended']:,} extended), {totals['players']:,} players, "
        f"{totals['teams_in_matches']} distinct teams.",
        "",
        top_scorers_note(),
    ]
    return "\n".join(lines)


def _tool_search_matches(store: DataStore, args: dict) -> str:
    team = _str(args, "team")
    opponent = _str(args, "opponent")
    competition = _str(args, "competition")
    season = _str(args, "season")
    date_from = _str(args, "date_from")
    date_to = _str(args, "date_to")
    venue = _str(args, "venue")
    round_ = _str(args, "round")
    stage = _str(args, "stage")
    include_extended = _bool(args, "include_extended")
    limit = _limit(args, default=50)

    matches = iter_matches(
        store, team=team, opponent=opponent, competition=competition, season=season,
        date_from=date_from, date_to=date_to, venue=venue, round=round_, stage=stage,
        include_extended=include_extended,
    )
    if not matches:
        return ("No matches found for the given filters. Tips: team names accept any "
                "dataset variant ('Palmeiras-SP', 'Grêmio'); competitions are "
                "brasileirao / copa_do_brasil / libertadores / serie_a / serie_b / "
                "serie_c; add include_extended=true for the 2014-2023 extended dataset.")

    header = f"Found {len(matches)} matches"
    if len(matches) > limit:
        header += f" (showing first {limit} of {len(matches)}, newest first)"
    lines = [header, ""]
    lines += [_match_line(store, m) for m in matches[:limit]]

    if team and opponent:
        h2h = head_to_head(store, team, opponent, competition=competition,
                           include_extended=include_extended)
        a, b = h2h["team_a"]["name"], h2h["team_b"]["name"]
        lines += [
            "",
            f"Head-to-head in dataset: {a} {h2h['team_a_wins']} wins, "
            f"{b} {h2h['team_b_wins']} wins, {h2h['draws']} draws "
            f"({h2h['total_matches']} meetings total)",
        ]
    return "\n".join(lines)


def _tool_head_to_head(store: DataStore, args: dict) -> str:
    team_a = _str(args, "team_a") or _str(args, "team")
    team_b = _str(args, "team_b") or _str(args, "opponent")
    if not team_a or not team_b:
        raise QueryError("head_to_head requires 'team_a' and 'team_b'.")
    competition = _str(args, "competition")
    include_extended = _bool(args, "include_extended")
    limit = _int(args, "limit", 50)

    h2h = head_to_head(store, team_a, team_b, competition=competition,
                       include_extended=include_extended, limit=limit)
    a, b = h2h["team_a"]["name"], h2h["team_b"]["name"]
    lines = [
        f"{a} vs {b} — {h2h['total_matches']} meetings in the dataset"
        + (" (competition filter applied)" if competition else ""),
        f"Head-to-head: {a} {h2h['team_a_wins']} wins, {b} {h2h['team_b_wins']} wins, "
        f"{h2h['draws']} draws"
        + (f" ({h2h['unknown_score_matches']} with unknown score)"
           if h2h["unknown_score_matches"] else ""),
    ]
    if h2h["by_competition"]:
        lines.append("By competition: " + "; ".join(
            f"{COMPETITION_LABELS.get(c, c)}: {a} {v['team_a_wins']}-{v['team_b_wins']}-{v['draws']} "
            f"({v['matches']} mtgs)"
            for c, v in sorted(h2h["by_competition"].items())
        ))
    if h2h["matches"]:
        lines += ["", "Matches (newest first):"]
        for md in h2h["matches"]:
            lines.append(
                f"- {md['date'] or 'date unknown'}: {md['home_team']} {md['score']} "
                f"{md['away_team']} [{md['competition_label']}]"
                + (f" (round {md['round']})" if md["round"] else "")
                + (f" ({md['stage']})" if md["stage"] else "")
            )
    if h2h["truncated"]:
        lines.append(f"... ({h2h['total_matches'] - len(h2h['matches'])} more meetings not shown)")
    return "\n".join(lines)


def _tool_team_stats(store: DataStore, args: dict) -> str:
    team = _str(args, "team")
    if not team:
        raise QueryError("team_stats requires 'team'.")
    season = _str(args, "season")
    competition = _str(args, "competition")
    venue = _str(args, "venue")
    include_extended = _bool(args, "include_extended")

    record = team_record(store, team, season=season, competition=competition,
                         venue=venue, include_extended=include_extended)
    if record["overall"]["matches"] == 0:
        return (f"No matches found for '{team}' with the given filters. "
                "Team names accept any dataset variant (e.g. 'Corinthians-SP').")

    name = record["team"]["name"]
    filters = record["filters"]
    scope = []
    if filters["competition"]:
        scope.append(", ".join(COMPETITION_LABELS.get(c) or c for c in filters["competition"]))
    else:
        scope.append("all competitions")
    if filters["season"]:
        scope.append(f"season {filters['season']}")
    if filters["venue"]:
        scope.append(f"{filters['venue']} matches only")

    lines = [f"{name} — {' · '.join(scope)}:"]
    lines += _record_block(record)
    if not venue:
        lines.append(f"Home record: {_record_inline(record['home'])}")
        lines.append(f"Away record: {_record_inline(record['away'])}")
    if record["by_competition"] and not filters["competition"]:
        lines.append("By competition: " + "; ".join(
            f"{COMPETITION_LABELS.get(c, c)}: {v['wins']}W {v['draws']}D {v['losses']}L, "
            f"{v['goals_for']}-{v['goals_against']} goals"
            for c, v in sorted(record["by_competition"].items())
        ))
    if len(record["by_season"]) > 1:
        lines.append("By season: " + "; ".join(
            f"{s}: {v['wins']}W {v['draws']}D {v['losses']}L"
            for s, v in record["by_season"].items()
        ))
    return "\n".join(lines)


def _record_inline(bucket: dict) -> str:
    played = bucket["wins"] + bucket["draws"] + bucket["losses"]
    rate = bucket["wins"] / played if played else None
    return (f"{bucket['wins']}W {bucket['draws']}D {bucket['losses']}L, "
            f"{bucket['goals_for']}-{bucket['goals_against']} goals, win rate {_pct(rate)}")


def _tool_standings(store: DataStore, args: dict) -> str:
    season = _str(args, "season")
    if not season:
        raise QueryError("standings requires 'season' (e.g. 2019).")
    competition = _str(args, "competition") or "brasileirao"
    table = standings(store, season, competition)
    if not table["teams"]:
        return (f"No match data found for {table['competition_label']} season {season}. "
                "Native coverage: 2003-2022 (Brasileirão), 2012-2021 (Copa do Brasil), "
                "2013-2022 (Libertadores); extended dataset: 2014-2023.")
    lines = [
        f"{table['season']} {table['competition_label']} — final standings "
        f"(calculated from {table['matches_included']} matches):",
    ]
    relegation_positions = set()
    if table.get("relegation_zone"):
        relegation_positions = set(table["relegation_zone"]["positions"])
    for entry in table["teams"]:
        marker = ""
        if entry["position"] == 1:
            marker = " - Champion"
        elif entry["position"] in relegation_positions:
            marker = " - relegation zone (inferred)"
        lines.append(
            f"{entry['position']:>2}. {entry['team']} - {entry['points']} pts "
            f"({entry['wins']}W, {entry['draws']}D, {entry['losses']}L) "
            f"GF {entry['goals_for']} GA {entry['goals_against']} "
            f"GD {entry['goal_difference']:+d}{marker}"
        )
    lines.append(f"Source: {table['source']}. {table['points_system']}.")
    if relegation_positions:
        lines.append(f"Relegation zone (inferred, bottom four): "
                     f"{', '.join(table['relegation_zone']['teams'])}.")
    if table["matches_with_unknown_score_excluded"]:
        lines.append(f"({table['matches_with_unknown_score_excluded']} matches with "
                     "unparseable scores were excluded.)")
    return "\n".join(lines)


def _tool_league_stats(store: DataStore, args: dict) -> str:
    competition = _str(args, "competition") or "brasileirao"
    season = _str(args, "season")
    include_extended = _bool(args, "include_extended")
    stats = league_stats(store, competition=competition, season=season,
                         include_extended=include_extended)
    if not stats["matches"]:
        return f"No matches found for the given competition/season filters."
    scope = COMPETITION_LABELS.get(competition, competition)
    if season:
        scope += f" {season}"
    lines = [f"{scope} — aggregate statistics:"]
    lines.append(f"- Matches: {stats['matches']}"
                 + (f" ({stats['matches_with_unknown_score']} excluded, unknown score)"
                    if stats["matches_with_unknown_score"] else ""))
    lines.append(f"- Average goals per match: {stats['average_goals_per_match']} "
                 f"(total {stats['total_goals']})")
    lines.append(f"- Home wins: {stats['home_wins']} ({_pct(stats['home_win_rate'])}), "
                 f"draws: {stats['draws']} ({_pct(stats['draw_rate'])}), "
                 f"away wins: {stats['away_wins']} ({_pct(stats['away_win_rate'])})")
    lines.append(f"- Average home goals: {stats['average_home_goals']}, "
                 f"average away goals: {stats['average_away_goals']}")
    lines.append(f"- Scoreless matches: {stats['scoreless_matches']}")
    if stats["highest_scoring_match"]:
        hm = stats["highest_scoring_match"]
        lines.append(f"- Highest-scoring match: {hm['date']} {hm['home_team']} "
                     f"{hm['score']} {hm['away_team']} ({hm['competition_label']})")
    return "\n".join(lines)


def _tool_biggest_wins(store: DataStore, args: dict) -> str:
    competition = _str(args, "competition")
    season = _str(args, "season")
    include_extended = _bool(args, "include_extended")
    limit = _limit(args, default=10, cap=100)
    wins = biggest_wins(store, competition=competition, season=season,
                        limit=limit, include_extended=include_extended)
    if not wins:
        return "No matches with a known decisive score found for those filters."
    lines = ["Biggest victories by goal margin:"]
    for i, w in enumerate(wins, start=1):
        margin = abs((w["home_goals"] or 0) - (w["away_goals"] or 0))
        lines.append(
            f"{i}. {w['date'] or 'date unknown'}: {w['home_team']} {w['score']} "
            f"{w['away_team']} ({w['competition_label']}"
            + (f", {w['season']}" if w["season"] and w["season"] != "NA" else "")
            + f", margin {margin})"
        )
    return "\n".join(lines)


def _tool_search_players(store: DataStore, args: dict) -> str:
    name = _str(args, "name")
    nationality = _str(args, "nationality")
    club = _str(args, "club")
    position = _str(args, "position")
    min_overall = _int(args, "min_overall")
    max_overall = _int(args, "max_overall")
    sort_by = _str(args, "sort_by") or "overall"
    limit = _int(args, "limit", 25)
    if limit is None:
        limit = 25
    limit = max(1, min(limit, 2000))

    players = search_players(
        store, name=name, nationality=nationality, club=club, position=position,
        min_overall=min_overall, max_overall=max_overall, sort_by=sort_by, limit=limit,
    )
    if not players:
        return ("No players found for those filters. Note: the FIFA database covers "
                "FIFA 19; some Brazilian clubs (Flamengo, Palmeiras) are missing due "
                "to licensing. Try nationality='Brazil' or a club like 'Santos'.")

    filters = [f for f in (
        f"name~'{name}'" if name else None,
        f"nationality={nationality}" if nationality else None,
        f"club~'{club}'" if club else None,
        f"position={position}" if position else None,
        f"overall>={min_overall}" if min_overall is not None else None,
        f"overall<={max_overall}" if max_overall is not None else None,
    ) if f]
    header = f"{len(players)} player(s) matching {', '.join(filters) or 'all players'}" \
             f" (sorted by {sort_by}):"
    lines = [header]
    for i, p in enumerate(players, start=1):
        lines.append(
            f"{i}. {p['name']} - Overall: {p['overall']}, Potential: {p['potential']}, "
            f"Position: {p['position']}, Club: {p['club']}, "
            f"Nationality: {p['nationality']}"
            + (f", Age: {p['age']}" if p["age"] is not None else "")
        )
    if len(players) == limit:
        lines.append(f"(showing first {limit}; raise 'limit' for more)")
    return "\n".join(lines)


def _tool_player_details(store: DataStore, args: dict) -> str:
    name = _str(args, "name")
    if not name:
        raise QueryError("player_details requires 'name'.")
    details = player_details(store, name)
    if details is None:
        # Suggest players sharing the first token of the query.
        first = normalize_team_name(name).split(" ")[0] if name else ""
        suggestions = search_players(store, name=first, limit=5) if first else []
        text = f"No player found matching '{name}'."
        if suggestions:
            text += " Did you mean:\n" + "\n".join(
                f"- {p['name']} (Overall {p['overall']}, {p['club']})" for p in suggestions
            )
        else:
            text += (" The FIFA 19 database may not include this player; try "
                     "search_players with a shorter name fragment.")
        return text

    lines = [
        f"{details['name']} (FIFA ID {details['id']})",
        f"- Nationality: {details['nationality']}, Age: {details['age']}",
        f"- Club: {details['club']}, Position: {details['position']}, "
        f"Jersey: {details['jersey_number'] or 'n/a'}",
        f"- Overall: {details['overall']}, Potential: {details['potential']}",
        f"- Height: {details['height']}, Weight: {details['weight']}, "
        f"Preferred foot: {details['preferred_foot']}",
    ]
    if details.get("alternatives"):
        lines.append(f"- Other database matches: {', '.join(details['alternatives'])}")
    ctx = details.get("club_match_context")
    if ctx:
        lines += [
            "",
            f"Cross-file context — {ctx['team']} also appears in the match datasets:",
            f"- {ctx['matches']} matches: {ctx['wins']}W {ctx['draws']}D {ctx['losses']}L, "
            f"goals {ctx['goals_for']}-{ctx['goals_against']}",
        ]
    return "\n".join(lines)


def _tool_club_report(store: DataStore, args: dict) -> str:
    team = _str(args, "team")
    if not team:
        raise QueryError("club_report requires 'team'.")
    report = club_report(store, team)
    name = report["team"]["name"]
    lines = [f"Club report — {name} (cross-file: matches + FIFA players):"]
    o = report["record"]["overall"]
    lines.append(f"Match record (all seasons, primary datasets): {o['matches']} matches, "
                 f"{o['wins']}W {o['draws']}D {o['losses']}L, "
                 f"goals {o['goals_for']}-{o['goals_against']}, "
                 f"win rate {_pct(report['record']['win_rate'])}")
    lines.append(f"Home: {_record_inline(report['record']['home'])}")
    lines.append(f"Away: {_record_inline(report['record']['away'])}")
    if report["competitions"]:
        lines.append("Competitions played: " + "; ".join(
            f"{COMPETITION_LABELS.get(c, c)} ({n})" for c, n in report["competitions"].items()
        ))
    if report["known_name_variants"]:
        variants = ", ".join(v["name"] for v in report["known_name_variants"][:5])
        lines.append(f"Name variants in datasets: {variants}")
    if report["recent_matches"]:
        lines.append("Most recent matches:")
        for m in report["recent_matches"]:
            lines.append(f"- {m['date']}: {m['home_team']} {m['score']} {m['away_team']} "
                         f"[{m['competition_label']}]")
    fp = report["fifa_players"]
    lines.append(f"FIFA-database players at this club: {fp['count']}"
                 + (f" (average overall {fp['average_overall']})" if fp["count"] else ""))
    if fp["top"]:
        for i, p in enumerate(fp["top"], start=1):
            lines.append(f"  {i}. {p['name']} - Overall: {p['overall']}, {p['position']}")
    if fp["note"]:
        lines.append(f"Note: {fp['note']}")
    return "\n".join(lines)


def _tool_graph_query(store: DataStore, graph: KnowledgeGraph, args: dict) -> str:
    subject = _str(args, "subject")
    predicate = _str(args, "predicate")
    obj = _str(args, "object")
    limit = _limit(args, default=100, cap=1000)
    if not (subject or predicate or obj):
        raise QueryError("graph_query requires at least one of subject/predicate/object.")
    edges = graph.graph_query(subject=subject, predicate=predicate, obj=obj, limit=limit)
    if not edges:
        return ("No graph triples matched. Use graph_summary to see node/edge types; "
                "predicates: PLAYS_IN, FACED, PLAYS_FOR, NATIONALITY.")
    lines = [f"{len(edges)} relationship(s)"
             + (" (truncated)" if len(edges) == limit else "") + ":"]
    for e in edges:
        props = ", ".join(f"{k}={v}" for k, v in e["properties"].items()) if e["properties"] else ""
        lines.append(f"- {e['subject']} --{e['predicate']}--> {e['object']}"
                     + (f" {{{props}}}" if props else ""))
    return "\n".join(lines)


def _tool_graph_summary(store: DataStore, graph: KnowledgeGraph, args: dict) -> str:
    summary = graph.summary()
    lines = [
        "Knowledge graph summary:",
        f"- Nodes: {summary['total_nodes']} "
        f"({', '.join(f'{t}: {n}' for t, n in summary['node_types'].items())})",
        f"- Edges: {summary['total_edges']} "
        f"({', '.join(f'{t}: {n}' for t, n in summary['edge_types'].items())})",
        f"- {summary['note']}",
    ]
    return "\n".join(lines)


# --------------------------------------------------------------------- server assembly


def build_server(store: Optional[DataStore] = None) -> MCPServer:
    """Create the MCP server with all tools and resources registered."""
    store = store or DataStore()
    graph = KnowledgeGraph(store)
    server = MCPServer(SERVER_NAME, __version__)

    server.add_tool(
        "list_data_sources",
        "List the provided Brazilian soccer datasets (files, row counts, seasons, "
        "coverage) and global totals.",
        {"type": "object", "properties": {}, "additionalProperties": False},
        lambda args: _tool_list_data_sources(store),
    )
    server.add_tool(
        "search_matches",
        "Search matches by team, opponent, competition, season and date range. "
        "Team names in any dataset variant are normalized ('Palmeiras-SP' = "
        "'Palmeiras'). Returns dated results with scores and competition.",
        {
            "type": "object",
            "properties": {
                "team": {"type": "string", "description": "Team name (any variant)."},
                "opponent": {"type": "string", "description": "Opponent name; with "
                             "'team' returns all meetings between the two."},
                "competition": {"type": "string", "enum": [
                    "brasileirao", "copa_do_brasil", "libertadores",
                    "serie_a", "serie_b", "serie_c", "all"],
                    "description": "'brasileirao' covers the native championship files "
                    "(2003-2022); serie_* come from the extended dataset (2014-2023)."},
                "season": {"type": "string", "description": "Season year, e.g. '2019'."},
                "date_from": {"type": "string", "description": "Inclusive start date "
                              "(YYYY-MM-DD or DD/MM/YYYY)."},
                "date_to": {"type": "string", "description": "Inclusive end date."},
                "venue": {"type": "string", "enum": ["home", "away"],
                          "description": "Restrict to home/away matches of 'team'."},
                "round": {"type": "string", "description": "Match round (Brasileirão "
                          "1-38; Copa do Brasil rounds are numbered 1-8 in the data "
                          "but are not reliably chronological)."},
                "stage": {"type": "string", "description": "Libertadores stage, e.g. "
                          "'group stage', 'round of 16', 'quarterfinals', "
                          "'semifinals', 'final'."},
                "include_extended": {"type": "boolean", "description": "Also search the "
                                   "extended BR-Football-Dataset (2014-2023)."},
                "limit": {"type": "integer", "description": "Max results (default 50)."},
            },
            "additionalProperties": False,
        },
        lambda args: _tool_search_matches(store, args),
    )
    server.add_tool(
        "head_to_head",
        "All meetings between two teams with aggregated wins/draws/losses "
        "(from team_a's perspective) and a per-competition breakdown.",
        {
            "type": "object",
            "properties": {
                "team_a": {"type": "string"}, "team_b": {"type": "string"},
                "competition": {"type": "string"},
                "include_extended": {"type": "boolean"},
                "limit": {"type": "integer", "description": "Max matches to list "
                          "(default 50; totals always cover all meetings)."},
            },
            "required": ["team_a", "team_b"],
            "additionalProperties": False,
        },
        lambda args: _tool_head_to_head(store, args),
    )
    server.add_tool(
        "team_stats",
        "Win/draw/loss record, goals for/against and win rate for a team, "
        "optionally filtered by season, competition or venue, with home/away "
        "splits and per-season/competition breakdowns.",
        {
            "type": "object",
            "properties": {
                "team": {"type": "string"},
                "season": {"type": "string"},
                "competition": {"type": "string"},
                "venue": {"type": "string", "enum": ["home", "away"]},
                "include_extended": {"type": "boolean"},
            },
            "required": ["team"],
            "additionalProperties": False,
        },
        lambda args: _tool_team_stats(store, args),
    )
    server.add_tool(
        "standings",
        "League table for a season computed from match results (3 points per win). "
        "Tie-breakers: points, wins, goal difference, goals for. Falls back to the "
        "extended dataset for seasons like 2023 not covered by the native files.",
        {
            "type": "object",
            "properties": {
                "season": {"type": "string", "description": "Season year, e.g. '2019'."},
                "competition": {"type": "string",
                                "description": "Default 'brasileirao'; also "
                                "copa_do_brasil/libertadores (cup tables are not "
                                "meaningful) or serie_a/b/c (extended)."},
            },
            "required": ["season"],
            "additionalProperties": False,
        },
        lambda args: _tool_standings(store, args),
    )
    server.add_tool(
        "league_stats",
        "Aggregate statistics for a competition (optionally one season): average "
        "goals per match, home/away win rates, draw rate, highest-scoring match.",
        {
            "type": "object",
            "properties": {
                "competition": {"type": "string", "description": "Default 'brasileirao'."},
                "season": {"type": "string"},
                "include_extended": {"type": "boolean"},
            },
            "additionalProperties": False,
        },
        lambda args: _tool_league_stats(store, args),
    )
    server.add_tool(
        "biggest_wins",
        "Matches ranked by goal margin (biggest victories), optionally filtered "
        "by competition and season.",
        {
            "type": "object",
            "properties": {
                "competition": {"type": "string"},
                "season": {"type": "string"},
                "include_extended": {"type": "boolean"},
                "limit": {"type": "integer", "description": "Default 10."},
            },
            "additionalProperties": False,
        },
        lambda args: _tool_biggest_wins(store, args),
    )
    server.add_tool(
        "search_players",
        "Search the FIFA player database by name, nationality, club, position or "
        "rating range. Note: FIFA 19 licensing means some Brazilian clubs "
        "(Flamengo, Palmeiras) have no players in the club field.",
        {
            "type": "object",
            "properties": {
                "name": {"type": "string", "description": "Name fragment (accent-insensitive)."},
                "nationality": {"type": "string", "description": "e.g. 'Brazil'."},
                "club": {"type": "string", "description": "Club name fragment."},
                "position": {"type": "string", "description": "Position code, e.g. 'GK', 'ST', 'LW'."},
                "min_overall": {"type": "integer"},
                "max_overall": {"type": "integer"},
                "sort_by": {"type": "string", "enum": ["overall", "potential", "name", "age", "club"],
                            "description": "Default 'overall' (descending)."},
                "limit": {"type": "integer", "description": "Default 25, max 2000."},
            },
            "additionalProperties": False,
        },
        lambda args: _tool_search_players(store, args),
    )
    server.add_tool(
        "player_details",
        "Full profile for the best-matching player, including cross-file context "
        "when the player's club also appears in the Brazilian match datasets.",
        {
            "type": "object",
            "properties": {"name": {"type": "string"}},
            "required": ["name"],
            "additionalProperties": False,
        },
        lambda args: _tool_player_details(store, args),
    )
    server.add_tool(
        "club_report",
        "Cross-file report for one club: match record (all seasons), competitions "
        "played, name variants across datasets, recent matches, and FIFA-database "
        "players at that club.",
        {
            "type": "object",
            "properties": {"team": {"type": "string"}},
            "required": ["team"],
            "additionalProperties": False,
        },
        lambda args: _tool_club_report(store, args),
    )
    server.add_tool(
        "graph_query",
        "Query the knowledge graph as subject/predicate/object triples. Predicates: "
        "PLAYS_IN (team->competition), FACED (team->team with W/D/L counts), "
        "PLAYS_FOR (player->club/team), NATIONALITY (player->country).",
        {
            "type": "object",
            "properties": {
                "subject": {"type": "string", "description": "Team/club/player/country reference."},
                "predicate": {"type": "string", "enum": ["PLAYS_IN", "FACED", "PLAYS_FOR", "NATIONALITY"]},
                "object": {"type": "string"},
                "limit": {"type": "integer", "description": "Default 100."},
            },
            "additionalProperties": False,
        },
        lambda args: _tool_graph_query(store, graph, args),
    )
    server.add_tool(
        "graph_summary",
        "Counts of node and edge types in the Brazilian soccer knowledge graph.",
        {"type": "object", "properties": {}, "additionalProperties": False},
        lambda args: _tool_graph_summary(store, graph, args),
    )

    # Resources: the raw CSV files.
    for source, info in SOURCE_INFO.items():
        path = store.data_dir / info["file"]
        uri = f"file://{path}"

        def reader(p=path):
            if not p.exists():
                raise ToolError(f"Data file not found: {p}")
            return p.read_text(encoding="utf-8-sig")

        server.add_resource(
            uri, info["file"],
            f"{info['label']} — {info['description']}",
            "text/csv", reader,
        )
    return server


# --------------------------------------------------------------------- CLI


def main(argv: Optional[List[str]] = None) -> int:
    parser = argparse.ArgumentParser(
        prog="soccer-mcp",
        description="MCP server for Brazilian soccer data (stdio JSON-RPC).",
    )
    parser.add_argument("--data-dir", default=str(DEFAULT_DATA_DIR),
                        help="Directory containing the Kaggle CSV files "
                             "(default: %(default)s)")
    parser.add_argument("--check", action="store_true",
                        help="Load the datasets, print a JSON summary and exit "
                             "(verifies the installation).")
    args = parser.parse_args(argv)

    try:
        store = DataStore(args.data_dir)
    except FileNotFoundError as exc:
        print(f"error: data files not found: {exc}", file=sys.stderr)
        return 1

    if args.check:
        print(json.dumps(store.data_summary(), indent=2, ensure_ascii=False))
        return 0

    server = build_server(store)
    server.serve_stdio()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())