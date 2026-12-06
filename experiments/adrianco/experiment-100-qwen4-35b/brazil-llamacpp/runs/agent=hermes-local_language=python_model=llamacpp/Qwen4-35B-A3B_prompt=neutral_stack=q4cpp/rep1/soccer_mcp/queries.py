"""Query engine for the Brazilian soccer knowledge graph.

Every function takes a :class:`~soccer_mcp.data_store.DataStore` (or uses the
shared store) and returns plain JSON-serialisable dicts/lists so the MCP
server layer can expose them directly as tool results.

Query categories implemented (per the specification):
    1. Match queries      - search_matches, head_to_head, last_match_between,
                            derby_matches, competition_finals
    2. Team queries       - team_record, team_competitions, top_scorer_team
    3. Player queries     - search_players, top_players, club_player_summary
    4. Competition        - standings, compare_seasons
    5. Statistics         - average_goals, biggest_wins, best_team_records
"""

from __future__ import annotations

from collections import defaultdict
from typing import Any

from .data_store import DATA_DIR, DataStore, Match, get_store
from .normalize import position_family, team_matches

# Traditional rivalries used by derby_matches().  Pairs are matched through
# the canonical team keys, so state suffixes/spelling variants are handled.
DERBIES = [
    ("flamengo rj", "fluminense rj", "Fla-Flu (Clássico das Multidões)"),
    ("flamengo rj", "vasco", "Clássico dos Milhões"),
    ("vasco", "fluminense rj", "Vasco x Fluminense"),
    ("corinthians", "palmeiras", "Choque-Rei (Corinthians x Palmeiras)"),
    ("sao paulo", "corinthians", "São Paulo x Corinthians"),
    ("sao paulo", "palmeiras", "São Paulo x Palmeiras"),
    ("gremio", "internacional rs", "Grenal"),
    ("cruzeiro", "atletico mg", "Clássico Mineiro"),
    ("botafogo rj", "flamengo rj", "Botafogo x Flamengo"),
    ("santos sp", "palmeiras", "Santos x Palmeiras"),
]


def _store(store: DataStore | None) -> DataStore:
    return store if store is not None else get_store()


def _team_filter(match: Match, team: str | None) -> bool:
    if team is None:
        return True
    return team_matches(match.home_team, team) or team_matches(match.away_team, team)


def _opponent_filter(match: Match, team: str | None, opponent: str | None) -> bool:
    """If ``team`` is given, ``opponent`` must be the other side."""
    if opponent is None:
        return True
    if team is None:
        return team_matches(match.home_team, opponent) or team_matches(match.away_team, opponent)
    home_is_team = team_matches(match.home_team, team)
    if home_is_team:
        return team_matches(match.away_team, opponent)
    if team_matches(match.away_team, team):
        return team_matches(match.home_team, opponent)
    return False


def _venue_filter(match: Match, team: str | None, venue: str | None) -> bool:
    if venue is None or venue.lower() not in ("home", "away"):
        return True
    if not team:
        return True
    if venue.lower() == "home":
        return team_matches(match.home_team, team)
    return team_matches(match.away_team, team)


def _date_filter(match: Match, date_from: str | None, date_to: str | None) -> bool:
    from .normalize import parse_date

    if date_from is None and date_to is None:
        return True
    if match.date is None:
        return False
    d = match.date.date()
    if date_from:
        lo = parse_date(date_from)
        if lo and d < lo:
            return False
    if date_to:
        hi = parse_date(date_to)
        if hi and d > hi:
            return False
    return True


def _competition_filter(match: Match, competition: str | None) -> bool:
    if competition is None:
        return True
    q = competition.strip().lower()
    aliases = {
        "brasileirao": "brasileirao", "serie a": "brasileirao", "brasileirão": "brasileirao",
        "campeonato brasileiro": "brasileirao",
        "copa do brasil": "copa do brasil", "copa do brazil": "copa do brasil",
        "brazilian cup": "copa do brasil", "copa liberadores": "libertadores",
        "libertadores": "libertadores", "libertadores cup": "libertadores",
        "serie b": "serie b", "serie c": "serie c",
    }
    target = aliases.get(q, q)
    return match.competition.lower() == target or match.competition_raw.lower() == target


