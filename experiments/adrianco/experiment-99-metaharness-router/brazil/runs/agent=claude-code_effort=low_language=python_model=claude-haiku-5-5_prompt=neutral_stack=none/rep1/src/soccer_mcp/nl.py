"""Rule-based natural-language front end.

``ask`` maps common question shapes onto Dataset queries. It is deliberately
simple: it finds team names, competitions, seasons and a few intent keywords
in the question. Unrecognised questions get a helpful message instead of a guess.
"""

from __future__ import annotations

import re

from .dataset import Dataset, UnknownEntityError
from .normalize import COMPETITION_ALIASES, normalize_key
from .render import (
    format_clubs,
    format_head_to_head,
    format_matches,
    format_players,
    format_ranking,
    format_season_stats,
    format_standings,
    format_team_record,
)

_YEAR = re.compile(r"\b(19\d{2}|20\d{2})\b")
_POSITION_WORDS = ("goalkeeper", "defender", "midfielder", "forward")
_RELEGATION_WORDS = ("relegat",)
_TABLE_WORDS = ("standing", "table", "champion", "won the", "who won", "win the")
_AVG_WORDS = ("average goal", "goals per match", "avg goal", "average number of goals")


def _has(q: str, *words: str) -> bool:
    return any(w in q for w in words)


def _padded(text: str) -> str:
    return f" {text} "


def find_teams(dataset: Dataset, question_key: str) -> list[str]:
    """Team ids mentioned in the question, in order of appearance (longest phrase wins)."""
    haystack = _padded(question_key)
    found: list[tuple[int, str]] = []
    taken: list[tuple[int, int]] = []
    for phrase, team_id in sorted(dataset.team_mentions().items(), key=lambda kv: len(kv[0]),
                                  reverse=True):
        needle = _padded(phrase)
        start = haystack.find(needle)
        if start == -1:
            continue
        end = start + len(needle)
        if any(start < t_end and t_start < end for t_start, t_end in taken):
            continue
        taken.append((start, end))
        found.append((start, team_id))
    return [team_id for _, team_id in sorted(found)]


def strip_competition_names(question_key: str) -> str:
    """Remove competition names so their words (e.g. 'brasil') are not read as team names."""
    text = _padded(question_key)
    for canonical, aliases in COMPETITION_ALIASES.items():
        for alias in (normalize_key(canonical), *aliases):
            text = text.replace(_padded(alias), " ")
    return text.strip()


def find_competition(question_key: str) -> str | None:
    haystack = _padded(question_key)
    for canonical, aliases in COMPETITION_ALIASES.items():
        for alias in (normalize_key(canonical), *aliases):
            if _padded(alias) in haystack:
                return canonical
    return None


def ask(dataset: Dataset, question: str) -> str:
    """Answer a natural-language question about the dataset as plain text."""
    try:
        return _answer(dataset, question)
    except UnknownEntityError as exc:
        return f"I couldn't find that in the dataset: {exc}"
    except ValueError as exc:
        return f"I couldn't answer that question: {exc}"


