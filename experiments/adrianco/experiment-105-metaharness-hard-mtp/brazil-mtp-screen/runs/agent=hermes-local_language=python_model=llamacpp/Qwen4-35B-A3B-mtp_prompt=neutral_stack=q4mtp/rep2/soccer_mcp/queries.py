"""Query engine: matches, teams, standings, statistics and players.

All functions take a :class:`~soccer_mcp.loader.DataStore` and return
plain dicts/lists so they can be consumed by the MCP tool layer, the
knowledge graph, or tests directly.

Conventions
-----------
* ``team`` arguments accept any dataset variant ("Palmeiras-SP",
  "palmeiras", "SE Palmeiras") and are normalized internally.
* ``competition`` values: ``brasileirao`` (native championship files,
  2003-2022), ``copa_do_brasil``, ``libertadores``, ``serie_a`` /
  ``serie_b`` / ``serie_c`` (extended dataset only), or ``all``/None.
* ``include_extended=True`` adds BR-Football-Dataset rows (2014-2023)
  on top of the deduplicated primary corpus.
* Matches with unknown scores (``-`` cells) are returned by search but
  excluded from win/loss/goal aggregates.
"""

from __future__ import annotations

from collections import defaultdict
from datetime import date, datetime
from typing import Dict, Iterable, List, Optional

from soccer_mcp.loader import DataStore, Match, Player
from soccer_mcp.normalize import normalize_season, normalize_team_name, parse_date_arg

COMPETITION_LABELS = {
    "brasileirao": "Brasileirão",
    "copa_do_brasil": "Copa do Brasil",
    "libertadores": "Copa Libertadores",
    "serie_a": "Série A (extended)",
    "serie_b": "Série B (extended)",
    "serie_c": "Série C (extended)",
}

_EXTENDED_COMPETITIONS = {"serie_a", "serie_b", "serie_c"}


class QueryError(ValueError):
    """Raised for invalid query arguments (surfaced as MCP tool errors)."""


# --------------------------------------------------------------------- filtering


def _competition_filter(value) -> Optional[set]:
    if value is None:
        return None
    text = str(value).strip().lower().replace(" ", "_").replace("-", "_")
    if text in ("", "all", "any", "*"):
        return None
    aliases = {
        "brasileirao": "brasileirao",
        "campeonato_brasileiro": "brasileirao",
        "serie_a": "serie_a",
        "serie_b": "serie_b",
        "serie_c": "serie_c",
        "copa_do_brasil": "copa_do_brasil",
        "copa_brasil": "copa_do_brasil",
        "libertadores": "libertadores",
        "copa_libertadores": "libertadores",
    }
    resolved = aliases.get(text, text)
    valid = set(COMPETITION_LABELS)
    if resolved not in valid:
        raise QueryError(
            f"Unknown competition '{value}'. Valid values: {sorted(valid)} or 'all'."
        )
    return {resolved}


def _pool(store: DataStore, competition: Optional[set], include_extended: bool) -> List[Match]:
    """Select the match pool for a competition filter.

    ``serie_*`` competitions live only in the extended dataset, so they
    implicitly enable it.
    """
    if competition and competition & _EXTENDED_COMPETITIONS:
        return [m for m in store.extended_matches
                if not competition or m.competition in competition]
    pool = store.primary_matches
    if include_extended:
        pool = pool + store.extended_matches
    if competition:
        pool = [m for m in pool if m.competition in competition]
    return pool


