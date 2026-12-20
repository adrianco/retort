"""Query engine: matches, team stats, standings, players, natural language.

All public functions accept a loaded ``SoccerData`` and return plain
Python structures (dicts / lists) so they can be used by the MCP server,
the CLI, and tests alike.
"""
from __future__ import annotations

import re
from collections import Counter, defaultdict
from datetime import date

from .data import SoccerData
from .models import Match, Player
from .normalize import (DERBIES, fold, normalize_competition, normalize_team,
                        parse_date)

POSITION_GROUPS = {
    "goalkeeper": {"GK"}, "defender": {"LB", "LCB", "CB", "RCB", "RB", "LWB", "RWB"},
    "midfielder": {"LM", "LCM", "CM", "RCM", "RM", "LDM", "CDM", "RDM", "LAM", "CAM", "RAM"},
    "forward": {"LS", "ST", "RS", "LW", "LF", "CF", "RF", "RW"},
}


def _key(team: str) -> str:
    return normalize_team(team)


def search_matches(data: SoccerData, *, team: str | None = None, home_team: str | None = None,
                   away_team: str | None = None, opponent: str | None = None,
                   competition: str | None = None, season: int | None = None,
                   start: str | date | None = None, end: str | date | None = None,
                   limit: int = 100) -> list[Match]:
    """Matches matching all supplied criteria (dates accept any supported format)."""
    tk, hk, ak, ok = (normalize_team(t) for t in (team, home_team, away_team, opponent))
    comp = normalize_competition(competition) if competition else None
    sd = parse_date(start) if isinstance(start, str) else start
    ed = parse_date(end) if isinstance(end, str) else end
    out = []
    for m in data.matches:
        if tk and tk not in (m.home_key, m.away_key):
            continue
        if hk and m.home_key != hk:
            continue
        if ak and m.away_key != ak:
            continue
        if ok and ok not in (m.home_key, m.away_key):
            continue
        if comp and m.competition != comp:
            continue
        if season is not None and m.season != season:
            continue
        if sd and (not m.date or m.date < sd):
            continue
        if ed and (not m.date or m.date > ed):
            continue
        out.append(m)
    return out[:limit]


def head_to_head(data: SoccerData, team_a: str, team_b: str, *, competition: str | None = None,
                 season: int | None = None, limit: int = 100) -> dict:
    a, b = normalize_team(team_a), normalize_team(team_b)
    matches = [m for m in data.matches
               if {m.home_key, m.away_key} == {a, b}
               and (not competition or m.competition == normalize_competition(competition))
               and (season is None or m.season == season)]
    matches.sort(key=lambda m: (m.date or date.min), reverse=True)
    a_wins = b_wins = draws = 0
    for m in matches:
        if m.home_goal == m.away_goal:
            draws += 1
        elif (m.home_key == a and m.home_goal > m.away_goal) or (m.away_key == a and m.away_goal > m.home_goal):
            a_wins += 1
        else:
            b_wins += 1
    return {"team_a": team_a, "team_b": team_b, "matches": matches[:limit],
            "total": len(matches), "a_wins": a_wins, "b_wins": b_wins, "draws": draws}


def _blank_stats() -> dict:
    return {"matches": 0, "wins": 0, "draws": 0, "losses": 0, "goals_for": 0,
            "goals_against": 0, "points": 0}


def team_stats(data: SoccerData, team: str, *, competition: str | None = None,
               season: int | None = None, home_only: bool = False, away_only: bool = False,
               start=None, end=None) -> dict:
    """Aggregate record for a team, optionally home/away only or one season."""
    k = normalize_team(team)
    comp = normalize_competition(competition) if competition else None
    sd = parse_date(start) if isinstance(start, str) else start
    ed = parse_date(end) if isinstance(end, str) else end
    s = _blank_stats()
    for m in data.matches:
        if k not in (m.home_key, m.away_key):
            continue
        if home_only and m.home_key != k:
            continue
        if away_only and m.away_key != k:
            continue
        if comp and m.competition != comp:
            continue
        if season is not None and m.season != season:
            continue
        if sd and (not m.date or m.date < sd):
            continue
        if ed and (not m.date or m.date > ed):
            continue
        is_home = m.home_key == k
        gf, ga = (m.home_goal, m.away_goal) if is_home else (m.away_goal, m.home_goal)
        s["matches"] += 1
        s["goals_for"] += gf
        s["goals_against"] += ga
        if gf > ga:
            s["wins"] += 1; s["points"] += 3
        elif gf == ga:
            s["draws"] += 1; s["points"] += 1
        else:
            s["losses"] += 1
    s.update(team=team, team_key=k, competition=comp, season=season,
             home_only=home_only, away_only=away_only,
             goal_difference=s["goals_for"] - s["goals_against"],
             win_rate=round(100 * s["wins"] / s["matches"], 1) if s["matches"] else 0.0,
             avg_goals_for=round(s["goals_for"] / s["matches"], 2) if s["matches"] else 0.0)
    return s


