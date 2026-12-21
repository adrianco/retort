"""Query layer: matches, head-to-head, team stats, standings, players, stats.

All functions take a loaded :class:`~brazil_soccer.data.SoccerData` and plain
Python arguments, returning JSON-serializable dicts plus a human-readable
``text`` rendering. Competition filters accept canonical names ("Brasileirão",
"Copa do Brasil", "Copa Libertadores", "Série B/C") or families
("brasileirao", "copa_do_brasil", ...). Team arguments go through
:func:`normalize_team`, so "Palmeiras-SP", "Palmeiras" and "palmeiras" agree.
"""
from __future__ import annotations

from collections import Counter
from datetime import date

from .data import Match, Player, SoccerData
from .normalize import competition_family, fold, normalize_team, parse_date


def _key(data, name):
    """Dataset-aware team key (falls back to the stateless normalizer)."""
    return data.normalizer.key(name) if name and hasattr(data, 'normalizer') else normalize_team(name)

DERBIES: set[frozenset] = {
    frozenset({"flamengo-rj", "fluminense-rj"}),   # Fla-Flu
    frozenset({"corinthians-sp", "palmeiras-sp"}), # Derby Paulista
    frozenset({"sao paulo-sp", "palmeiras-sp"}),
    frozenset({"santos-sp", "palmeiras-sp"}),
    frozenset({"gremio-rs", "internacional-rs"}),  # Gre-Nal
    frozenset({"atletico-mg", "cruzeiro-mg"}),     # Clássico Mineiro
    frozenset({"flamengo-rj", "botafogo-rj"}),
    frozenset({"vasco-rj", "flamengo-rj"}),
}

FORWARD_POSITIONS = {"ST", "CF", "LW", "RW", "LF", "RF", "LS", "RS"}


def _family_of_filter(competition: str | None) -> str | None:
    return competition_family(competition) if competition else None


def _in_family(m: Match, family: str | None) -> bool:
    return family is None or m.family == family


def _matches(data: SoccerData, *, team=None, competition=None, season=None,
             date_from=None, date_to=None, opponent=None) -> list[Match]:
    tk = _key(data, team) if team else None
    ok = _key(data, opponent) if opponent else None
    fam = _family_of_filter(competition)
    df = parse_date(date_from) if isinstance(date_from, str) else date_from
    dt = parse_date(date_to) if isinstance(date_to, str) else date_to
    out = []
    for m in data.matches:
        if tk and not m.involves(tk):
            continue
        if ok and not m.between(tk, ok):
            continue
        if not _in_family(m, fam):
            continue
        if season is not None and m.season != int(season):
            continue
        if df and m.date < df:
            continue
        if dt and m.date > dt:
            continue
        out.append(m)
    return out


def search_matches(data: SoccerData, *, team=None, opponent=None, competition=None,
                   season=None, date_from=None, date_to=None, limit=50) -> dict:
    found = _matches(data, team=team, opponent=opponent, competition=competition,
                     season=season, date_from=date_from, date_to=date_to)
    total = len(found)
    page = found[:limit] if limit else found
    lines = [f"{len(found)} match(es) found"]
    lines += [m.format_line() for m in page]
    if total > len(page):
        lines.append(f"... and {total - len(page)} more")
    return {"count": total, "matches": [m.to_dict() for m in page], "text": "\n".join(lines)}


def head_to_head(data: SoccerData, team_a: str, team_b: str, competition=None, limit=50) -> dict:
    ka, kb = _key(data, team_a), _key(data, team_b)
    found = [m for m in _matches(data, team=team_a, opponent=team_b, competition=competition)
             if m.between(ka, kb)]
    wins_a = sum(1 for m in found if (m.home_key == ka and m.result == "home") or (m.away_key == ka and m.result == "away"))
    wins_b = sum(1 for m in found if (m.home_key == kb and m.result == "home") or (m.away_key == kb and m.result == "away"))
    draws = len(found) - wins_a - wins_b
    name_a, name_b = data.display_name(ka), data.display_name(kb)
    lines = [f"Head-to-head: {name_a} vs {name_b}",
             f"{name_a} {wins_a} wins, {name_b} {wins_b} wins, {draws} draws "
             f"({len(found)} matches in dataset)"]
    lines += [m.format_line() for m in found[-limit:]] if limit else [m.format_line() for m in found]
    return {"team_a": name_a, "team_b": name_b, "wins_a": wins_a, "wins_b": wins_b,
            "draws": draws, "matches": [m.to_dict() for m in found], "text": "\n".join(lines)}