def _answer(dataset: Dataset, question: str) -> str:
    q = normalize_key(question)
    year_match = _YEAR.search(question)
    season = int(year_match.group(1)) if year_match else None
    competition = find_competition(q)
    team_keys = find_teams(dataset, strip_competition_names(q))
    teams = [dataset.team_name(k) for k in team_keys]

    if _has(q, *_TABLE_WORDS, *_RELEGATION_WORDS) and season and not competition \
            and not team_keys:
        competition = "Brasileirão"  # the default league for table and relegation questions

    if _has(q, *_TABLE_WORDS, *_RELEGATION_WORDS) and competition and season:
        rows = dataset.standings(competition, season)
        if _has(q, *_RELEGATION_WORDS) and rows:
            relegated = rows[-4:]
            return format_standings(relegated, competition, season).replace(
                "standings (calculated from matches):", "bottom four (calculated from matches):")
        if _has(q, "won", "champion") and rows and not _has(q, "table", "standing"):
            return f"{rows[0].team} won the {season} {competition} (top of calculated standings, " \
                   f"{rows[0].points} pts).\n\n" + format_standings(rows[:5], competition, season)
        return format_standings(rows, competition, season)

    years = sorted({int(y) for y in _YEAR.findall(question)})
    if len(years) >= 2 and _has(q, "compare", "season", "versus", " vs "):
        blocks = []
        for year in years:
            stats = dataset.season_stats(season=year, competition=competition)
            blocks.append(format_season_stats(stats, " ".join(filter(None, [competition or "all competitions", str(year)]))))
        return "\n\n".join(blocks)

    if _has(q, *_AVG_WORDS):
        stats = dataset.season_stats(season=season, competition=competition)
        label = " ".join(filter(None, [competition or "all competitions", str(season or "all seasons")]))
        return format_season_stats(stats, label)

    if "final" in q.split() or "finals" in q.split():
        if not competition:
            competition = "Copa do Brasil"
        matches = dataset.finals(competition, season=season)
        label = " ".join(filter(None, [competition, str(season or "")]))
        return f"{label} finals in dataset:\n" + format_matches(matches)

    if "biggest" in q:
        matches = dataset.biggest_wins(season=season, competition=competition)
        return "Biggest wins in dataset:\n" + format_matches(matches)

    if _has(q, "best home", "best away", "best home record", "best away record"):
        venue = "away" if "away" in q else "home"
        ranking = dataset.rank_teams(venue=venue, season=season, competition=competition)
        return format_ranking(ranking, f"{venue} win rate")

    if _has(q, "player", "players", "forward", "midfielder", "defender", "goalkeeper", "who is"):
        return _answer_players(dataset, question, q, teams, team_keys)

    if len(team_keys) >= 2:
        h2h = dataset.head_to_head(team_keys[0], team_keys[1], competition=competition, season=season)
        if _has(q, " last ", "latest", "most recent") and h2h.matches:
            return f"Most recent meeting of {h2h.team_a} and {h2h.team_b}:\n" + format_matches(h2h.matches[:1])
        return format_head_to_head(h2h)

    if len(team_keys) == 1:
        venue = "home" if " home" in _padded(q) else "away" if " away" in _padded(q) else "any"
        record = dataset.team_record(team_keys[0], season=season, competition=competition, venue=venue)
        label = " ".join(filter(None, [venue if venue != "any" else "", competition or "",
                                       str(season) if season else ""])).strip()
        if "matches" in q or "games" in q:
            matches = dataset.search_matches(team=team_keys[0], competition=competition,
                                             season=season, venue=venue, limit=20)
            return format_team_record(record, label) + "\n\n" + format_matches(matches)
        return format_team_record(record, label)

    raise ValueError("no team, player, or competition recognised in the question. "
                     "Try naming a team, a competition and/or a season.")


def _answer_players(dataset: Dataset, question: str, q: str, teams: list[str],
                    team_keys: list[str]) -> str:
    position = next((w for w in _POSITION_WORDS if w in q), None)
    nationality = "Brazil" if "brazilian" in q or "brazil" in q else None
    if "clubs" in q and nationality:
        return format_clubs(dataset.players_by_club(nationality=nationality), "Brazilian")
    if teams and len(team_keys) == 1:
        players = dataset.search_players(club=teams[0], position=position,
                                         nationality=nationality, sort_by="overall")
        return f"Players at {teams[0]} in dataset:\n" + format_players(players)
    if "who is" in q:
        name = re.sub(r"^.*?\bwho (is|s)\b", "", question, flags=re.IGNORECASE).strip(" ?.!")
        players = dataset.search_players(name=name, limit=5)
        return format_players(players)
    players = dataset.search_players(nationality=nationality, position=position,
                                     sort_by="overall", limit=10)
    return format_players(players)
