"""Readers for the six provided Kaggle CSV files.

Every match file is converted into ``Match`` records with canonical competition
names, parsed dates, integer scores and normalised team names. Player data is
converted into ``Player`` records. Rows with unusable scores are skipped.
"""

from __future__ import annotations

import csv
from collections import Counter, defaultdict
from dataclasses import dataclass, replace
from datetime import date
from pathlib import Path

from .normalize import (
    base_team_name,
    canonical_competition,
    normalize_key,
    parse_date,
    parse_int,
    state_of,
)

MATCH_FILES = {
    "brasileirao": "Brasileirao_Matches.csv",
    "cup": "Brazilian_Cup_Matches.csv",
    "libertadores": "Libertadores_Matches.csv",
    "extended": "BR-Football-Dataset.csv",
    "historical": "novo_campeonato_brasileiro.csv",
}
PLAYER_FILE = "fifa_data.csv"

# Several files cover the same competition and season (e.g. the Brasileirão 2019 season
# appears in three files). Team names are spelled differently across files, so each
# (competition, season) is taken from one file only: the first source in this order
# that has it. This keeps each season internally consistent.
SOURCE_PRIORITY: dict[str, tuple[str, ...]] = {
    "Brasileirão": ("brasileirao", "historical", "extended"),
    "Copa do Brasil": ("cup", "extended"),
    "Copa Libertadores": ("libertadores",),
    "Brasileirão Série B": ("extended",),
    "Brasileirão Série C": ("extended",),
}


@dataclass(frozen=True)
class Match:
    """One fixture. ``home_id``/``away_id`` identify teams (see ``assign_team_ids``)."""

    date: date
    competition: str
    season: int
    home: str
    away: str
    home_goals: int
    away_goals: int
    stage: str
    source: str
    home_state: str = ""
    away_state: str = ""
    home_id: str = ""
    away_id: str = ""

    @property
    def result(self) -> str:
        if self.home_goals > self.away_goals:
            return "home"
        if self.home_goals < self.away_goals:
            return "away"
        return "draw"


@dataclass(frozen=True)
class Player:
    id: str
    name: str
    age: int | None
    nationality: str
    overall: int | None
    potential: int | None
    club: str
    position: str
    jersey_number: str
    value: str
    wage: str
    preferred_foot: str
    contract_valid_until: str


def _try_date(text: str) -> date | None:
    """Parse a date, or None for blank/'NA'/unparseable values (such rows are skipped)."""
    try:
        return parse_date(text)
    except ValueError:
        return None


def _rows(path: Path) -> list[dict[str, str]]:
    if not path.exists():
        raise FileNotFoundError(f"Required dataset file missing: {path}")
    with path.open(encoding="utf-8-sig", newline="") as handle:
        return list(csv.DictReader(handle))


def _match(
    *,
    when: date | None,
    competition: str | None,
    season: int | None,
    home_raw: str,
    away_raw: str,
    home_goals: int | None,
    away_goals: int | None,
    stage: str,
    source: str,
    home_state: str = "",
    away_state: str = "",
) -> Match | None:
    home = base_team_name(home_raw)
    away = base_team_name(away_raw)
    if when is None or competition is None or season is None:
        return None
    if home_goals is None or away_goals is None:
        return None
    if not home or not away:
        return None
    return Match(when, competition, season, home, away, home_goals, away_goals, stage, source,
                 home_state=home_state or state_of(home_raw),
                 away_state=away_state or state_of(away_raw))


def load_brasileirao(path: Path) -> list[Match]:
    matches = []
    for row in _rows(path):
        match = _match(
            when=_try_date(row["datetime"]),
            competition="Brasileirão",
            season=parse_int(row["season"]),
            home_raw=row["home_team"],
            away_raw=row["away_team"],
            home_goals=parse_int(row["home_goal"]),
            away_goals=parse_int(row["away_goal"]),
            stage=f"Round {row['round']}",
            source="brasileirao",
            home_state=row.get("home_team_state", "").strip().upper(),
            away_state=row.get("away_team_state", "").strip().upper(),
        )
        if match:
            matches.append(match)
    return matches


def load_cup(path: Path) -> list[Match]:
    matches = []
    for row in _rows(path):
        match = _match(
            when=_try_date(row["datetime"]),
            competition="Copa do Brasil",
            season=parse_int(row["season"]),
            home_raw=row["home_team"],
            away_raw=row["away_team"],
            home_goals=parse_int(row["home_goal"]),
            away_goals=parse_int(row["away_goal"]),
            stage=f"Round {row['round']}",
            source="cup",
        )
        if match:
            matches.append(match)
    return matches


def load_libertadores(path: Path) -> list[Match]:
    matches = []
    for row in _rows(path):
        match = _match(
            when=_try_date(row["datetime"]),
            competition="Copa Libertadores",
            season=parse_int(row["season"]),
            home_raw=row["home_team"],
            away_raw=row["away_team"],
            home_goals=parse_int(row["home_goal"]),
            away_goals=parse_int(row["away_goal"]),
            stage=row.get("stage", "").strip(),
            source="libertadores",
        )
        if match:
            matches.append(match)
    return matches


