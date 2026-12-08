"""Query engine for the Brazilian Soccer MCP server.

Every capability required by TASK.md is implemented here as a pure function
over a :class:`~soccer_mcp.data_store.SoccerStore`:

* match queries  — by team, date range, competition, season, venue, finals
* team queries   — records (W/D/L, goals, win rate), per-competition
  breakdowns, head-to-head, last match, team network
* player queries — name search, nationality/club/position filters, ratings
* competition queries — calculated league standings, summaries, top teams
  by goals, cup finals / Libertadores stages
* statistics     — goals per match, home/away win rates, biggest wins,
  home/away record rankings, season comparison

All functions return plain JSON-serialisable dicts so the MCP layer can
hand them straight to a client. Query costs are milliseconds because the
store pre-indexes matches by team/season/competition.
"""

from __future__ import annotations

from collections import defaultdict
from datetime import date
from typing import Iterable

from .data_store import (
    POSITION_GROUPS,
    _POSITION_GROUP_ALIASES,
    Match,
    Player,
    SoccerStore,
)
from .normalization import (
    BRAZILIAN_CLUB_IDS,
    COMPETITION_BRASILEIRAO,
    COMPETITION_COPA_DO_BRASIL,
    COMPETITION_LIBERTADORES,
    DERBIES,
    TeamMatch,
    normalize_competition,
    normalize_text,
    parse_date,
)

# Friendly aliases accepted for the ``source`` parameter.
SOURCE_ALIASES = {
    "brasileirao": "Brasileirao_Matches.csv",
    "brasileirao_matches": "Brasileirao_Matches.csv",
    "cup": "Brazilian_Cup_Matches.csv",
    "copa": "Brazilian_Cup_Matches.csv",
    "brazilian_cup": "Brazilian_Cup_Matches.csv",
    "libertadores": "Libertadores_Matches.csv",
    "brfootball": "BR-Football-Dataset.csv",
    "br-football": "BR-Football-Dataset.csv",
    "extended": "BR-Football-Dataset.csv",
    "historical": "novo_campeonato_brasileiro.csv",
    "novo": "novo_campeonato_brasileiro.csv",
}

# Round number of the Copa do Brasil final in Brazilian_Cup_Matches.csv.
CUP_FINAL_ROUND = "8"

_NATIONALITY_ALIASES = {
    "brazilian": "brazil",
    "brasileiro": "brazil",
    "brasileiros": "brazil",
    "brazil": "brazil",
    "brasil": "brazil",
}


class QueryError(ValueError):
    """User-facing query problem (unknown team, bad filter, ...)."""

    def __init__(self, message: str, candidates: list | None = None):
        super().__init__(message)
        self.candidates = candidates or []


# ---------------------------------------------------------------------------
# helpers
# ---------------------------------------------------------------------------

def _resolve_team(store: SoccerStore, query: str | None,
                 arg_name: str = "team") -> TeamMatch:
    if not query:
        raise QueryError(f"{arg_name} is required")
    match = store.registry.resolve(query)
    if match is None:
        raise QueryError(f"Unknown team: {query!r}. Try dataset_overview() "
                         f"or search_matches() to discover team names.")
    if not match.exact:
        options = ", ".join(f"{display} ({cid})"
                            for cid, display in match.candidates)
        raise QueryError(
            f"Ambiguous team name {query!r}. Candidates: {options}",
            candidates=[{"id": c, "display": d} for c, d in match.candidates])
    return match


def _resolve_competition(store: SoccerStore, query: str | None) -> str | None:
    if not query:
        return None
    canon = normalize_competition(query)
    if canon:
        return canon
    # unknown competition string: keep it, the filter will simply match nothing
    raise QueryError(f"Unknown competition: {query!r}. Known competitions: "
                     f"Brasileirão (Série A), Copa do Brasil, "
                     f"Copa Libertadores, Série B, Série C")


def _resolve_source(query: str | None) -> str | None:
    if not query or query.lower() in {"auto", "all", "any", "*"}:
        return None
    key = normalize_text(query).replace(" ", "_")
    if key in SOURCE_ALIASES:
        return SOURCE_ALIASES[key]
    for name in ("Brasileirao_Matches.csv", "Brazilian_Cup_Matches.csv",
                 "Libertadores_Matches.csv", "BR-Football-Dataset.csv",
                 "novo_campeonato_brasileiro.csv"):
        if query.lower() in name.lower():
            return name
    raise QueryError(f"Unknown source: {query!r}")


def _is_final(match: Match) -> bool:
    if match.competition == COMPETITION_COPA_DO_BRASIL:
        return match.round == CUP_FINAL_ROUND
    if match.competition == COMPETITION_LIBERTADORES:
        return (match.stage or "").lower() == "final"
    return False