def iter_matches(
    store: DataStore | None = None,
    team: str | None = None,
    opponent: str | None = None,
    competition: str | None = None,
    season: str | None = None,
    date_from: str | None = None,
    date_to: str | None = None,
    venue: str | None = None,
    primary_only: bool = False,
) -> list[Match]:
    """Core filter used by every match query.  Returns matches sorted by date."""
    st = _store(store)
    venue_l = venue.lower() if venue else None
    out: list[Match] = []
    for m in st.matches:
        if primary_only and not m.primary:
            continue
        if not _team_filter(m, team):
            continue
        if not _opponent_filter(m, team, opponent):
            continue
        if not _competition_filter(m, competition):
            continue
        if season is not None and str(m.season) != str(season).strip():
            continue
        if not _date_filter(m, date_from, date_to):
            continue
        if not _venue_filter(m, team, venue_l):
            continue
        out.append(m)
    out.sort(key=lambda m: (m.date is not None, m.date or 0))
    return out


def _dedupe(matches: list[Match]) -> list[Match]:
    """Remove cross-source duplicates, preferring primary records."""
    best: dict[tuple, Match] = {}
    for m in matches:
        key = (m.date_iso, m.home_key, m.away_key)
        cur = best.get(key)
        if cur is None or (m.primary and not cur.primary):
            best[key] = m
    out = list(best.values())
    out.sort(key=lambda m: (m.date is not None, m.date or 0))
    return out


# --------------------------------------------------------------------------
# 1. Match queries
# --------------------------------------------------------------------------

def search_matches(
    store: DataStore | None = None,
    team: str | None = None,
    opponent: str | None = None,
    competition: str | None = None,
    season: str | None = None,
    date_from: str | None = None,
    date_to: str | None = None,
    limit: int = 100,
) -> dict[str, Any]:
    """Find matches by team/opponent/competition/season/date range."""
    matches = _dedupe(iter_matches(
        store, team=team, opponent=opponent, competition=competition,
        season=season, date_from=date_from, date_to=date_to,
    ))
    total = len(matches)
    page = matches[:limit]
    return {
        "count": total,
        "returned": len(page),
        "matches": [m.to_dict() for m in page],
    }


def head_to_head(
    store: DataStore | None = None,
    team_a: str = "",
    team_b: str = "",
    competition: str | None = None,
    season: str | None = None,
) -> dict[str, Any]:
    """All matches between two teams plus a win/draw/loss summary."""
    st = _store(store)
    matches = _dedupe([
        m for m in st.matches
        if _competition_filter(m, competition)
        and (season is None or str(m.season) == str(season).strip())
        and (
            (team_matches(m.home_team, team_a) and team_matches(m.away_team, team_b))
            or (team_matches(m.home_team, team_b) and team_matches(m.away_team, team_a))
        )
    ])
    matches.sort(key=lambda m: (m.date is not None, m.date or 0), reverse=True)

    a_wins = b_wins = draws = 0
    for m in matches:
        if m.home_goal is None or m.away_goal is None:
            continue
        home_is_a = team_matches(m.home_team, team_a)
        if m.home_goal == m.away_goal:
            draws += 1
        elif (m.home_goal > m.away_goal) == home_is_a:
            a_wins += 1
        else:
            b_wins += 1
    return {
        "team_a": team_a,
        "team_b": team_b,
        "total_matches": len(matches),
        "summary": {
            f"{team_a} wins": a_wins,
            f"{team_b} wins": b_wins,
            "draws": draws,
        },
        "matches": [m.to_dict() for m in matches],
    }


def last_match_between(
    store: DataStore | None = None, team_a: str = "", team_b: str = ""
) -> dict[str, Any]:
    """Most recent match between two teams ("when did X last play Y?")."""
    h2h = head_to_head(store, team_a=team_a, team_b=team_b)
    latest = h2h["matches"][0] if h2h["matches"] else None
    return {"found": latest is not None, "match": latest, "head_to_head": h2h["summary"]}