def standings(data: SoccerData, competition: str, season: int, limit: int = 20) -> list[dict]:
    """League table calculated from match results for one competition+season."""
    comp = normalize_competition(competition)
    table: dict[str, dict] = {}
    for m in data.matches:
        if m.competition != comp or m.season != season:
            continue
        for key, display, gf, ga in ((m.home_key, m.home, m.home_goal, m.away_goal),
                                     (m.away_key, m.away, m.away_goal, m.home_goal)):
            row = table.setdefault(key, {"team": display, "team_key": key, **_blank_stats()})
            row["matches"] += 1; row["goals_for"] += gf; row["goals_against"] += ga
            if gf > ga:
                row["wins"] += 1; row["points"] += 3
            elif gf == ga:
                row["draws"] += 1; row["points"] += 1
            else:
                row["losses"] += 1
    rows = sorted(table.values(),
                  key=lambda r: (-r["points"], -(r["goals_for"] - r["goals_against"]),
                                 -r["goals_for"], r["team"]))
    for i, r in enumerate(rows, 1):
        r["position"] = i
        r["goal_difference"] = r["goals_for"] - r["goals_against"]
    return rows[:limit]


def biggest_wins(data: SoccerData, *, competition: str | None = None, season: int | None = None,
                 limit: int = 10) -> list[Match]:
    comp = normalize_competition(competition) if competition else None
    out = [m for m in data.matches
           if (not comp or m.competition == comp) and (season is None or m.season == season)]
    return sorted(out, key=lambda m: (-m.margin, -m.total_goals, m.date or date.min))[:limit]


def competition_averages(data: SoccerData, *, competition: str | None = None,
                         season: int | None = None) -> dict:
    comp = normalize_competition(competition) if competition else None
    ms = [m for m in data.matches
          if (not comp or m.competition == comp) and (season is None or m.season == season)]
    if not ms:
        return {"matches": 0, "avg_goals_per_match": 0.0, "home_win_rate": 0.0,
                "away_win_rate": 0.0, "draw_rate": 0.0, "competition": comp, "season": season}
    return {
        "matches": len(ms),
        "avg_goals_per_match": round(sum(m.total_goals for m in ms) / len(ms), 2),
        "home_win_rate": round(100 * sum(1 for m in ms if m.home_goal > m.away_goal) / len(ms), 1),
        "away_win_rate": round(100 * sum(1 for m in ms if m.away_goal > m.home_goal) / len(ms), 1),
        "draw_rate": round(100 * sum(1 for m in ms if m.home_goal == m.away_goal) / len(ms), 1),
        "competition": comp, "season": season,
    }


def best_records(data: SoccerData, *, venue: str = "home", competition: str | None = None,
                 season: int | None = None, min_matches: int = 5, limit: int = 10) -> list[dict]:
    comp = normalize_competition(competition) if competition else None
    agg: dict[str, dict] = {}
    for m in data.matches:
        if comp and m.competition != comp:
            continue
        if season is not None and m.season != season:
            continue
        key, display, gf, ga = ((m.home_key, m.home, m.home_goal, m.away_goal) if venue == "home"
                                else (m.away_key, m.away, m.away_goal, m.home_goal))
        row = agg.setdefault(key, {"team": display, "team_key": key, **_blank_stats()})
        row["matches"] += 1; row["goals_for"] += gf; row["goals_against"] += ga
        if gf > ga:
            row["wins"] += 1
        elif gf == ga:
            row["draws"] += 1
        else:
            row["losses"] += 1
    rows = [r for r in agg.values() if r["matches"] >= min_matches]
    for r in rows:
        r["win_rate"] = round(100 * r["wins"] / r["matches"], 1)
    return sorted(rows, key=lambda r: (-r["win_rate"], -r["wins"]))[:limit]


def most_goals_team(data: SoccerData, competition: str, season: int, limit: int = 10) -> list[dict]:
    rows = standings(data, competition, season, limit=1000)
    return sorted(rows, key=lambda r: (-r["goals_for"], -r["points"]))[:limit]