def filter_indices(store: SoccerStore, *, team_id: str | None = None,
                   home_id: str | None = None, away_id: str | None = None,
                   competition: str | None = None, season: int | None = None,
                   date_from: date | None = None, date_to: date | None = None,
                   source: str | None = None, finals_only: bool = False,
                   venue: str = "any") -> list[int]:
    """Apply all match filters and return matching match indices.

    ``venue`` is 'any' | 'home' | 'away' and constrains the *focal* team
    (team_id/home_id/away_id) to that venue.
    """
    candidates: Iterable[int] = range(len(store.matches))
    if team_id is not None:
        candidates = store.by_team.get(team_id, ())
    if competition is not None:
        comp_set = set(store.by_competition.get(competition, ()))
        candidates = (i for i in candidates if i in comp_set)
    if season is not None:
        season_set = set(store.by_season.get(season, ()))
        candidates = (i for i in candidates if i in season_set)

    out: list[int] = []
    for i in candidates:
        m = store.matches[i]
        if m.home_id == m.away_id:
            # corrupted source rows listing the same club on both sides
            # (Bragantino-PA vs Bragantino-PA, 2019) — excluded everywhere
            continue
        if source is not None and m.source != source:
            continue
        if home_id is not None and m.home_id != home_id:
            continue
        if away_id is not None and m.away_id != away_id:
            continue
        if team_id is not None:
            if venue == "home" and m.home_id != team_id:
                continue
            if venue == "away" and m.away_id != team_id:
                continue
        if date_from is not None and (m.date is None or m.date < date_from):
            continue
        if date_to is not None and (m.date is None or m.date > date_to):
            continue
        if finals_only and not _is_final(m):
            continue
        out.append(i)
    return out


def serialize_match(m: Match, include_stats: bool = False) -> dict:
    d = {
        "id": m.match_id,
        "date": m.date.isoformat() if m.date else None,
        "time": m.time,
        "competition": m.competition,
        "season": m.season,
        "round": m.round,
        "stage": m.stage,
        "home_team": m.home_display,
        "away_team": m.away_display,
        "home_team_raw": m.home_raw,
        "away_team_raw": m.away_raw,
        "home_goals": m.home_goals,
        "away_goals": m.away_goals,
        "score": m.score(),
        "outcome": m.outcome(),
        "venue": m.venue,
        "source": m.source,
    }
    if include_stats and m.stats:
        d["stats"] = m.stats
    return d


def _sort_key(m: Match):
    # undated matches sort last
    return (m.date is None, m.date or date.min, m.match_id)


def _sort_matches(matches: list[Match], reverse: bool = False) -> list[Match]:
    """Sort matches by date; undated matches always go last (both orders)."""
    dated = [m for m in matches if m.date is not None]
    undated = [m for m in matches if m.date is None]
    dated.sort(key=_sort_key, reverse=reverse)
    undated.sort(key=_sort_key)
    return dated + undated


def _brasileirao_primary_source(season: int | None) -> str | None:
    """Which file is the source of truth for a Brasileirão season.

    The datasets overlap (BR-Football-Dataset covers 2014-2023, the
    historical file covers 2003-2019), so aggregates pick one file per
    season to avoid double counting.
    """
    if season is None:
        return None
    if 2012 <= season <= 2022:
        return "Brasileirao_Matches.csv"
    if 2003 <= season <= 2011:
        return "novo_campeonato_brasileiro.csv"
    if season >= 2023:
        return "BR-Football-Dataset.csv"
    return None


CUP_DEDICATED_SOURCE = "Brazilian_Cup_Matches.csv"


def _primary_source_for(competition: str, season: int | None,
                        sources: set[str]) -> str | None:
    """The file that is the source of truth for one (competition, season)."""
    if competition == COMPETITION_BRASILEIRAO:
        primary = _brasileirao_primary_source(season)
        if primary in sources:
            return primary
        return None
    if competition == COMPETITION_COPA_DO_BRASIL:
        if CUP_DEDICATED_SOURCE in sources:
            return CUP_DEDICATED_SOURCE
    return None


def dedupe_indices(store: SoccerStore, idx: list[int]) -> list[int]:
    """Drop cross-file duplicates of the same match.

    The datasets overlap: BR-Football-Dataset re-lists many matches that
    also appear in the dedicated league/cup files, and the historical
    file overlaps 2012-2019 with Brasileirao_Matches. Within each
    (competition, season) group only the primary source's copy is kept,
    so counts and aggregates never double-count. Pass an explicit
    ``source`` to a query to inspect one raw file instead.
    """
    groups: dict[tuple, list[int]] = defaultdict(list)
    for i in idx:
        m = store.matches[i]
        groups[(m.competition, m.season)].append(i)
    out: list[int] = []
    for (comp, season), group in groups.items():
        sources = {store.matches[i].source for i in group}
        if len(sources) <= 1:
            out.extend(group)
            continue
        primary = _primary_source_for(comp, season, sources)
        if primary is not None:
            out.extend(i for i in group if store.matches[i].source == primary)
        else:
            out.extend(group)
    out.sort()
    return out


def select_indices(store: SoccerStore, *, team_id: str | None = None,
                   home_id: str | None = None, away_id: str | None = None,
                   competition: str | None = None,
                   season: int | None = None,
                   date_from: date | None = None, date_to: date | None = None,
                   source: str | None = None, finals_only: bool = False,
                   venue: str = "any") -> list[int]:
    """Filtered match indices; cross-file deduped unless ``source`` is set."""
    idx = filter_indices(store, team_id=team_id, home_id=home_id,
                         away_id=away_id, competition=competition,
                         season=season, date_from=date_from, date_to=date_to,
                         source=source, finals_only=finals_only, venue=venue)
    if source is not None:
        return idx
    return dedupe_indices(store, idx)