def derby_matches(
    store: DataStore | None = None,
    year: str | None = None,
    competition: str | None = None,
) -> dict[str, Any]:
    """Matches between traditional Brazilian rivals, grouped by derby."""
    st = _store(store)
    result: dict[str, Any] = {"derbies": [], "total_matches": 0}
    for key_a, key_b, label in DERBIES:
        matches = _dedupe([
            m for m in st.matches
            if _competition_filter(m, competition)
            and (year is None or (m.season and str(m.season) == str(year).strip()))
            and (
                (m.home_key == key_a and m.away_key == key_b)
                or (m.home_key == key_b and m.away_key == key_a)
            )
        ])
        if matches:
            matches.sort(key=lambda m: (m.date is not None, m.date or 0), reverse=True)
            result["derbies"].append({
                "derby": label,
                "teams": [key_a, key_b],
                "count": len(matches),
                "matches": [m.to_dict() for m in matches[:20]],
            })
            result["total_matches"] += len(matches)
    result["derbies"].sort(key=lambda d: -d["count"])
    return result


def competition_finals(
    store: DataStore | None = None,
    competition: str = "Copa do Brasil",
    season: str | None = None,
) -> dict[str, Any]:
    """Final-round matches.

    Copa do Brasil: the dataset numbers rounds 1-8, round 8 is the final.
    Libertadores: stage == "final".
    """
    st = _store(store)
    matches = []
    for m in st.matches:
        if not _competition_filter(m, competition):
            continue
        if season is not None and str(m.season) != str(season).strip():
            continue
        if competition.strip().lower() in ("copa do brasil", "copa do brazil", "brazilian cup"):
            if m.round == "8":
                matches.append(m)
        elif m.stage and m.stage.strip().lower() == "final":
            matches.append(m)
    matches.sort(key=lambda m: (m.date is not None, m.date or 0))
    return {"competition": competition, "count": len(matches), "matches": [m.to_dict() for m in matches]}


# --------------------------------------------------------------------------
# 2. Team queries
# --------------------------------------------------------------------------

def _record_for(matches: list[Match], team: str) -> dict[str, Any]:
    wins = draws = losses = gf = ga = 0
    counted = 0
    for m in matches:
        if m.home_goal is None or m.away_goal is None:
            continue
        counted += 1
        home_is_team = team_matches(m.home_team, team)
        team_goals = m.home_goal if home_is_team else m.away_goal
        opp_goals = m.away_goal if home_is_team else m.home_goal
        gf += team_goals
        ga += opp_goals
        if team_goals > opp_goals:
            wins += 1
        elif team_goals == opp_goals:
            draws += 1
        else:
            losses += 1
    win_rate = round(100.0 * wins / counted, 1) if counted else 0.0
    return {
        "matches": counted,
        "wins": wins,
        "draws": draws,
        "losses": losses,
        "goals_for": gf,
        "goals_against": ga,
        "goal_difference": gf - ga,
        "win_rate_pct": win_rate,
    }


def team_record(
    store: DataStore | None = None,
    team: str = "",
    season: str | None = None,
    competition: str | None = None,
    venue: str | None = None,
) -> dict[str, Any]:
    """Win/draw/loss record, goals for/against and win rate for a team.

    ``venue`` may be "home" or "away" to restrict to one venue.  Uses only
    primary (authoritative) records so overlapping datasets are not
    double-counted.
    """
    matches = iter_matches(
        store, team=team, competition=competition, season=season,
        venue=venue, primary_only=True,
    )
    record = _record_for(matches, team)
    record["team"] = team
    if season:
        record["season"] = season
    if competition:
        record["competition"] = competition
    if venue:
        record["venue"] = venue.lower()
    return record


def team_competitions(store: DataStore | None = None, team: str = "") -> dict[str, Any]:
    """Which competitions a team played in, with seasons and match counts."""
    st = _store(store)
    by_comp: dict[str, dict[str, Any]] = defaultdict(lambda: {"matches": 0, "seasons": set()})
    for m in st.matches:
        if not _team_filter(m, team):
            continue
        entry = by_comp[m.competition]
        entry["matches"] += 1
        if m.season:
            entry["seasons"].add(m.season)
    return {
        "team": team,
        "competitions": [
            {
                "competition": comp,
                "matches": info["matches"],
                "seasons": sorted(info["seasons"]),
            }
            for comp, info in sorted(by_comp.items())
        ],
    }