def iter_matches(
    store: DataStore,
    *,
    team: Optional[str] = None,
    opponent: Optional[str] = None,
    competition=None,
    season=None,
    date_from=None,
    date_to=None,
    venue: Optional[str] = None,
    round: Optional[str] = None,
    stage: Optional[str] = None,
    include_extended: bool = False,
) -> List[Match]:
    """Search matches with optional filters; returns a list sorted by date (desc)."""
    comps = _competition_filter(competition)
    pool = _pool(store, comps, include_extended)

    team_key = normalize_team_name(team) if team else ""
    opp_key = normalize_team_name(opponent) if opponent else ""
    if team_key and not store_team_known(store, team_key):
        raise QueryError(f"Unknown team '{team}' (no matches found for that name).")
    if opp_key and not store_team_known(store, opp_key):
        raise QueryError(f"Unknown team '{opponent}' (no matches found for that name).")
    if venue and venue not in ("home", "away"):
        raise QueryError("venue must be 'home' or 'away'.")
    if venue and not team_key:
        raise QueryError("venue filter requires a team.")

    season_key = normalize_season(season) if season not in (None, "") else ""
    round_key = str(round).strip() if round not in (None, "") else ""
    stage_key = str(stage).strip().lower() if stage not in (None, "") else ""
    d_from = parse_date_arg(date_from) if date_from else None
    d_to = parse_date_arg(date_to) if date_to else None
    if date_from and d_from is None:
        raise QueryError(f"Cannot parse date_from '{date_from}' (use YYYY-MM-DD or DD/MM/YYYY).")
    if date_to and d_to is None:
        raise QueryError(f"Cannot parse date_to '{date_to}' (use YYYY-MM-DD or DD/MM/YYYY).")

    results: List[Match] = []
    for m in pool:
        if team_key:
            if team_key not in m.teams:
                continue
            if opp_key:
                # team + opponent: any meeting between the two, either venue.
                if opp_key not in m.teams:
                    continue
            elif venue == "home" and m.home_team != team_key:
                continue
            elif venue == "away" and m.away_team != team_key:
                continue
        elif opp_key:
            if opp_key not in m.teams:
                continue
        if season_key and m.season != season_key:
            continue
        if round_key and m.round != round_key:
            continue
        if stage_key and m.stage.lower() != stage_key:
            continue
        if d_from or d_to:
            if m.date is None:
                continue
            m_date = m.date.date()
            if d_from and m_date < d_from:
                continue
            if d_to and m_date > d_to:
                continue
        results.append(m)

    results.sort(key=_match_sort_key, reverse=True)
    return results


def _match_sort_key(m: Match):
    # Newest first; undated matches last.
    return (m.date is not None, m.date or datetime.min, m.season)


def _goals(m: Match):
    """ ``(home_goals, away_goals)`` or None when either is unknown."""
    if m.home_goals is None or m.away_goals is None:
        return None
    return (m.home_goals, m.away_goals)


def store_team_known(store: DataStore, team_key: str) -> bool:
    return bool(team_key) and (
        team_key in store.team_keys or team_key in store.club_keys
    )


# --------------------------------------------------------------------- head-to-head


def head_to_head(
    store: DataStore,
    team_a: str,
    team_b: str,
    *,
    competition=None,
    include_extended: bool = False,
    limit: Optional[int] = None,
) -> dict:
    """All meetings between two teams plus aggregated records.

    Wins/draws/losses are reported from ``team_a``'s perspective.
    """
    ka = normalize_team_name(team_a)
    kb = normalize_team_name(team_b)
    if not ka or not kb:
        raise QueryError("head_to_head requires two team names.")
    if ka == kb:
        raise QueryError("head_to_head requires two different teams.")
    for name, key in ((team_a, ka), (team_b, kb)):
        if not store_team_known(store, key):
            raise QueryError(f"Unknown team '{name}' (no matches found for that name).")

    matches = [
        m for m in _pool(store, _competition_filter(competition), include_extended)
        if {m.home_team, m.away_team} == {ka, kb}
    ]
    matches.sort(key=_match_sort_key, reverse=True)

    a_wins = b_wins = draws = unknown = 0
    for m in matches:
        result = m.result()
        if result is None:
            unknown += 1
            continue
        a_home = m.home_team == ka
        if result == "draw":
            draws += 1
        elif (result == "home") == a_home:
            a_wins += 1
        else:
            b_wins += 1

    by_competition: Dict[str, dict] = {}
    for m in matches:
        entry = by_competition.setdefault(
            m.competition, {"matches": 0, "team_a_wins": 0, "team_b_wins": 0, "draws": 0}
        )
        entry["matches"] += 1
        result = m.result()
        if result is None:
            continue
        a_home = m.home_team == ka
        if result == "draw":
            entry["draws"] += 1
        elif (result == "home") == a_home:
            entry["team_a_wins"] += 1
        else:
            entry["team_b_wins"] += 1

    shown = matches[:limit] if limit else matches
    return {
        "team_a": {"key": ka, "name": store.display_name(ka)},
        "team_b": {"key": kb, "name": store.display_name(kb)},
        "total_matches": len(matches),
        "unknown_score_matches": unknown,
        "team_a_wins": a_wins,
        "team_b_wins": b_wins,
        "draws": draws,
        "by_competition": by_competition,
        "matches": [_match_dict(store, m) for m in shown],
        "truncated": bool(limit and len(matches) > limit),
    }