# ---------------------------------------------------------------------------
# match queries
# ---------------------------------------------------------------------------

def search_matches(store: SoccerStore, *, team: str | None = None,
                   home_team: str | None = None, away_team: str | None = None,
                   competition: str | None = None, season: int | str | None = None,
                   date_from: str | None = None, date_to: str | None = None,
                   venue: str = "any", finals_only: bool = False,
                   source: str | None = None, limit: int = 100,
                   offset: int = 0, order: str = "asc",
                   include_stats: bool = False) -> dict:
    """Find matches by team(s), competition, season, date range, venue."""
    team_id = _resolve_team(store, team).id if team else None
    home_id = _resolve_team(store, home_team, "home_team").id if home_team else None
    away_id = _resolve_team(store, away_team, "away_team").id if away_team else None
    comp = _resolve_competition(store, competition)
    seas = int(season) if season not in (None, "") else None
    src = _resolve_source(source)
    d_from = parse_date(date_from) if date_from else None
    d_to = parse_date(date_to) if date_to else None

    idx = select_indices(store, team_id=team_id, home_id=home_id,
                         away_id=away_id, competition=comp, season=seas,
                         date_from=d_from, date_to=d_to, source=src,
                         finals_only=finals_only, venue=venue)
    matches = _sort_matches([store.matches[i] for i in idx],
                            reverse=(order == "desc"))
    total = len(matches)
    page = matches[offset:offset + limit]
    return {
        "total_count": total,
        "returned": len(page),
        "offset": offset,
        "limit": limit,
        "filters": {
            "team": team, "home_team": home_team, "away_team": away_team,
            "competition": competition, "season": season,
            "date_from": date_from, "date_to": date_to, "venue": venue,
            "finals_only": finals_only, "source": source,
        },
        "matches": [serialize_match(m, include_stats) for m in page],
    }


def head_to_head(store: SoccerStore, team_a: str, team_b: str,
                 competition: str | None = None, limit: int = 60) -> dict:
    """All matches between two teams, aggregated from team A's perspective."""
    a = _resolve_team(store, team_a, "team_a")
    b = _resolve_team(store, team_b, "team_b")
    if a.id == b.id:
        raise QueryError("Please provide two different teams")
    comp = _resolve_competition(store, competition)

    set_a = set(store.by_team.get(a.id, ()))
    set_b = set(store.by_team.get(b.id, ()))
    idx = dedupe_indices(store, sorted(set_a & set_b))
    matches = [store.matches[i] for i in idx]
    if comp:
        matches = [m for m in matches if m.competition == comp]
    matches = _sort_matches(matches, reverse=True)

    a_wins = b_wins = draws = unknown = 0
    a_goals = b_goals = 0
    for m in matches:
        outcome = m.outcome()
        if outcome == "unknown":
            unknown += 1
            continue
        home_is_a = m.home_id == a.id
        if outcome == "draw":
            draws += 1
        elif (outcome == "home") == home_is_a:
            a_wins += 1
        else:
            b_wins += 1
        a_g = m.home_goals if home_is_a else m.away_goals
        b_g = m.away_goals if home_is_a else m.home_goals
        a_goals += a_g or 0
        b_goals += b_g or 0

    last = matches[0] if matches else None
    return {
        "team_a": {"id": a.id, "display": a.display},
        "team_b": {"id": b.id, "display": b.display},
        "perspective": f"{a.display} vs {b.display}",
        "competition_filter": competition,
        "total_matches": len(matches),
        "record_from_a_perspective": {
            "team_a_wins": a_wins,
            "team_b_wins": b_wins,
            "draws": draws,
            "matches_without_result": unknown,
        },
        "goals": {"team_a": a_goals, "team_b": b_goals},
        "last_match": serialize_match(last) if last else None,
        "matches": [serialize_match(m) for m in matches[:limit]],
    }


def get_last_match(store: SoccerStore, team_a: str, team_b: str) -> dict:
    """Most recent match between two teams (answers 'when did X last play Y?')."""
    h2h = head_to_head(store, team_a, team_b, limit=1)
    if not h2h["last_match"]:
        return {"found": False,
                "message": f"No match between {h2h['team_a']['display']} and "
                           f"{h2h['team_b']['display']} in the dataset"}
    return {"found": True, "match": h2h["last_match"],
            "total_matches_in_dataset": h2h["total_matches"]}


# ---------------------------------------------------------------------------
# team queries
# ---------------------------------------------------------------------------

def _empty_record() -> dict:
    return {"matches": 0, "wins": 0, "draws": 0, "losses": 0,
            "goals_for": 0, "goals_against": 0, "win_rate": 0.0}


def _update_record(rec: dict, m: Match, team_id: str) -> None:
    home_is_team = m.home_id == team_id
    team_goals = m.home_goals if home_is_team else m.away_goals
    opp_goals = m.away_goals if home_is_team else m.home_goals
    rec["matches"] += 1
    rec["goals_for"] += team_goals or 0
    rec["goals_against"] += opp_goals or 0
    outcome = m.outcome()
    if outcome == "unknown":
        return
    if outcome == "draw":
        rec["draws"] += 1
    elif (outcome == "home") == home_is_team:
        rec["wins"] += 1
    else:
        rec["losses"] += 1
    played = rec["wins"] + rec["draws"] + rec["losses"]
    rec["win_rate"] = round(100.0 * rec["wins"] / played, 1) if played else 0.0


