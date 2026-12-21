"""Natural-language front door: ``answer_question(data, question)``.

A deterministic, dependency-free intent parser covering the spec's sample
questions (head-to-head / last match, team records, standings / champion /
relegated, player lookups, averages, biggest wins, best home/away records,
derbies, finals, season comparisons, competitions a team played in).
Unknown questions get a helpful list of what is supported instead of a
hallucination. Team names are detected against the loaded dataset, so
accent and suffix variants work.
"""
from __future__ import annotations

import re

from . import queries as q
from .data import SoccerData
from .normalize import fold

_SEASON_RE = re.compile(r"\b(19\d\d|20\d\d)\b")
_COMPETITIONS = [
    ("libertadores", "Copa Libertadores"),
    ("copa do brasil", "Copa do Brasil"),
    ("brazileirao", "Brasileirão"), ("brasileirao", "Brasileirão"),
    ("serie a", "Brasileirão"), ("serie b", "Série B"), ("serie c", "Série C"),
]

_HELP = ("I can answer questions about Brazilian soccer from the loaded datasets, e.g.:\n"
         "- 'Show me all Flamengo vs Fluminense matches'\n"
         "- 'What is Corinthians' home record in 2022?'\n"
         "- 'Who won the 2019 Brasileirão?'\n"
         "- 'Who are the top Brazilian players?'\n"
         "- 'Which players play for Grêmio?'\n"
         "- 'What is the average goals per match in the Brasileirão?'\n"
         "- 'Show me the biggest wins in the dataset'\n"
         "- 'Which team has the best home record?'\n"
         "- 'Find all Copa do Brasil finals'\n"
         "- 'Compare the 2018 and 2019 Brasileirão seasons'")


def _find_teams(data: SoccerData, folded_q: str) -> list[tuple[str, str]]:
    """(key, display) for every known team mentioned, in order of appearance."""
    hits = []
    for key, display in data.team_display.items():
        idx = folded_q.find(fold(display))
        if idx >= 0:
            hits.append((idx, key, display))
    for alias, key in _aliases_sorted():
        if key in data.team_display and key not in [h[1] for h in hits] and alias in folded_q:
            hits.append((folded_q.find(alias), key, data.team_display[key]))
    hits.sort(key=lambda h: h[0])
    return [(k, d) for _i, k, d in hits]


def _aliases_sorted():
    from .normalize import ALIASES
    return sorted(ALIASES.items(), key=lambda kv: -len(kv[0]))


def _find_competition(folded_q: str) -> str | None:
    for needle, canonical in _COMPETITIONS:
        if needle in folded_q:
            return canonical
    return None


def answer_question(data: SoccerData, question: str) -> dict:
    if not question or not question.strip():
        return {"answer": _HELP, "intent": "help"}
    text = fold(question)
    seasons = [int(s) for s in _SEASON_RE.findall(text)]
    season = seasons[0] if seasons else None
    comp = _find_competition(text)
    teams = _find_teams(data, text)

    # --- player questions -------------------------------------------------
    if any(w in text for w in ("who is ", "player", "players", "highest-rated", "top-rated",
                               "top brazilian", "brazilian players", "forwards from", "forwards at")):
        # 'who is X' -> name lookup on remaining words
        m = re.search(r"who is ([a-z ]+?)\??$", text)
        if m:
            res = q.search_players(data, name=m.group(1).strip(), limit=5)
            return {"answer": res["text"], "intent": "player_by_name"}
        club = teams[0][1] if teams else None
        if "forwards" in text and club:
            return {"answer": q.players_by_position_group(data, club, "forwards")["text"],
                    "intent": "players_by_position"}
        if "brazilian" in text and club:
            res = q.search_players(data, nationality="Brazil", club=club, limit=10)
            return {"answer": res["text"], "intent": "players_by_nationality_and_club"}
        if "brazilian" in text:
            res = q.top_players(data, nationality="Brazil", limit=10)
            return {"answer": "Top-rated Brazilian players in dataset:\n" + res["text"], "intent": "top_brazilian_players"}
        if club:
            res = q.search_players(data, club=club, limit=10)
            return {"answer": res["text"], "intent": "players_by_club"}
        res = q.search_players(data, limit=10)
        return {"answer": res["text"], "intent": "players_search"}

    # --- two-team questions ------------------------------------------------
    if len(teams) >= 2:
        a, b = teams[0][1], teams[1][1]
        if any(w in text for w in ("last play", "last played", "last match", "most recent")):
            return {"answer": q.last_match_between(data, a, b, comp)["text"], "intent": "last_match"}
        if "compare" in text or "head-to-head" in text or "head to head" in text:
            return {"answer": q.head_to_head(data, a, b, comp)["text"], "intent": "head_to_head"}
        return {"answer": q.head_to_head(data, a, b, comp)["text"], "intent": "head_to_head"}

    # --- single-team questions --------------------------------------------
    if teams:
        name = teams[0][1]
        if "competitions" in text or "competition" in text and ("played" in text or "play" in text):
            return {"answer": q.team_competitions(data, name)["text"], "intent": "team_competitions"}
        if "home record" in text or "away record" in text:
            return {"answer": q.team_stats(data, name, competition=comp, season=season,
                                           home_only="home" in text, away_only="away" in text)["text"],
                    "intent": "team_stats"}
        if "record" in text or "statistics" in text or "stats" in text:
            return {"answer": q.team_stats(data, name, competition=comp, season=season)["text"],
                    "intent": "team_stats"}
        if "matches" in text or "play" in text or "played" in text:
            return {"answer": q.search_matches(data, team=name, competition=comp, season=season)["text"],
                    "intent": "team_matches"}

    # --- competition / aggregate questions ---------------------------------
    if "derb" in text:
        return {"answer": q.derbies(data, season=season)["text"], "intent": "derbies"}
    if "final" in text and comp:
        return {"answer": q.finals(data, comp, season)["text"], "intent": "finals"}
    if "compare" in text and len(seasons) >= 2 and comp:
        return {"answer": q.season_comparison(data, comp, seasons[0], seasons[1])["text"],
                "intent": "season_comparison"}
    if "who won" in text or "winner" in text or "champion" in text or "standings" in text:
        if comp and season:
            return {"answer": q.standings(data, comp, season)["text"], "intent": "standings"}
    if "relegat" in text and season:
        st = q.standings(data, comp or "Brasileirão", season)
        return {"answer": f"Bottom four in {comp or 'Brasileirão'} {season} (relegation zone in a 20-team league):\n"
                          + "\n".join(f"- {r['team']} ({r['points']} pts)" for r in st["standings"][-4:]),
                "intent": "relegated"}
    if "most goals" in text or "scored the most" in text:
        if comp:
            return {"answer": q.most_goals_team(data, comp, season)["text"], "intent": "most_goals"}
    if "average goals" in text or "goals per match" in text:
        return {"answer": q.competition_stats(data, comp or "Brasileirão", season)["text"],
                "intent": "competition_stats"}
    if "biggest win" in text or "biggest victories" in text:
        return {"answer": q.competition_stats(data, comp or "Brasileirão", season)["text"],
                "intent": "biggest_wins"}
    if "best home record" in text or "best away record" in text:
        return {"answer": q.best_record(data, competition=comp or "Brasileirão", season=season,
                                        home_only="home" in text)["text"], "intent": "best_record"}
    if comp and season:
        return {"answer": q.standings(data, comp, season)["text"], "intent": "standings"}
    if comp:
        return {"answer": q.competition_stats(data, comp, season)["text"], "intent": "competition_stats"}

    return {"answer": _HELP, "intent": "help"}