def _match_dict(store: DataStore, m: Match) -> dict:
    return {
        "date": m.date.strftime("%Y-%m-%d") if m.date else None,
        "season": m.season,
        "competition": m.competition,
        "competition_label": COMPETITION_LABELS.get(m.competition, m.competition),
        "home_team": store.display_name(m.home_team),
        "away_team": store.display_name(m.away_team),
        "home_team_key": m.home_team,
        "away_team_key": m.away_team,
        "home_goals": m.home_goals,
        "away_goals": m.away_goals,
        "score": m.score(),
        "round": m.round,
        "stage": m.stage,
        "source": m.source,
    }


# --------------------------------------------------------------------- team records


def _empty_record() -> dict:
    return {"matches": 0, "wins": 0, "draws": 0, "losses": 0,
            "goals_for": 0, "goals_against": 0, "unknown_score": 0}


def team_record(
    store: DataStore,
    team: str,
    *,
    season=None,
    competition=None,
    venue: Optional[str] = None,
    include_extended: bool = False,
) -> dict:
    """Win/draw/loss and goals record for one team, with home/away splits."""
    key = normalize_team_name(team)
    if not key:
        raise QueryError("team_record requires a team name.")
    if venue and venue not in ("home", "away"):
        raise QueryError("venue must be 'home' or 'away'.")

    matches = iter_matches(
        store, team=team, competition=competition, season=season,
        venue=venue, include_extended=include_extended,
    )

    overall = _empty_record()
    home = _empty_record()
    away = _empty_record()
    by_competition: Dict[str, dict] = {}
    by_season: Dict[str, dict] = {}

    for m in matches:
        is_home = m.home_team == key
        bucket = home if is_home else away
        overall["matches"] += 1
        bucket["matches"] += 1
        result = m.result()
        if result is None:
            overall["unknown_score"] += 1
            bucket["unknown_score"] += 1
            continue
        gf, ga = (m.home_goals, m.away_goals) if is_home else (m.away_goals, m.home_goals)
        overall["goals_for"] += gf
        overall["goals_against"] += ga
        bucket["goals_for"] += gf
        bucket["goals_against"] += ga
        if result == "draw":
            overall["draws"] += 1
            bucket["draws"] += 1
        elif (result == "home") == is_home:
            overall["wins"] += 1
            bucket["wins"] += 1
        else:
            overall["losses"] += 1
            bucket["losses"] += 1

        comp_entry = by_competition.setdefault(m.competition, _empty_record())
        comp_entry["matches"] += 1
        season_entry = by_season.setdefault(m.season or "?", _empty_record())
        season_entry["matches"] += 1
        for entry in (comp_entry, season_entry):
            entry["goals_for"] += gf
            entry["goals_against"] += ga
            if result == "draw":
                entry["draws"] += 1
            elif (result == "home") == is_home:
                entry["wins"] += 1
            else:
                entry["losses"] += 1

    played = overall["wins"] + overall["draws"] + overall["losses"]
    return {
        "team": {"key": key, "name": store.display_name(key)},
        "filters": {
            "season": normalize_season(season) if season not in (None, "") else None,
            "competition": sorted(_competition_filter(competition) or []),
            "venue": venue,
            "include_extended": include_extended,
        },
        "overall": overall,
        "home": home,
        "away": away,
        "played": played,
        "win_rate": round(overall["wins"] / played, 4) if played else None,
        "by_competition": by_competition,
        "by_season": dict(sorted(by_season.items())),
    }


# --------------------------------------------------------------------- standings