def top_scorer_team(
    store: DataStore | None = None,
    competition: str = "Brasileirao",
    season: str | None = None,
    n: int = 5,
) -> dict[str, Any]:
    """Teams ranked by goals scored in a competition/season.

    (The datasets do not record individual scorers, so this is the
    strongest "top scorer" signal available from match data.)
    """
    matches = iter_matches(store, competition=competition, season=season, primary_only=True)
    goals: dict[str, int] = defaultdict(int)
    for m in matches:
        if m.home_goal is None or m.away_goal is None:
            continue
        goals[m.home_key] += m.home_goal
        goals[m.away_key] += m.away_goal
    ranked = sorted(goals.items(), key=lambda kv: (-kv[1], kv[0]))[:n]
    return {
        "competition": competition,
        "season": season,
        "matches_considered": len(matches),
        "top_scorers": [{"team": t, "goals": g} for t, g in ranked],
    }


# --------------------------------------------------------------------------
# 4. Competition queries
# --------------------------------------------------------------------------

def standings(
    store: DataStore | None = None,
    competition: str = "Brasileirao",
    season: str = "",
) -> dict[str, Any]:
    """League table calculated from match results (3 points for a win).

    Sorted by points, then goal difference, then goals scored.  The first
    place is flagged as champion.
    """
    if not season:
        raise ValueError("standings requires a season, e.g. season='2019'")
    matches = iter_matches(store, competition=competition, season=season, primary_only=True)
    if not matches:
        return {"competition": competition, "season": season, "table": [],
                "note": "no matches found for this competition/season"}

    table: dict[str, dict[str, Any]] = {}
    for m in matches:
        if m.home_goal is None or m.away_goal is None:
            continue
        for key, gf, ga in ((m.home_key, m.home_goal, m.away_goal),
                            (m.away_key, m.away_goal, m.home_goal)):
            row = table.setdefault(key, {
                "team": key, "played": 0, "wins": 0, "draws": 0, "losses": 0,
                "goals_for": 0, "goals_against": 0, "points": 0,
            })
            row["played"] += 1
            row["goals_for"] += gf
            row["goals_against"] += ga
            if gf > ga:
                row["wins"] += 1
                row["points"] += 3
            elif gf == ga:
                row["draws"] += 1
                row["points"] += 1
            else:
                row["losses"] += 1

    rows = sorted(
        table.values(),
        key=lambda r: (-r["points"], -(r["goals_for"] - r["goals_against"]),
                       -r["goals_for"], r["team"]),
    )
    for i, row in enumerate(rows, 1):
        row["rank"] = i
        row["goal_difference"] = row["goals_for"] - row["goals_against"]
        if i == 1:
            row["champion"] = True
    return {"competition": competition, "season": season, "table": rows}


def compare_seasons(
    store: DataStore | None = None,
    season_a: str = "",
    season_b: str = "",
    competition: str | None = None,
) -> dict[str, Any]:
    """Aggregate statistics for two seasons side by side."""
    def aggregate(season: str) -> dict[str, Any]:
        matches = iter_matches(store, competition=competition, season=season, primary_only=True)
        scored = [m for m in matches if m.home_goal is not None and m.away_goal is not None]
        total_goals = sum(m.home_goal + m.away_goal for m in scored)
        home_wins = sum(1 for m in scored if m.home_goal > m.away_goal)
        return {
            "season": season,
            "matches": len(matches),
            "total_goals": total_goals,
            "avg_goals_per_match": round(total_goals / len(scored), 2) if scored else 0.0,
            "home_wins": home_wins,
            "home_win_rate_pct": round(100.0 * home_wins / len(scored), 1) if scored else 0.0,
        }

    return {"season_a": aggregate(season_a), "season_b": aggregate(season_b)}


# --------------------------------------------------------------------------
# 5. Statistical analysis
# --------------------------------------------------------------------------