def get_team_record(store: SoccerStore, team: str,
                    competition: str | None = None,
                    season: int | str | None = None,
                    venue: str = "any", source: str | None = None) -> dict:
    """Win/draw/loss record, goals for/against and win rate for a team."""
    t = _resolve_team(store, team)
    comp = _resolve_competition(store, competition)
    seas = int(season) if season not in (None, "") else None
    src = _resolve_source(source)

    idx = select_indices(store, team_id=t.id, competition=comp, season=seas,
                         source=src, venue=venue)

    total = _empty_record()
    home = _empty_record()
    away = _empty_record()
    by_comp: dict[str, dict] = defaultdict(_empty_record)
    by_season: dict[str, dict] = defaultdict(_empty_record)
    excluded = 0
    for i in idx:
        m = store.matches[i]
        if not m.involves(t.id):
            continue
        if venue == "home" and m.home_id != t.id:
            continue
        if venue == "away" and m.away_id != t.id:
            continue
        if m.outcome() == "unknown":
            excluded += 1
        _update_record(total, m, t.id)
        if m.home_id == t.id:
            _update_record(home, m, t.id)
        else:
            _update_record(away, m, t.id)
        _update_record(by_comp[m.competition], m, t.id)
        if m.season is not None:
            _update_record(by_season[str(m.season)], m, t.id)

    result = {
        "team": {"id": t.id, "display": t.display},
        "filters": {"competition": competition, "season": season,
                    "venue": venue, "source": source},
        "overall": total,
        "home": home,
        "away": away,
        "matches_without_result_excluded": excluded,
    }
    if not competition:
        result["by_competition"] = {
            k: dict(v) for k, v in sorted(by_comp.items())}
        result["by_season"] = {
            k: dict(v) for k, v in sorted(by_season.items())}
    return result


def team_network(store: SoccerStore, team: str) -> dict:
    """Graph-style overview: competitions, seasons, rivals, FIFA players."""
    t = _resolve_team(store, team)
    idx = select_indices(store, team_id=t.id)
    competitions: dict[str, dict] = defaultdict(
        lambda: {"matches": 0, "seasons": set()})
    seasons = set()
    for i in idx:
        m = store.matches[i]
        competitions[m.competition]["matches"] += 1
        if m.season is not None:
            competitions[m.competition]["seasons"].add(m.season)
            seasons.add(m.season)

    rivals = []
    for edge, other in store.graph.neighbors(f"team:{t.id}", rel="RIVAL_OF",
                                             direction="out"):
        rivals.append({"team": other.props.get("display", other.key),
                       "team_id": other.key.split(":", 1)[-1],
                       "derby": edge.props.get("derby")})

    player_idx = store.by_club.get(t.id, [])
    players = [store.players[i] for i in player_idx]
    top_players = sorted(players, key=lambda p: -(p.overall or 0))[:5]

    return {
        "team": {"id": t.id, "display": t.display},
        "total_matches": len(idx),
        "competitions": {
            k: {"matches": v["matches"],
                "seasons": sorted(v["seasons"])}
            for k, v in sorted(competitions.items())},
        "seasons": sorted(seasons),
        "rivals": rivals,
        "fifa_players": {
            "count": len(players),
            "top": [{"name": p.name, "overall": p.overall,
                     "position": p.position} for p in top_players],
        },
    }


# ---------------------------------------------------------------------------
# competition queries
# ---------------------------------------------------------------------------