def standings(store: DataStore, season, competition: str = "brasileirao") -> dict:
    """League table computed from match results.

    Tie-breakers (CBF style — the specification's example ranks Santos
    above Palmeiras on wins despite an inferior goal difference):
    points, then wins, then goal difference, then goals for.

    For ``brasileirao`` the deduplicated native corpus is used
    (2003-2022). Seasons missing there (e.g. 2023) fall back to the
    extended dataset's Série A rows, and the result says so.
    """
    season_key = normalize_season(season)
    if not season_key:
        raise QueryError("standings requires a season (year).")
    comps = _competition_filter(competition) or {"brasileirao"}
    if len(comps) > 1:
        raise QueryError("standings accepts a single competition.")
    comp = next(iter(comps))

    if comp in _EXTENDED_COMPETITIONS:
        pool = [m for m in store.extended_matches if m.competition == comp]
        source = "BR-Football-Dataset.csv (extended)"
    else:
        pool = [m for m in store.primary_matches if m.competition == comp]
        source = "primary datasets (Brasileirao_Matches / novo_campeonato_brasileiro / " \
                 "Brazilian_Cup_Matches / Libertadores_Matches)"
        if comp == "brasileirao":
            native = [m for m in pool if m.season == season_key]
            if native:
                pool = native
            else:
                # Fallback: extended Serie A for this year (e.g. 2023).
                pool = [m for m in store.extended_matches
                        if m.competition == "serie_a" and m.season == season_key]
                source = "BR-Football-Dataset.csv (extended, fallback)"
                if not pool:
                    pool = []
    season_pool = [m for m in pool if m.season == season_key]

    table: Dict[str, dict] = {}
    skipped_unknown = 0
    for m in season_pool:
        goals = _goals(m)
        if goals is None:
            skipped_unknown += 1
            continue
        result = m.result()
        for key, is_home in ((m.home_team, True), (m.away_team, False)):
            entry = table.setdefault(key, {
                "team_key": key, "team": store.display_name(key),
                "played": 0, "wins": 0, "draws": 0, "losses": 0,
                "goals_for": 0, "goals_against": 0, "goal_difference": 0, "points": 0,
            })
            gf, ga = goals if is_home else (goals[1], goals[0])
            entry["played"] += 1
            entry["goals_for"] += gf
            entry["goals_against"] += ga
            if result == "draw":
                entry["draws"] += 1
                entry["points"] += 1
            elif (result == "home") == is_home:
                entry["wins"] += 1
                entry["points"] += 3
            else:
                entry["losses"] += 1

    for entry in table.values():
        entry["goal_difference"] = entry["goals_for"] - entry["goals_against"]

    rows = sorted(
        table.values(),
        key=lambda e: (-e["points"], -e["wins"], -e["goal_difference"],
                       -e["goals_for"], e["team"]),
    )
    for i, entry in enumerate(rows, start=1):
        entry["position"] = i

    # Série A tables have 20 teams and relegation for the bottom four; the
    # datasets carry no relegation column, so infer it from the table and
    # say so explicitly.
    relegation_zone = None
    if comp in ("brasileirao", "serie_a") and len(rows) == 20:
        relegation_zone = {
            "positions": list(range(17, 21)),
            "teams": [e["team"] for e in rows[16:20]],
            "note": "Inferred from the bottom four places; the datasets contain "
                    "no explicit relegation information.",
        }

    return {
        "season": season_key,
        "competition": comp,
        "competition_label": COMPETITION_LABELS.get(comp, comp),
        "source": source,
        "matches_included": len(season_pool) - skipped_unknown,
        "matches_with_unknown_score_excluded": skipped_unknown,
        "teams": rows,
        "champion": rows[0]["team"] if rows else None,
        "relegation_zone": relegation_zone,
        "points_system": "3 for a win, 1 for a draw; tie-breakers: points, wins, "
                         "goal difference, goals for",
    }


# --------------------------------------------------------------------- statistics