def average_goals(
    store: DataStore | None = None,
    competition: str | None = None,
    season: str | None = None,
) -> dict[str, Any]:
    """Goals per match averages and home/away win rates."""
    matches = iter_matches(store, competition=competition, season=season, primary_only=True)
    scored = [m for m in matches if m.home_goal is not None and m.away_goal is not None]
    if not scored:
        return {"matches": 0, "note": "no matches found"}
    total = sum(m.home_goal + m.away_goal for m in scored)
    home_goals = sum(m.home_goal for m in scored)
    away_goals = sum(m.away_goal for m in scored)
    home_wins = sum(1 for m in scored if m.home_goal > m.away_goal)
    away_wins = sum(1 for m in scored if m.away_goal > m.home_goal)
    draws = len(scored) - home_wins - away_wins
    n = len(scored)
    return {
        "competition": competition,
        "season": season,
        "matches": n,
        "total_goals": total,
        "avg_goals_per_match": round(total / n, 2),
        "home_goals_avg": round(home_goals / n, 2),
        "away_goals_avg": round(away_goals / n, 2),
        "home_wins": home_wins,
        "draws": draws,
        "away_wins": away_wins,
        "home_win_rate_pct": round(100.0 * home_wins / n, 1),
    }


def biggest_wins(
    store: DataStore | None = None,
    competition: str | None = None,
    season: str | None = None,
    n: int = 10,
) -> dict[str, Any]:
    """Matches with the largest goal margin."""
    matches = iter_matches(store, competition=competition, season=season, primary_only=True)
    scored = [m for m in matches if m.home_goal is not None and m.away_goal is not None]
    scored.sort(key=lambda m: (-(abs(m.home_goal - m.away_goal)),
                               -(m.date is not None), m.date or 0))
    top = scored[:n]
    return {
        "competition": competition,
        "season": season,
        "wins": [{
            "date": m.date_iso,
            "home_team": m.home_team,
            "away_team": m.away_team,
            "home_goal": m.home_goal,
            "away_goal": m.away_goal,
            "margin": abs(m.home_goal - m.away_goal),
            "competition": m.competition,
            "season": m.season,
        } for m in top],
    }


def best_team_records(
    store: DataStore | None = None,
    venue: str = "home",
    competition: str | None = None,
    season: str | None = None,
    min_matches: int = 5,
    n: int = 5,
) -> dict[str, Any]:
    """Teams with the best win rate at a venue (home or away)."""
    venue_l = venue.lower()
    if venue_l not in ("home", "away"):
        raise ValueError("venue must be 'home' or 'away'")
    matches = iter_matches(store, competition=competition, season=season, primary_only=True)
    per_team: dict[str, list[Match]] = defaultdict(list)
    for m in matches:
        if venue_l == "home":
            per_team[m.home_key].append(m)
        else:
            per_team[m.away_key].append(m)
    ranked = []
    for team, team_matches_list in per_team.items():
        if len(team_matches_list) < min_matches:
            continue
        rec = _record_for(team_matches_list, team)
        rec["team"] = team
        ranked.append(rec)
    ranked.sort(key=lambda r: (-r["win_rate_pct"], -r["goals_for"], r["team"]))
    return {"venue": venue_l, "competition": competition, "season": season,
            "min_matches": min_matches, "ranking": ranked[:n]}


# --------------------------------------------------------------------------
# 3. Player queries
# --------------------------------------------------------------------------

def _player_public(p: dict[str, Any]) -> dict[str, Any]:
    return {
        "id": p.get("ID"),
        "name": p.get("Name"),
        "age": p.get("Age"),
        "nationality": p.get("Nationality"),
        "overall": p.get("Overall"),
        "potential": p.get("Potential"),
        "club": p.get("Club"),
        "position": p.get("Position"),
        "jersey": p.get("jersey"),
        "height_cm": p.get("height_cm"),
        "weight_kg": p.get("weight_kg"),
        "preferred_foot": p.get("Preferred Foot"),
    }