def standings(store: SoccerStore,
              competition: str = COMPETITION_BRASILEIRAO,
              season: int | str | None = None,
              source: str = "auto") -> dict:
    """League table calculated from match results (3 points for a win)."""
    comp = _resolve_competition(store, competition)
    if comp != COMPETITION_BRASILEIRAO and comp not in {
            "Série B", "Série C"}:
        raise QueryError(
            f"Standings are only calculated for league competitions "
            f"(Brasileirão/Série A, Série B, Série C); {comp or competition!r} "
            f"is a cup/other competition — use competition_summary() instead.")
    seas = int(season) if season not in (None, "") else None
    src = None if source in (None, "", "auto") else _resolve_source(source)

    idx = select_indices(store, competition=comp, season=seas, source=src)
    used_sources = sorted({store.matches[i].source for i in idx})

    table: dict[str, dict] = {}
    counted = ignored = 0
    for i in idx:
        m = store.matches[i]
        if m.outcome() == "unknown":
            ignored += 1
            continue
        counted += 1
        for team_id, display in ((m.home_id, m.home_display),
                                 (m.away_id, m.away_display)):
            row = table.setdefault(team_id, {
                "team_id": team_id, "team": display, "played": 0, "wins": 0,
                "draws": 0, "losses": 0, "goals_for": 0, "goals_against": 0,
                "goal_difference": 0, "points": 0})
        home_is = None
        hg, ag = m.home_goals, m.away_goals
        for team_id in (m.home_id, m.away_id):
            row = table[team_id]
            row["played"] += 1
        rh, ra = table[m.home_id], table[m.away_id]
        rh["goals_for"] += hg or 0
        rh["goals_against"] += ag or 0
        ra["goals_for"] += ag or 0
        ra["goals_against"] += hg or 0
        if (hg or 0) > (ag or 0):
            rh["wins"] += 1
            ra["losses"] += 1
            rh["points"] += 3
        elif (ag or 0) > (hg or 0):
            ra["wins"] += 1
            rh["losses"] += 1
            ra["points"] += 3
        else:
            rh["draws"] += 1
            ra["draws"] += 1
            rh["points"] += 1
            ra["points"] += 1

    rows = sorted(table.values(),
                  key=lambda r: (-r["points"], -r["wins"],
                                 -(r["goals_for"] - r["goals_against"]),
                                 -r["goals_for"], r["team"]))
    for rank, row in enumerate(rows, start=1):
        row["rank"] = rank
        row["goal_difference"] = row["goals_for"] - row["goals_against"]
        row["champion"] = rank == 1
    if len(rows) >= 16:
        for row in rows[-4:]:
            row["relegation_zone"] = True

    return {
        "competition": comp,
        "season": seas,
        "source": source,
        "sources_used": used_sources,
        "matches_counted": counted,
        "matches_ignored_unknown_result": ignored,
        "teams": len(rows),
        "table": rows,
        "notes": [
            "Table calculated from match results in the provided datasets "
            "(3 points per win).",
            "Champion = top of the calculated table.",
            "Relegation zone = bottom 4 (Série A rule), shown when the "
            "competition has at least 16 teams.",
        ],
    }


def competition_summary(store: SoccerStore, competition: str,
                        season: int | str | None = None) -> dict:
    """Aggregated stats for a competition (optionally one season)."""
    comp = _resolve_competition(store, competition)
    if comp is None:
        raise QueryError("competition is required")
    seas = int(season) if season not in (None, "") else None
    idx = select_indices(store, competition=comp, season=seas)
    matches = [store.matches[i] for i in idx]
    played = [m for m in matches if m.outcome() != "unknown"]
    total_goals = sum((m.home_goals or 0) + (m.away_goals or 0)
                      for m in played)
    home_wins = sum(1 for m in played if m.outcome() == "home")
    draws = sum(1 for m in played if m.outcome() == "draw")
    away_wins = sum(1 for m in played if m.outcome() == "away")
    n = len(played)

    goals_by_team: dict[str, int] = defaultdict(int)
    for m in played:
        goals_by_team[m.home_display] += m.home_goals or 0
        goals_by_team[m.away_display] += m.away_goals or 0
    top_scorers_teams = sorted(goals_by_team.items(),
                               key=lambda kv: -kv[1])[:3]

    result = {
        "competition": comp,
        "season": seas,
        "matches": len(matches),
        "matches_with_result": n,
        "matches_ignored_unknown_result": len(matches) - n,
        "total_goals": total_goals,
        "avg_goals_per_match": round(total_goals / n, 2) if n else None,
        "home_wins": home_wins,
        "draws": draws,
        "away_wins": away_wins,
        "home_win_rate": round(100.0 * home_wins / n, 1) if n else None,
        "draw_rate": round(100.0 * draws / n, 1) if n else None,
        "away_win_rate": round(100.0 * away_wins / n, 1) if n else None,
        "top_teams_by_goals": [{"team": t, "goals": g}
                               for t, g in top_scorers_teams],
        "notes": ["Top scorers (player level) are not inferable from the "
                  "provided datasets — they contain no player-goal data."],
    }
    if comp == COMPETITION_BRASILEIRAO and seas is not None:
        table = standings(store, competition=comp, season=seas)["table"]
        if table:
            result["champion"] = {"team": table[0]["team"],
                                  "points": table[0]["points"]}
    return result


def teams_by_goals(store: SoccerStore, competition: str,
                   season: int | str, limit: int = 10) -> dict:
    """Rank teams by goals scored in a competition/season."""
    comp = _resolve_competition(store, competition)
    seas = int(season)
    idx = select_indices(store, competition=comp, season=seas)
    goals: dict[str, dict] = defaultdict(
        lambda: {"team_id": "", "team": "", "goals_scored": 0, "matches": 0})
    for i in idx:
        m = store.matches[i]
        if m.outcome() == "unknown":
            continue
        for team_id, display, gf in ((m.home_id, m.home_display, m.home_goals),
                                     (m.away_id, m.away_display, m.away_goals)):
            row = goals[team_id]
            row["team_id"] = team_id
            row["team"] = display
            row["goals_scored"] += gf or 0
            row["matches"] += 1
    rows = sorted(goals.values(), key=lambda r: (-r["goals_scored"],
                                                 r["team"]))
    return {"competition": comp, "season": seas,
            "teams": rows[:limit]}