def last_match(data: SoccerData, team_a: str, team_b: str, *, competition: str | None = None) -> Match | None:
    h2h = head_to_head(data, team_a, team_b, competition=competition, limit=1)
    return h2h["matches"][0] if h2h["matches"] else None


def derbies(data: SoccerData, *, season: int | None = None, competition: str | None = None,
            limit: int = 100) -> list[Match]:
    pairs = {frozenset(p) for p in DERBIES}
    comp = normalize_competition(competition) if competition else None
    return [m for m in data.matches
            if frozenset((m.home_key, m.away_key)) in pairs
            and (season is None or m.season == season)
            and (not comp or m.competition == comp)][:limit]


def competitions_for_team(data: SoccerData, team: str) -> dict:
    k = normalize_team(team)
    counts: Counter = Counter(m.competition for m in data.matches if k in (m.home_key, m.away_key))
    years: dict[str, list[int]] = defaultdict(list)
    for m in data.matches:
        if k in (m.home_key, m.away_key) and m.season:
            years[m.competition].append(m.season)
    return {"team": team, "competitions": dict(counts),
            "seasons": {c: sorted(set(y)) for c, y in years.items()}}


def search_players(data: SoccerData, *, name: str | None = None, nationality: str | None = None,
                   club: str | None = None, position: str | None = None, position_group: str | None = None,
                   min_overall: int | None = None, limit: int = 20) -> list[Player]:
    out = []
    for p in data.players:
        if name and fold(name) not in fold(p.name):
            continue
        if nationality and fold(nationality) not in fold(p.nationality or ""):
            continue
        if club and fold(club) not in fold(p.club or "") and normalize_team(club) != normalize_team(p.club or ""):
            continue
        if position and fold(position) not in fold(p.position or ""):
            continue
        if position_group and (p.position or "").upper() not in POSITION_GROUPS.get(position_group.lower(), set()):
            continue
        if min_overall is not None and (p.overall is None or p.overall < min_overall):
            continue
        out.append(p)
    return out[:limit]


def top_players(data: SoccerData, *, nationality: str | None = None, club: str | None = None,
                position_group: str | None = None, limit: int = 10) -> list[Player]:
    return search_players(data, nationality=nationality, club=club,
                          position_group=position_group, limit=limit)


def players_by_club(data: SoccerData, club: str, limit: int = 50) -> list[Player]:
    return search_players(data, club=club, limit=limit)


def compare_seasons(data: SoccerData, season_a: int, season_b: int, *,
                    competition: str = "Brasileirao") -> dict:
    return {"competition": competition, "season_a": season_a, "season_b": season_b,
            "a": competition_averages(data, competition=competition, season=season_a),
            "b": competition_averages(data, competition=competition, season=season_b),
            "top_scorer_teams_a": most_goals_team(data, competition, season_a, limit=3),
            "top_scorer_teams_b": most_goals_team(data, competition, season_b, limit=3)}


# ---------------------------------------------------------------------------
# Natural-language routing: answers the >=20 sample questions in TASK.md.
# ---------------------------------------------------------------------------

_COMP_WORDS = {"brasileirao": "Brasileirao", "brasileiro": "Brasileirao", "serie a": "Brasileirao",
               "copa do brasil": "Copa do Brasil", "libertadores": "Libertadores",
               "serie b": "Serie B", "serie c": "Serie C"}
_YEAR_RE = re.compile(r"\b(19|20)\d{2}\b")


def _find_teams(question: str, data: SoccerData) -> list[str]:
    folded = f" {fold(question)} "
    hits = []
    for key in data.team_keys():
        # match whole key phrases (e.g. "sao paulo", "atletico pr")
        if f" {key} " in folded or f" {key.replace('-', ' ')} " in folded:
            hits.append(key)
    # aliases / full names present in the question
    for key in list(data.team_keys()):
        if key not in hits and any(a in folded for a in ("sport club corinthians paulista",)):
            if key == "corinthians":
                hits.append(key)
    return sorted(set(hits), key=lambda k: -len(k))