def last_match_between(data: SoccerData, team_a: str, team_b: str, competition=None) -> dict:
    found = [m for m in _matches(data, team=team_a, opponent=team_b, competition=competition)]
    if not found:
        return {"match": None, "text": f"No matches between {team_a} and {team_b} in the dataset."}
    m = found[-1]
    return {"match": m.to_dict(), "text": f"Last match: {m.format_line()}"}


def _blank_stats() -> dict:
    return {"matches": 0, "wins": 0, "draws": 0, "losses": 0,
            "goals_for": 0, "goals_against": 0}


def team_stats(data: SoccerData, team: str, *, competition=None, season=None,
               home_only=False, away_only=False) -> dict:
    tk = _key(data, team)
    s = _blank_stats()
    for m in _matches(data, team=team, competition=competition, season=season):
        if home_only and m.away_key == tk:
            continue
        if away_only and m.home_key == tk:
            continue
        gf = m.home_goals if m.home_key == tk else m.away_goals
        ga = m.away_goals if m.home_key == tk else m.home_goals
        s["matches"] += 1
        s["goals_for"] += gf
        s["goals_against"] += ga
        s["wins" if gf > ga else "draws" if gf == ga else "losses"] += 1
    scope = "home " if home_only else "away " if away_only else ""
    scope += f"{competition or 'all competitions'}"
    if season is not None:
        scope += f" {season}"
    win_rate = round(100 * s["wins"] / s["matches"], 1) if s["matches"] else 0.0
    text = (f"{data.display_name(tk)} {scope} record:\n"
            f"- Matches: {s['matches']}\n- Wins: {s['wins']}, Draws: {s['draws']}, Losses: {s['losses']}\n"
            f"- Goals For: {s['goals_for']}, Goals Against: {s['goals_against']}\n- Win rate: {win_rate}%")
    return {"team": data.display_name(tk), **s, "win_rate": win_rate, "text": text}


def team_competitions(data: SoccerData, team: str) -> dict:
    found = _matches(data, team=team)
    by = Counter(m.competition for m in found)
    text_lines = [f"{data.display_name(_key(data, team))} has played in:"]
    text_lines += [f"- {c}: {n} matches" for c, n in sorted(by.items())]
    return {"team": data.display_name(_key(data, team)),
            "competitions": [{"competition": c, "matches": n} for c, n in sorted(by.items())],
            "text": "\n".join(text_lines)}


def standings(data: SoccerData, competition: str, season: int, limit=20) -> dict:
    fam = _family_of_filter(competition)
    table: dict[str, dict] = {}
    for m in data.matches:
        if not _in_family(m, fam) or m.season != int(season):
            continue
        for key, gf, ga in ((m.home_key, m.home_goals, m.away_goals),
                            (m.away_key, m.away_goals, m.home_goals)):
            row = table.setdefault(key, {"team": data.display_name(key), "played": 0, "wins": 0,
                                         "draws": 0, "losses": 0, "goals_for": 0,
                                         "goals_against": 0, "points": 0})
            row["played"] += 1
            row["goals_for"] += gf
            row["goals_against"] += ga
            if gf > ga:
                row["wins"] += 1; row["points"] += 3
            elif gf == ga:
                row["draws"] += 1; row["points"] += 1
            else:
                row["losses"] += 1
    rows = sorted(table.values(), key=lambda r: (-r["points"], -r["wins"],
                                                 -(r["goals_for"] - r["goals_against"]), -r["goals_for"]))
    for i, r in enumerate(rows, 1):
        r["position"] = i
        r["goal_difference"] = r["goals_for"] - r["goals_against"]
    page = rows[:limit] if limit else rows
    lines = [f"{competition} {season} standings (calculated from matches):"]
    for r in page:
        lines.append(f"{r['position']}. {r['team']} - {r['points']} pts "
                     f"({r['wins']}W, {r['draws']}D, {r['losses']}L) "
                     f"GF {r['goals_for']} GA {r['goals_against']}")
    if rows:
        lines.append(f"Champion: {rows[0]['team']}")
    if len(rows) > 4:
        lines.append(f"Bottom four: {', '.join(r['team'] for r in rows[-4:])}")
    return {"competition": competition, "season": int(season), "standings": rows,
            "champion": rows[0]["team"] if rows else None, "text": "\n".join(lines)}