def league_stats(
    store: DataStore,
    *,
    competition: str = "brasileirao",
    season=None,
    include_extended: bool = False,
) -> dict:
    """Aggregate statistics for a competition (optionally one season)."""
    comps = _competition_filter(competition)
    if comps and len(comps) > 1:
        raise QueryError("league_stats accepts a single competition.")
    season_key = normalize_season(season) if season not in (None, "") else ""
    pool = _pool(store, comps, include_extended)
    if season_key:
        pool = [m for m in pool if m.season == season_key]

    played = 0
    unknown = 0
    total_goals = 0
    home_goals = away_goals = 0
    home_wins = away_wins = draws = 0
    scoreless = 0
    highest: Optional[Match] = None
    highest_total = -1
    for m in pool:
        played += 1
        goals = _goals(m)
        if goals is None:
            unknown += 1
            continue
        result = m.result()
        total = goals[0] + goals[1]
        total_goals += total
        home_goals += goals[0]
        away_goals += goals[1]
        if result == "home":
            home_wins += 1
        elif result == "away":
            away_wins += 1
        else:
            draws += 1
        if total == 0:
            scoreless += 1
        if total > highest_total:
            highest_total = total
            highest = m

    decided = played - unknown
    return {
        "competition": sorted(comps) if comps else "all",
        "season": season_key or None,
        "matches": played,
        "matches_with_unknown_score": unknown,
        "matches_counted": decided,
        "total_goals": total_goals,
        "average_goals_per_match": round(total_goals / decided, 2) if decided else None,
        "home_wins": home_wins,
        "away_wins": away_wins,
        "draws": draws,
        "home_win_rate": round(home_wins / decided, 4) if decided else None,
        "away_win_rate": round(away_wins / decided, 4) if decided else None,
        "draw_rate": round(draws / decided, 4) if decided else None,
        "average_home_goals": round(home_goals / decided, 2) if decided else None,
        "average_away_goals": round(away_goals / decided, 2) if decided else None,
        "scoreless_matches": scoreless,
        "highest_scoring_match": _match_dict(store, highest) if highest else None,
    }


def biggest_wins(
    store: DataStore,
    *,
    competition=None,
    season=None,
    limit: int = 10,
    include_extended: bool = False,
) -> List[dict]:
    """Matches ranked by goal margin (then total goals, then date)."""
    comps = _competition_filter(competition)
    season_key = normalize_season(season) if season not in (None, "") else ""
    pool = _pool(store, comps, include_extended)
    if season_key:
        pool = [m for m in pool if m.season == season_key]

    candidates = []
    for m in pool:
        goals = _goals(m)
        if goals is None:
            continue
        margin = abs(goals[0] - goals[1])
        if margin <= 0:
            continue
        candidates.append((margin, goals[0] + goals[1], m))
    candidates.sort(key=lambda t: (-t[0], -t[1], t[2].date or datetime.max))
    return [_match_dict(store, m) for _, _, m in candidates[: max(1, min(limit, 100))]]


def top_scorers_note() -> str:
    """The datasets contain no goalscorer information; state that plainly."""
    return ("Top scorers cannot be computed: none of the provided datasets records "
            "individual goalscorers, only team-level scores.")


# --------------------------------------------------------------------- players


def search_players(
    store: DataStore,
    *,
    name: Optional[str] = None,
    nationality: Optional[str] = None,
    club: Optional[str] = None,
    position: Optional[str] = None,
    min_overall: Optional[int] = None,
    max_overall: Optional[int] = None,
    sort_by: str = "overall",
    limit: int = 25,
) -> List[dict]:
    """Filter/sort the FIFA player database; returns summary dicts."""
    from soccer_mcp.normalize import strip_accents
    import re

    def norm_text(text: str) -> str:
        return re.sub(r"\s+", " ", strip_accents(text).lower()).strip()

    name_q = norm_text(name) if name else ""
    nat_q = norm_text(nationality) if nationality else ""
    club_q = norm_text(club) if club else ""
    pos_q = norm_text(position) if position else ""

    results: List[Player] = []
    for p in store.players:
        if name_q and name_q not in norm_text(p.name):
            continue
        if nat_q and nat_q not in norm_text(p.nationality):
            continue
        if club_q and club_q not in norm_text(p.club):
            continue
        if pos_q:
            tokens = [t for t in re.split(r"[\s,]+", norm_text(p.position).upper()) if t]
            if pos_q.upper() not in tokens:
                continue
        if min_overall is not None and (p.overall is None or p.overall < min_overall):
            continue
        if max_overall is not None and (p.overall is None or p.overall > max_overall):
            continue
        results.append(p)

    sort_fns = {
        "overall": lambda p: (-(p.overall or 0), p.name),
        "potential": lambda p: (-(p.potential or 0), p.name),
        "name": lambda p: norm_text(p.name),
        "age": lambda p: (p.age if p.age is not None else 99, p.name),
        "club": lambda p: (norm_text(p.club), p.name),
    }
    if sort_by not in sort_fns:
        raise QueryError(f"Unknown sort_by '{sort_by}'. Valid: {sorted(sort_fns)}.")
    results.sort(key=sort_fns[sort_by])

    limit = max(1, min(int(limit), 2000))
    return [p.summary() for p in results[:limit]]