def search_players(
    store: DataStore | None = None,
    name: str | None = None,
    nationality: str | None = None,
    club: str | None = None,
    position: str | None = None,
    min_overall: int | None = None,
    limit: int = 25,
) -> dict[str, Any]:
    """Search the FIFA player database.

    ``name``/``club`` match substrings (accent-insensitive); ``position``
    accepts a detailed position ("LW") or a family ("FW", "MF", "DF", "GK").
    """
    st = _store(store)
    from .normalize import normalize_team_name

    name_q = normalize_team_name(name) if name else None
    club_q = normalize_team_name(club) if club else None
    nat_q = nationality.strip().lower() if nationality else None
    pos_q = position.strip().upper() if position else None
    pos_family = position_family(pos_q) if pos_q else None

    out = []
    for p in st.players:
        if name_q:
            # token-subset matching: every query token must appear as a
            # whole token of the player name ("neymar" ~ "Neymar Jr")
            player_name = normalize_team_name(p.get("Name", ""))
            q_tokens = name_q.split()
            p_tokens = player_name.split()
            if not all(t in p_tokens for t in q_tokens):
                continue
        if nat_q and p.get("Nationality", "").strip().lower() != nat_q:
            continue
        if club_q:
            club_name = normalize_team_name(p.get("Club", ""))
            if not club_name:
                continue
            if club_q not in club_name and club_name not in club_q:
                continue
        if pos_q:
            p_pos = (p.get("Position") or "").upper()
            if p_pos != pos_q and (pos_family is None or position_family(p_pos) != pos_family):
                continue
        if min_overall is not None and (p.get("Overall") or 0) < min_overall:
            continue
        out.append(_player_public(p))

    out.sort(key=lambda p: (-(p["overall"] or 0), p["name"] or ""))
    return {"count": len(out), "returned": min(len(out), limit),
            "players": out[:limit]}


def top_players(
    store: DataStore | None = None,
    nationality: str | None = None,
    club: str | None = None,
    n: int = 10,
) -> dict[str, Any]:
    """Highest-rated players, optionally filtered by nationality/club."""
    res = search_players(store, nationality=nationality, club=club, limit=n)
    return {"count": res["count"], "players": res["players"]}


def club_player_summary(
    store: DataStore | None = None,
    club: str | None = None,
    nationality: str | None = None,
    min_players: int = 1,
    n: int = 20,
) -> dict[str, Any]:
    """Per-club player counts and average ratings (optionally one nationality)."""
    st = _store(store)
    from .normalize import normalize_team_name

    club_q = normalize_team_name(club) if club else None
    nat_q = nationality.strip().lower() if nationality else None

    grouped: dict[str, list[dict[str, Any]]] = defaultdict(list)
    for p in st.players:
        if nat_q and p.get("Nationality", "").strip().lower() != nat_q:
            continue
        if club_q:
            club_name = normalize_team_name(p.get("Club", ""))
            if not club_name:
                continue
            if club_q not in club_name and club_name not in club_q:
                continue
        grouped[p.get("Club") or "Unknown"].append(p)

    rows = []
    for club_name, players in grouped.items():
        if len(players) < min_players:
            continue
        ratings = [p["Overall"] for p in players if p.get("Overall") is not None]
        top = max(players, key=lambda p: p.get("Overall") or 0)
        rows.append({
            "club": club_name,
            "players": len(players),
            "avg_overall": round(sum(ratings) / len(ratings), 1) if ratings else None,
            "top_player": {"name": top.get("Name"), "overall": top.get("Overall")},
        })
    rows.sort(key=lambda r: (-(r["avg_overall"] or 0), -r["players"]))
    return {"count": len(rows), "clubs": rows[:n]}


# --------------------------------------------------------------------------
# Overview
# --------------------------------------------------------------------------

def dataset_overview(store: DataStore | None = None) -> dict[str, Any]:
    """Summary of what is loaded: files, competitions, seasons, players."""
    st = _store(store)
    comps: dict[str, dict[str, Any]] = defaultdict(lambda: {"matches": 0, "seasons": set()})
    for m in st.matches:
        comps[m.competition]["matches"] += 1
        if m.season:
            comps[m.competition]["seasons"].add(m.season)
    return {
        "files": dict(st.file_counts),
        "total_matches": len(st.matches),
        "total_players": len(st.players),
        "competitions": [
            {"competition": c, "matches": i["matches"], "seasons": sorted(i["seasons"])}
            for c, i in sorted(comps.items())
        ],
        "distinct_teams": len(st.team_index),
    }