def competition_stats(data: SoccerData, competition: str, season: int | None = None) -> dict:
    fam = _family_of_filter(competition)
    ms = [m for m in data.matches if _in_family(m, fam) and (season is None or m.season == int(season))]
    if not ms:
        return {"matches": 0, "text": f"No matches found for {competition}"
                                       + (f" in {season}" if season else "") + "."}
    avg_goals = round(sum(m.total_goals for m in ms) / len(ms), 2)
    home_wins = sum(1 for m in ms if m.result == "home")
    draws = sum(1 for m in ms if m.result == "draw")
    biggest = sorted(ms, key=lambda m: (-abs(m.home_goals - m.away_goals), -m.total_goals))[:10]
    lines = [f"{competition}" + (f" {season}" if season else "") + f": {len(ms)} matches",
             f"Average goals per match: {avg_goals}",
             f"Home win rate: {round(100 * home_wins / len(ms), 1)}%",
             f"Draw rate: {round(100 * draws / len(ms), 1)}%",
             "Biggest victories:"]
    lines += [f"{i}. {m.format_line()}" for i, m in enumerate(biggest, 1)]
    return {"competition": competition, "season": season, "matches": len(ms),
            "average_goals_per_match": avg_goals,
            "home_win_rate": round(100 * home_wins / len(ms), 1),
            "draw_rate": round(100 * draws / len(ms), 1),
            "biggest_wins": [m.to_dict() for m in biggest], "text": "\n".join(lines)}


def best_record(data: SoccerData, *, competition=None, season=None, home_only=True) -> dict:
    fam = _family_of_filter(competition)
    per: dict[str, dict] = {}
    for m in data.matches:
        if not _in_family(m, fam) or (season is not None and m.season != int(season)):
            continue
        if home_only:
            entries = [(m.home_key, m.home_goals, m.away_goals)]
        else:
            entries = [(m.away_key, m.away_goals, m.home_goals)]
        for key, gf, ga in entries:
            s = per.setdefault(key, _blank_stats())
            s["matches"] += 1; s["goals_for"] += gf; s["goals_against"] += ga
            s["wins" if gf > ga else "draws" if gf == ga else "losses"] += 1
    ranked = [(k, v) for k, v in per.items() if v["matches"] >= 5]
    ranked.sort(key=lambda kv: (-round(100 * kv[1]["wins"] / kv[1]["matches"], 1), -kv[1]["wins"]))
    best = [{"team": data.display_name(k), **v, "win_rate": round(100 * v["wins"] / v["matches"], 1)}
            for k, v in ranked[:10]]
    kind = "home" if home_only else "away"
    text = (f"Best {kind} records" + (f" in {competition}" if competition else "")
            + (f" {season}" if season else "") + " (min. 5 matches):\n"
            + "\n".join(f"{i}. {r['team']} - {r['win_rate']}% ({r['wins']}W, {r['draws']}D, "
                        f"{r['losses']}L, {r['matches']} matches)" for i, r in enumerate(best, 1)))
    return {"home_only": home_only, "best": best, "text": text}


def most_goals_team(data: SoccerData, competition: str, season: int | None = None) -> dict:
    fam = _family_of_filter(competition)
    scored: Counter = Counter()
    for m in data.matches:
        if _in_family(m, fam) and (season is None or m.season == int(season)):
            scored[m.home_key] += m.home_goals
            scored[m.away_key] += m.away_goals
    ranked = [{"team": data.display_name(k), "goals": v} for k, v in scored.most_common(10)]
    return {"competition": competition, "season": season, "top": ranked,
            "text": (f"Top scorers (teams) - {competition}" + (f" {season}" if season else "") + ":\n"
                     + "\n".join(f"{i}. {r['team']}: {r['goals']} goals" for i, r in enumerate(ranked, 1)))}