def load_extended(path: Path) -> list[Match]:
    matches = []
    for row in _rows(path):
        when = _try_date(row["date"])
        match = _match(
            when=when,
            competition=canonical_competition(row["tournament"]),
            season=when.year if when else None,
            home_raw=row["home"],
            away_raw=row["away"],
            home_goals=parse_int(row["home_goal"]),
            away_goals=parse_int(row["away_goal"]),
            stage="",
            source="extended",
        )
        if match:
            matches.append(match)
    return matches


def load_historical(path: Path) -> list[Match]:
    matches = []
    for row in _rows(path):
        match = _match(
            when=_try_date(row["Data"]),
            competition="Brasileirão",
            season=parse_int(row["Ano"]),
            home_raw=row["Equipe_mandante"],
            away_raw=row["Equipe_visitante"],
            home_state=row.get("Mandante_UF", "").strip().upper(),
            away_state=row.get("Visitante_UF", "").strip().upper(),
            home_goals=parse_int(row["Gols_mandante"]),
            away_goals=parse_int(row["Gols_visitante"]),
            stage=f"Round {row['Rodada']}",
            source="historical",
        )
        if match:
            matches.append(match)
    return matches


def load_players(path: Path) -> list[Player]:
    players = []
    for row in _rows(path):
        players.append(
            Player(
                id=row.get("ID", "").strip(),
                name=row.get("Name", "").strip(),
                age=parse_int(row.get("Age")),
                nationality=row.get("Nationality", "").strip(),
                overall=parse_int(row.get("Overall")),
                potential=parse_int(row.get("Potential")),
                club=row.get("Club", "").strip(),
                position=row.get("Position", "").strip(),
                jersey_number=row.get("Jersey Number", "").strip(),
                value=row.get("Value", "").strip(),
                wage=row.get("Wage", "").strip(),
                preferred_foot=row.get("Preferred Foot", "").strip(),
                contract_valid_until=row.get("Contract Valid Until", "").strip(),
            )
        )
    return players


def load_all(data_dir: Path) -> tuple[list[Match], list[Player]]:
    """Load every provided file from ``data_dir``; raises if any file is missing."""
    data_dir = Path(data_dir)
    matches = [
        *load_brasileirao(data_dir / MATCH_FILES["brasileirao"]),
        *load_cup(data_dir / MATCH_FILES["cup"]),
        *load_libertadores(data_dir / MATCH_FILES["libertadores"]),
        *load_extended(data_dir / MATCH_FILES["extended"]),
        *load_historical(data_dir / MATCH_FILES["historical"]),
    ]
    players = load_players(data_dir / PLAYER_FILE)
    return _dedupe(assign_team_ids(select_primary_sources(matches))), players


def select_primary_sources(matches: list[Match]) -> list[Match]:
    """Keep, for each competition and season, only the rows from the preferred source."""
    available: dict[tuple[str, int], set[str]] = defaultdict(set)
    for match in matches:
        available[(match.competition, match.season)].add(match.source)
    chosen: dict[tuple[str, int], str] = {}
    for (competition, season), sources in available.items():
        order = SOURCE_PRIORITY.get(competition, ())
        chosen[(competition, season)] = next(
            (src for src in order if src in sources), next(iter(sources))
        )
    return [m for m in matches if m.source == chosen[(m.competition, m.season)]]


def assign_team_ids(matches: list[Match]) -> list[Match]:
    """Give every team a stable identity.

    Most clubs are identified by their base name. Where one base name is used by
    several clubs in different states (e.g. Atletico-MG, Atletico-PR, Atletico-GO),
    the state is part of the identity and the display name. Rows without a state
    for such a name take the most common state for that name.
    """
    states_by_base: dict[str, Counter] = defaultdict(Counter)
    for match in matches:
        for name, state in ((match.home, match.home_state), (match.away, match.away_state)):
            if state:
                states_by_base[normalize_key(name)][state] += 1
    ambiguous = {base for base, states in states_by_base.items() if len(states) > 1}

    def identify(name: str, state: str) -> tuple[str, str]:
        base = normalize_key(name)
        if base not in ambiguous:
            return base, name
        primary = states_by_base[base].most_common(1)[0][0]
        state = state or primary
        display = name if state == primary else f"{name}-{state}"
        return f"{base} {state.lower()}", display

    labelled = []
    for match in matches:
        home_id, home = identify(match.home, match.home_state)
        away_id, away = identify(match.away, match.away_state)
        labelled.append(replace(match, home=home, away=away, home_id=home_id, away_id=away_id))
    return labelled


def _dedupe(matches: list[Match]) -> list[Match]:
    """Drop repeats of the same fixture that appear in overlapping source files."""
    seen: set[tuple[date, str, str, str]] = set()
    unique = []
    for match in matches:
        key = (match.date, match.competition, match.home_id, match.away_id)
        if key in seen:
            continue
        seen.add(key)
        unique.append(match)
    return unique