def biggest_wins(store: SoccerStore, competition: str | None = None,
                 season: int | str | None = None, source: str | None = None,
                 limit: int = 10) -> dict:
    """Matches with the largest goal margin across the datasets."""
    comp = _resolve_competition(store, competition) if competition else None
    seas = int(season) if season not in (None, "") else None
    src = _resolve_source(source)
    idx = select_indices(store, competition=comp, season=seas, source=src)
    played = [store.matches[i] for i in idx
              if store.matches[i].outcome() != "unknown"]

    def margin(m: Match) -> int:
        return abs((m.home_goals or 0) - (m.away_goals or 0))

    played.sort(key=lambda m: (-margin(m),
                               -((m.home_goals or 0) + (m.away_goals or 0)),
                               _sort_key(m)))
    rows = []
    for m in played[:limit]:
        d = serialize_match(m)
        d["margin"] = margin(m)
        rows.append(d)
    return {"competition": competition, "season": season,
            "source": source, "wins": rows}


def record_rankings(store: SoccerStore, venue: str = "home",
                    competition: str | None = None,
                    season: int | str | None = None,
                    min_matches: int = 10, limit: int = 10) -> dict:
    """Rank teams by win rate at a venue ('home' or 'away')."""
    if venue not in ("home", "away"):
        raise QueryError("venue must be 'home' or 'away'")
    comp = _resolve_competition(store, competition) if competition else None
    seas = int(season) if season not in (None, "") else None
    idx = select_indices(store, competition=comp, season=seas)
    records: dict[str, dict] = {}
    for i in idx:
        m = store.matches[i]
        if m.outcome() == "unknown":
            continue
        team_id = m.home_id if venue == "home" else m.away_id
        display = m.home_display if venue == "home" else m.away_display
        rec = records.setdefault(team_id, {
            "team_id": team_id, "team": display, "matches": 0, "wins": 0,
            "draws": 0, "losses": 0, "goals_for": 0, "goals_against": 0,
            "win_rate": 0.0})
        rec["matches"] += 1
        gf = m.home_goals if venue == "home" else m.away_goals
        ga = m.away_goals if venue == "home" else m.home_goals
        rec["goals_for"] += gf or 0
        rec["goals_against"] += ga or 0
        outcome = m.outcome()
        if outcome == "draw":
            rec["draws"] += 1
        elif (outcome == "home") == (venue == "home"):
            rec["wins"] += 1
        else:
            rec["losses"] += 1
    rows = [r for r in records.values() if r["matches"] >= min_matches]
    for r in rows:
        played = r["wins"] + r["draws"] + r["losses"]
        r["win_rate"] = round(100.0 * r["wins"] / played, 1) if played else 0.0
    rows.sort(key=lambda r: (-r["win_rate"], -r["matches"], r["team"]))
    return {"venue": venue, "competition": competition, "season": season,
            "min_matches": min_matches, "rankings": rows[:limit]}


def season_comparison(store: SoccerStore, year_a: int | str,
                      year_b: int | str,
                      competition: str = COMPETITION_BRASILEIRAO) -> dict:
    """Compare two seasons of the same competition."""
    comp = _resolve_competition(store, competition)
    if comp is None:
        raise QueryError("competition is required")
    a, b = int(year_a), int(year_b)

    def one(seas: int) -> dict:
        summary = competition_summary(store, comp, seas)
        champ = summary.get("champion")
        return {
            "season": seas,
            "matches": summary["matches_with_result"],
            "total_goals": summary["total_goals"],
            "avg_goals_per_match": summary["avg_goals_per_match"],
            "home_win_rate": summary["home_win_rate"],
            "champion": champ["team"] if champ else None,
            "champion_points": champ["points"] if champ else None,
            "sources_used": _competition_sources(store, comp, seas),
        }

    sa, sb = one(a), one(b)
    return {
        "competition": comp,
        "season_a": sa,
        "season_b": sb,
        "deltas": {
            "matches": sb["matches"] - sa["matches"],
            "total_goals": sb["total_goals"] - sa["total_goals"],
            "avg_goals_per_match": (
                round(sb["avg_goals_per_match"] - sa["avg_goals_per_match"], 2)
                if sa["avg_goals_per_match"] is not None
                and sb["avg_goals_per_match"] is not None else None),
        },
    }


def _competition_sources(store: SoccerStore, comp: str,
                         seas: int) -> list[str]:
    idx = select_indices(store, competition=comp, season=seas)
    return sorted({store.matches[i].source for i in idx})


# ---------------------------------------------------------------------------
# player queries
# ---------------------------------------------------------------------------

def _player_summary(p: Player) -> dict:
    return {
        "id": p.player_id, "name": p.name, "age": p.age,
        "nationality": p.nationality, "overall": p.overall,
        "potential": p.potential, "club": p.club, "position": p.position,
        "position_group": p.position_group, "jersey_number": p.jersey_number,
    }