def count_players(store: DataStore, **filters) -> int:
    """Total number of players matching filters (ignoring limit/sort)."""
    filters.pop("limit", None)
    filters.pop("sort_by", None)
    filters["limit"] = 2000  # search_players caps at 2000
    return len(search_players(store, **filters))


def player_details(store: DataStore, name: str) -> Optional[dict]:
    """Full profile for the best name match, plus cross-file club context.

    Returns ``None`` when no player matches. When the player's club is a
    Brazilian team present in the match datasets, the club's match record
    is included (cross-file player + match data).
    """
    from soccer_mcp.normalize import strip_accents
    import re

    def norm_text(text: str) -> str:
        return re.sub(r"\s+", " ", strip_accents(text).lower()).strip()

    query = norm_text(name)
    if not query:
        raise QueryError("player_details requires a name.")

    exact = [p for p in store.players if norm_text(p.name) == query]
    candidates = exact or [p for p in store.players if query in norm_text(p.name)]
    if not candidates:
        return None
    # Prefer higher-rated matches.
    candidates.sort(key=lambda p: (-(p.overall or 0), p.name))
    player = candidates[0]

    details = dict(player.summary())
    details.update({
        "height": player.height,
        "weight": player.weight,
        "preferred_foot": player.preferred_foot,
        "club_key": player.club_key,
        "alternatives": [p.name for p in candidates[1:6]],
    })

    if player.club_key and player.club_key in store.team_keys:
        record = team_record(store, player.club)
        details["club_match_context"] = {
            "note": "Club also appears in the Brazilian match datasets.",
            "team": record["team"]["name"],
            "matches": record["overall"]["matches"],
            "wins": record["overall"]["wins"],
            "draws": record["overall"]["draws"],
            "losses": record["overall"]["losses"],
            "goals_for": record["overall"]["goals_for"],
            "goals_against": record["overall"]["goals_against"],
        }
    return details


def club_report(store: DataStore, team: str) -> dict:
    """Cross-file report: match record + competitions + FIFA players for a club."""
    key = normalize_team_name(team)
    if not key:
        raise QueryError("club_report requires a team name.")
    if not store_team_known(store, key):
        raise QueryError(f"Unknown team '{team}' (no matches or players found).")

    record = team_record(store, team)
    competitions: Dict[str, int] = defaultdict(int)
    for m in store.primary_matches:
        if key in m.teams:
            competitions[m.competition] += 1

    recent = sorted(
        (m for m in store.primary_matches if key in m.teams and m.date),
        key=lambda m: m.date or datetime.min, reverse=True,
    )[:5]

    fifa_players = store.players_for_club_key(key)
    fifa_players_sorted = sorted(fifa_players, key=lambda p: (-(p.overall or 0), p.name))
    ratings = [p.overall for p in fifa_players if p.overall is not None]

    return {
        "team": record["team"],
        "key": key,
        "known_name_variants": store.name_variants(key),
        "record": {
            "overall": record["overall"],
            "home": record["home"],
            "away": record["away"],
            "played": record["played"],
            "win_rate": record["win_rate"],
            "by_season": record["by_season"],
        },
        "competitions": dict(sorted(competitions.items())),
        "recent_matches": [_match_dict(store, m) for m in recent],
        "fifa_players": {
            "count": len(fifa_players),
            "average_overall": round(sum(ratings) / len(ratings), 1) if ratings else None,
            "top": [p.summary() for p in fifa_players_sorted[:10]],
            "note": None if fifa_players else
                "No FIFA-database players list this club (FIFA 19 lacks licences for "
                "some Brazilian clubs, e.g. Flamengo and Palmeiras).",
        },
    }