def finals(data: SoccerData, competition: str, season: int | None = None) -> dict:
    fam = _family_of_filter(competition)
    found = []
    for m in data.matches:
        if not _in_family(m, fam) or (season is not None and m.season != int(season)):
            continue
        if fam == "libertadores" and (m.stage or "").lower() == "final":
            found.append(m)
        elif fam == "copa_do_brasil" and str(m.round or "") == "8":
            found.append(m)  # highest round in the source file = final legs
    return {"count": len(found), "matches": [m.to_dict() for m in found],
            "text": "\n".join([f"{len(found)} final match(es) for {competition}"
                               + (f" {season}" if season else "") + ":"] +
                              [m.format_line() for m in found])}


def derbies(data: SoccerData, season: int | None = None, limit=50) -> dict:
    found = [m for m in data.matches
             if (season is None or m.season == int(season))
             and frozenset({m.home_key, m.away_key}) in DERBIES]
    return {"count": len(found), "matches": [m.to_dict() for m in found[-limit:]],
            "text": "\n".join([f"{len(found)} derby match(es)"] +
                              [m.format_line() for m in found[-limit:]])}


def season_comparison(data: SoccerData, competition: str, season_a: int, season_b: int) -> dict:
    a, b = competition_stats(data, competition, season_a), competition_stats(data, competition, season_b)
    return {"season_a": a, "season_b": b,
            "text": a["text"] + "\n\n" + b["text"]}


# ---------------------------------------------------------------- players

def _player_matches(p: Player, *, name=None, nationality=None, club=None,
                    position=None, min_overall=None) -> bool:
    if name and fold(name) not in fold(p.name):
        return False
    if nationality and fold(nationality) not in fold(p.nationality):
        return False
    if club and fold(club) not in fold(p.club):
        return False
    if position and fold(position) not in fold(p.position):
        return False
    if min_overall is not None and (p.overall is None or p.overall < int(min_overall)):
        return False
    return True


def search_players(data: SoccerData, *, name=None, nationality=None, club=None,
                   position=None, min_overall=None, limit=25) -> dict:
    found = [p for p in data.players
             if _player_matches(p, name=name, nationality=nationality, club=club,
                                position=position, min_overall=min_overall)]
    found.sort(key=lambda p: -(p.overall or 0))
    return {"count": len(found), "players": [p.to_dict() for p in found[:limit]],
            "text": "\n".join([f"{len(found)} player(s) found"] +
                              [p.format_line() for p in found[:limit]])}


def top_players(data: SoccerData, *, nationality=None, club=None, position=None,
                limit=10) -> dict:
    res = search_players(data, nationality=nationality, club=club, position=position, limit=limit)
    return {"count": res["count"], "players": res["players"], "text": res["text"]}


def players_by_position_group(data: SoccerData, club: str, group: str = "forwards") -> dict:
    if group.lower() in ("forwards", "forward", "fw"):
        positions = FORWARD_POSITIONS
    elif group.lower() in ("goalkeepers", "goalkeeper", "gk"):
        positions = {"GK"}
    elif group.lower() in ("defenders", "defender", "df"):
        positions = {"LB", "RB", "CB", "LCB", "RCB", "LWB", "RWB"}
    elif group.lower() in ("midfielders", "midfielder", "mf"):
        positions = {"LM", "RM", "CM", "CDM", "CAM", "LCM", "RCM", "LDM", "RDM", "LAM", "RAM"}
    else:
        positions = {group.upper()}
    found = [p for p in data.players if fold(club) in fold(p.club) and p.position in positions]
    found.sort(key=lambda p: -(p.overall or 0))
    return {"count": len(found), "players": [p.to_dict() for p in found],
            "text": "\n".join([f"{len(found)} {group} at {club}"] +
                              [p.format_line() for p in found])}