def answer_question(data: SoccerData, question: str) -> str:
    from .formatting import (format_averages, format_h2h, format_matches, format_players,
                             format_season_comparison, format_standings, format_team_stats)
    q = question.strip()
    low = fold(q)
    years = [int(y) for y in _YEAR_RE.findall(q)] or [int(y) for y in re.findall(r"\b(19|20)\d{2}\b", q)]
    years = sorted({int(m) for m in re.findall(r"\b(?:19|20)\d{2}\b", q)})
    comp = next((v for k, v in _COMP_WORDS.items() if k in low), None)
    season = years[-1] if years else None
    teams = _find_teams(q, data)

    if len(years) >= 2 and ("compar" in low or "versus" in low or " vs " in low or " and " in low and "season" in low):
        return format_season_comparison(compare_seasons(data, years[0], years[1], competition=comp or "Brasileirao"))
    if "biggest win" in low or "biggest victories" in low or "largest win" in low:
        return format_matches(biggest_wins(data, competition=comp, season=season), title=f"Biggest victories{f' ({comp})' if comp else ''}")
    if "average goals" in low or "goals per match" in low:
        return format_averages(competition_averages(data, competition=comp, season=season))
    if "best home" in low or "best away" in low:
        venue = "away" if "away" in low else "home"
        rows = best_records(data, venue=venue, competition=comp, season=season)
        return f"Best {venue} records{f' ({comp} {season})' if comp and season else ''}:\n" + \
               ("\n".join(f"{i+1}. {r['team']} - {r['win_rate']}% win rate ({r['wins']}W {r['draws']}D {r['losses']}L, {r['goals_for']} GF)" for i, r in enumerate(rows)) or "No matches found.")
    if "who won" in low or "champion" in low or "standings" in low or "table" in low:
        if comp and season:
            rows = standings(data, comp, season)
            return format_standings(comp, season, rows)
    if "most goals" in low and teams or ("scored the most" in low and comp and season):
        return "Most goals in " + (f"{comp} {season}" if comp and season else "dataset") + ":\n" + \
               ("\n".join(f"{i+1}. {r['team']} - {r['goals_for']} goals ({r['points']} pts)" for i, r in enumerate(most_goals_team(data, comp or "Brasileirao", season or years[0] if years else 2023))) or "No data.")
    if ("last play" in low or "last played" in low or "when did" in low) and len(teams) >= 2:
        m = last_match(data, teams[0], teams[1], competition=comp)
        return format_matches([m], title=f"Most recent {teams[0]} vs {teams[1]}") if m else f"No matches between {teams[0]} and {teams[1]} in the dataset."
    if ("head-to-head" in low or "head to head" in low or " vs " in low or " versus " in low) and len(teams) >= 2:
        return format_h2h(head_to_head(data, teams[0], teams[1], competition=comp, season=season))
    if "derby" in low or "derbies" in low:
        return format_matches(derbies(data, season=season, competition=comp), title=f"Derbies{f' in {season}' if season else ''}")
    if "competitions has" in low or "played in" in low and teams:
        info = competitions_for_team(data, teams[0])
        return f"{teams[0]} competitions:\n" + "\n".join(f"- {c}: {n} matches (seasons {', '.join(map(str, ys))})" for c, n, ys in [(c, n, info['seasons'].get(c, [])) for c, n in info['competitions'].items()]) or "No matches found."
    if ("home record" in low or "away record" in low or "statistics" in low or "record" in low) and teams:
        return format_team_stats(team_stats(data, teams[0], competition=comp or ("Brasileirao" if season else None), season=season, home_only="home" in low, away_only="away" in low))
    if "player" in low or "brazilian" in low or low.startswith("who is") or "who is" in low:
        if low.startswith("who is") or " who is " in low:
            name = q.split("is", 1)[-1].strip().strip("?").strip()
            rows = search_players(data, name=name.split()[-1] if name else None, limit=5)
            if not rows:
                rows = search_players(data, name=name, limit=5)
            return format_players(rows, title=f"Player lookup: {name}") if rows else f"No player found matching '{name}'."
        if "highest" in low or "top" in low or "best" in low or "rated" in low:
            rows = top_players(data, nationality="Brazil" if "brazil" in low else None, club=teams[0] if teams else None)
            return format_players(rows, title="Top players")
        return format_players(search_players(data, nationality="Brazil" if "brazil" in low else None,
                                             club=teams[0] if teams else None, limit=20), title="Players")
    if teams:
        return format_matches(search_matches(data, team=teams[0], competition=comp, season=season), title=f"Matches for {teams[0]}")
    if comp:
        return format_matches(search_matches(data, competition=comp, season=season), title=f"{comp} matches")
    info = data.dataset_info()
    return (f"I couldn't map that question to a known pattern. Dataset: {info['matches_total_unique']} unique matches, "
            f"{info['players_total']} players, competitions {list(info['competitions'])}. "
            "Try e.g. 'Flamengo vs Fluminense', 'Who won the 2019 Brasileirao?', "
            "'What is Corinthians' home record in 2022?', or 'Top Brazilian players'.")