def search_players(store: SoccerStore, *, nationality: str | None = None,
                   club: str | None = None, position: str | None = None,
                   position_group: str | None = None,
                   min_overall: int | None = None,
                   sort_by: str = "overall", limit: int = 25) -> dict:
    """Filter/search the FIFA player database."""
    notes: list[str] = []
    candidates: Iterable[int] = range(len(store.players))

    if nationality:
        key = normalize_text(nationality)
        key = _NATIONALITY_ALIASES.get(key, key)
        idx = store.by_nationality.get(key)
        if idx is None:
            # substring fallback ("nigeria" vs "Nigeria")
            idx = [i for i, p in enumerate(store.players)
                   if key in p.nationality.lower()]
        candidates = (i for i in candidates if i in set(idx))

    if club:
        match = store.registry.resolve(club)
        club_idx = None
        if match is not None and match.exact:
            club_idx = store.by_club.get(match.id, [])
            if not club_idx and match.id in BRAZILIAN_CLUB_IDS:
                notes.append(
                    f"No FIFA-dataset players found for {match.display}. "
                    f"The FIFA v19 dataset does not include every Brazilian "
                    f"club (unlicensed clubs such as Flamengo, Palmeiras, "
                    f"Corinthians and São Paulo are absent).")
        if club_idx is None:
            needle = normalize_text(club)
            club_idx = [i for i, p in enumerate(store.players)
                        if p.club and needle in normalize_text(p.club)]
            if not club_idx:
                notes.append(f"No players found with club matching "
                             f"{club!r}.")
        candidates = (i for i in candidates if i in set(club_idx))

    if position_group:
        group = position_group.upper()
        if group in POSITION_GROUPS:
            positions = POSITION_GROUPS[group]
            candidates = (i for i in candidates
                          if store.players[i].position_group == group)
        else:
            raise QueryError(f"Unknown position group {position_group!r}; "
                             f"use GK, DF, MF or FW")
    elif position:
        token = position.strip().upper()
        group = _POSITION_GROUP_ALIASES.get(position.strip().lower())
        if group and group in POSITION_GROUPS and token not in POSITION_GROUPS.get(group, frozenset()):
            # a word like "forward", not a position code
            candidates = (i for i in candidates
                          if store.players[i].position_group == group)
        elif token in {"GK", "DF", "MF", "FW"}:
            candidates = (i for i in candidates
                          if store.players[i].position_group == token)
        else:
            candidates = (i for i in candidates
                          if store.players[i].position == token)

    if min_overall is not None:
        candidates = (i for i in candidates
                      if (store.players[i].overall or 0) >= min_overall)

    players = [store.players[i] for i in candidates]
    reverse = sort_by != "name"
    if sort_by == "name":
        players.sort(key=lambda p: p.name.lower())
    else:
        keyfn = {"overall": lambda p: p.overall or 0,
                 "potential": lambda p: p.potential or 0,
                 "age": lambda p: p.age or 0}.get(sort_by)
        if keyfn is None:
            raise QueryError(f"Unknown sort_by {sort_by!r}; use overall, "
                             f"potential, age or name")
        players.sort(key=lambda p: (-keyfn(p), p.name))

    return {
        "total_matched": len(players),
        "returned": min(len(players), limit),
        "limit": limit,
        "players": [_player_summary(p) for p in players[:limit]],
        "notes": notes,
    }


def get_player(store: SoccerStore, name: str) -> dict:
    """Look up a player by name; falls back to closest candidates."""
    if not name or not name.strip():
        raise QueryError("Player name is required")
    nq = normalize_text(name)
    exact = [p for p in store.players if normalize_text(p.name) == nq]
    if exact:
        p = max(exact, key=lambda p: p.overall or 0)
        return {"found": True, "match_type": "exact",
                "player": _player_detail(p)}
    # substring both ways, then token-overlap scoring
    substring = [p for p in store.players
                 if nq in normalize_text(p.name)
                 or normalize_text(p.name) in nq]
    pool = substring or store.players
    q_tokens = set(nq.split())

    def score(p: Player) -> int:
        pt = set(normalize_text(p.name).split())
        overlap = len(q_tokens & pt)
        return overlap * 100 - len(pt)

    best = sorted(pool, key=lambda p: (-score(p), p.name))[:5]
    if best and score(best[0]) > 0:
        return {"found": True, "match_type": "fuzzy",
                "player": _player_detail(best[0]),
                "candidates": [_player_summary(p) for p in best],
                "note": f"No exact player named {name!r}; showing closest "
                        f"matches."}
    return {"found": False,
            "message": f"No player matching {name!r} in the FIFA dataset",
            "candidates": [_player_summary(p) for p in best]}


def _player_detail(p: Player) -> dict:
    d = _player_summary(p)
    d.update({
        "height": p.height, "weight": p.weight,
        "preferred_foot": p.preferred_foot, "weak_foot": p.weak_foot,
        "skill_moves": p.skill_moves,
        "international_reputation": p.international_reputation,
        "value": p.value, "wage": p.wage,
        "attributes": p.attributes,
    })
    return d


def players_at_brazilian_clubs(store: SoccerStore, limit: int = 40) -> dict:
    """FIFA players grouped by Brazilian club (spec: 'Brazilian players at
    Brazilian clubs')."""
    groups: dict[str, dict] = {}
    for club_id, idx in store.by_club.items():
        if club_id not in BRAZILIAN_CLUB_IDS:
            continue
        players = [store.players[i] for i in idx]
        if not players:
            continue
        overall = [p.overall for p in players if p.overall is not None]
        top = max(players, key=lambda p: p.overall or 0)
        groups[club_id] = {
            "club": store.registry.display(club_id),
            "club_id": club_id,
            "players": len(players),
            "avg_overall": round(sum(overall) / len(overall), 1) if overall else None,
            "top_player": {"name": top.name, "overall": top.overall,
                           "position": top.position},
        }
    rows = sorted(groups.values(), key=lambda r: (-r["players"], r["club"]))
    known_brazilians = {store.registry.display(cid) for cid in BRAZILIAN_CLUB_IDS}
    present = {r["club"] for r in rows}
    missing = sorted(known_brazilians - present)
    return {
        "clubs": rows[:limit],
        "notes": [
            "The FIFA v19 dataset only includes licensed Brazilian clubs "
            f"(present: {', '.join(sorted(present)) or 'none'}).",
            "Well-known clubs missing from the FIFA dataset: "
            f"{', '.join(missing) if missing else 'none'}.",
        ],
    }


# ---------------------------------------------------------------------------
# derbies
# ---------------------------------------------------------------------------

def derby_matches(store: SoccerStore, year: int | str | None = None,
                  derby: str | None = None, limit: int = 200) -> dict:
    """Matches between traditional rivals, optionally for one year/derby."""
    year_i = int(year) if year not in (None, "") else None
    derbies = DERBIES
    if derby:
        needle = normalize_text(derby)
        derbies = [d for d in DERBIES
                   if needle in normalize_text(d["nickname"])
                   or needle in normalize_text(d["id"])
                   or needle in " ".join(normalize_text(store.registry.display(t))
                                         for t in d["teams"])]
        if not derbies:
            raise QueryError(f"Unknown derby: {derby!r}. Known: " +
                             ", ".join(d["nickname"] for d in DERBIES))

    results = []
    for d in derbies:
        a, b = d["teams"]
        pair = sorted(set(store.by_team.get(a, ())) & set(store.by_team.get(b, ())))
        pair = dedupe_indices(store, pair)
        matches = [store.matches[i] for i in pair]
        if year_i is not None:
            matches = [m for m in matches if m.season == year_i]
        matches = _sort_matches(matches, reverse=True)
        results.append({
            "derby": d["nickname"],
            "derby_id": d["id"],
            "teams": [store.registry.display(a), store.registry.display(b)],
            "matches_in_filter": len(matches),
            "matches": [serialize_match(m) for m in matches[:limit]],
        })
    results.sort(key=lambda r: -r["matches_in_filter"])
    return {"year": year_i, "derbies": results,
            "total_matches": sum(r["matches_in_filter"] for r in results)}


# ---------------------------------------------------------------------------
# overview
# ---------------------------------------------------------------------------

def dataset_overview(store: SoccerStore) -> dict:
    """Dataset inventory: files, coverage, competitions, players, graph."""
    files: dict[str, dict] = {}
    for m in store.matches:
        f = files.setdefault(m.source, {"file": m.source, "matches": 0,
                                        "date_min": None, "date_max": None,
                                        "competitions": set()})
        f["matches"] += 1
        f["competitions"].add(m.competition)
        if m.date:
            if f["date_min"] is None or m.date < f["date_min"]:
                f["date_min"] = m.date
            if f["date_max"] is None or m.date > f["date_max"]:
                f["date_max"] = m.date
    for f in files.values():
        f["competitions"] = sorted(f["competitions"])
        f["date_min"] = f["date_min"].isoformat() if f["date_min"] else None
        f["date_max"] = f["date_max"].isoformat() if f["date_max"] else None

    competitions = {c: len(idx) for c, idx in
                    sorted(store.by_competition.items())}
    seasons = sorted(store.by_season)
    brazilians = len(store.by_nationality.get("brazil", []))
    overalls = [p.overall for p in store.players if p.overall is not None]
    corrupted = sum(1 for m in store.matches if m.home_id == m.away_id)

    return {
        "data_dir": str(store.data_dir),
        "files": sorted(files.values(), key=lambda f: f["file"]),
        "load_stats": store.load_stats,
        "matches_total": len(store.matches),
        "competitions": competitions,
        "seasons": seasons,
        "teams_tracked": len(store.registry.all_ids()),
        "players_total": len(store.players),
        "players_brazilian": brazilians,
        "player_overall_range": [min(overalls), max(overalls)] if overalls else None,
        "excluded_corrupted_fixtures": corrupted,
        "knowledge_graph": store.graph.summary(),
        "notes": [
            "Brasileirão source-of-truth: 2003-2011 novo_campeonato_brasileiro.csv, "
            "2012-2022 Brasileirao_Matches.csv, 2023 BR-Football-Dataset.csv "
            "(Serie A rows). BR-Football-Dataset.csv also uniquely covers "
            "Série B and Série C.",
            "Matches with 'NA'/'-' goals (postponed/unrecorded) are kept but "
            "excluded from standings and aggregates.",
            "Player-level top scorers are not inferable: the datasets contain "
            "no player-goal data.",
            "Distinct clubs sharing a base name are kept apart by their state "
            "suffix (Botafogo-PB/RJ/SP, Santos-AP/SP, Operário-MS/MT/PR, "
            "Bragantino-PA/SP); the bare name refers to the main club.",
        ] + ([
            f"{corrupted} corrupted source rows list the same club on both "
            "sides (Bragantino-PA vs Bragantino-PA, 2019) and are excluded "
            "from all queries."
        ] if corrupted else []),
    }