"""CSV loading for the six provided Kaggle datasets.

All files are loaded once into a :class:`DataStore` and kept in memory;
the datasets are small enough (about 34k matches, 18k players) that
linear scans answer queries well within the performance targets.

Source-overlap policy
---------------------
``Brasileirao_Matches.csv`` (2012-2022) and ``novo_campeonato_brasileiro``
(2003-2019) describe the *same* Brasileirão matches for 2012-2019 (verified:
identical results, different naming/date formats).  To avoid double
counting, the :attr:`DataStore.primary_matches` view keeps the historical
file only for seasons before 2012 and prefers ``Brasileirao_Matches.csv``
from 2012 onward.  ``BR-Football-Dataset.csv`` (2014-2023, includes Copa
do Brasil and Série A/B/C rows overlapping the curated files) is treated
as an *extended* source: it is excluded from headline aggregates unless
explicitly requested (``include_extended`` or a ``serie_*`` competition
filter), and used as a standings fallback for seasons missing from the
primary corpus (e.g. 2023).
"""

from __future__ import annotations

import csv
from collections import Counter
from dataclasses import dataclass, field
from datetime import datetime
from pathlib import Path
from typing import Dict, Iterable, List, Optional

from soccer_mcp.normalize import (
    CURATED_DISPLAY,
    normalize_season,
    normalize_team_name,
    parse_datetime,
    safe_int,
)

DEFAULT_DATA_DIR = Path(__file__).resolve().parents[1] / "data" / "kaggle"

#: Metadata for each provided dataset file.
SOURCE_INFO = {
    "brasileirao": {
        "file": "Brasileirao_Matches.csv",
        "competition": "brasileirao",
        "label": "Brasileirão Série A (2012-2022)",
        "description": "Brasileirão Série A matches with state suffixes and rounds.",
    },
    "historical": {
        "file": "novo_campeonato_brasileiro.csv",
        "competition": "brasileirao",
        "label": "Brasileirão histórico (2003-2019)",
        "description": "Historical Brasileirão in Brazilian format (DD/MM/YYYY), "
        "with stadium and winner columns. Overlaps Brasileirao_Matches for "
        "2012-2019; only pre-2012 seasons are used in aggregates.",
    },
    "copa_do_brasil": {
        "file": "Brazilian_Cup_Matches.csv",
        "competition": "copa_do_brasil",
        "label": "Copa do Brasil (2012-2021)",
        "description": "Copa do Brasil matches including small clubs, with rounds.",
    },
    "libertadores": {
        "file": "Libertadores_Matches.csv",
        "competition": "libertadores",
        "label": "Copa Libertadores (2013-2022)",
        "description": "Copa Libertadores matches with tournament stage; some rows "
        "have 'NA' placeholders for date/season/goals.",
    },
    "br_football": {
        "file": "BR-Football-Dataset.csv",
        "competition": None,  # per-row: serie_a/serie_b/serie_c/copa_do_brasil
        "label": "Extended Brazilian matches (2014-2023)",
        "description": "Extended dataset with corners, attacks, shots, half-time "
        "results for Série A/B/C and Copa do Brasil. Treated as an extended "
        "source (opt-in) to avoid double counting with the curated files.",
    },
    "fifa": {
        "file": "fifa_data.csv",
        "competition": None,
        "label": "FIFA player database (18,207 players)",
        "description": "FIFA 19 player attributes: ratings, positions, clubs, "
        "nationalities. Note: Brazilian clubs without a FIFA licence "
        "(e.g. Flamengo, Palmeiras) are absent from the club field.",
    },
}

_BRFB_TOURNAMENTS = {
    "serie a": "serie_a",
    "serie b": "serie_b",
    "serie c": "serie_c",
    "copa do brasil": "copa_do_brasil",
}

#: Columns kept from the FIFA file (URL/branding columns dropped).
_FIFA_DROP_COLUMNS = {"Photo", "Flag", "Club Logo"}

#: First season covered by Brasileirao_Matches.csv; the historical file is
#: only used for seasons before this in the deduplicated primary corpus.
_PREFERRED_BRASILEIRAO_START = 2012


@dataclass(frozen=True)
class Match:
    """A single match from any of the match datasets."""

    source: str  # key into SOURCE_INFO
    competition: str  # brasileirao | copa_do_brasil | libertadores | serie_a | serie_b | serie_c
    date: Optional[datetime]
    season: str
    home_team: str  # canonical normalized key
    away_team: str  # canonical normalized key
    home_name_raw: str  # name as it appears in the source file
    away_name_raw: str
    home_goals: Optional[int]  # None when the cell is "-" / unparseable
    away_goals: Optional[int]
    round: str = ""
    stage: str = ""
    tournament_label: str = ""  # original tournament name (extended dataset)
    stats: Dict[str, object] = field(default_factory=dict)  # corners/shots/etc.

    @property
    def teams(self) -> tuple:
        return (self.home_team, self.away_team)

    def involves(self, team_key: str) -> bool:
        return team_key in (self.home_team, self.away_team)

    def score(self) -> str:
        if self.home_goals is None or self.away_goals is None:
            return "–"
        return f"{self.home_goals}-{self.away_goals}"

    def result(self) -> Optional[str]:
        """``"home"``/``"away"``/``"draw"`` or None when goals unknown."""
        if self.home_goals is None or self.away_goals is None:
            return None
        if self.home_goals > self.away_goals:
            return "home"
        if self.home_goals < self.away_goals:
            return "away"
        return "draw"


@dataclass(frozen=True)
class Player:
    """A player from the FIFA database (selected columns)."""

    id: str
    name: str
    age: Optional[int]
    nationality: str
    overall: Optional[int]
    potential: Optional[int]
    club: str
    club_key: str  # normalized club name (for cross-file matching)
    position: str
    jersey_number: str
    height: str
    weight: str
    preferred_foot: str
    attributes: Dict[str, object] = field(default_factory=dict)

    def summary(self) -> dict:
        return {
            "id": self.id,
            "name": self.name,
            "age": self.age,
            "nationality": self.nationality,
            "overall": self.overall,
            "potential": self.potential,
            "club": self.club,
            "position": self.position,
            "jersey_number": self.jersey_number,
        }


def _read_csv(path: Path) -> List[dict]:
    # utf-8-sig handles the BOM at the start of fifa_data.csv.
    with open(path, newline="", encoding="utf-8-sig") as handle:
        return list(csv.DictReader(handle))


def _cell(row: dict, key: str) -> str:
    value = row.get(key)
    return value.strip() if isinstance(value, str) else ("" if value is None else str(value))


class DataStore:
    """In-memory view over all six datasets."""

    def __init__(self, data_dir: Optional[Path] = None):
        self.data_dir = Path(data_dir) if data_dir else DEFAULT_DATA_DIR
        self.matches: List[Match] = []
        self.players: List[Player] = []
        self.source_row_counts: Dict[str, int] = {}
        self._load_all()
        self._build_indexes()

    # ------------------------------------------------------------------ loading

    def _load_all(self) -> None:
        self._load_matches("brasileirao")
        self._load_matches("historical")
        self._load_matches("copa_do_brasil")
        self._load_matches("libertadores")
        self._load_matches("br_football")
        self._load_players()

    def _path(self, source: str) -> Path:
        return self.data_dir / SOURCE_INFO[source]["file"]

    def _load_matches(self, source: str) -> None:
        loader = {
            "brasileirao": self._load_brasileirao,
            "historical": self._load_historical,
            "copa_do_brasil": self._load_cup,
            "libertadores": self._load_libertadores,
            "br_football": self._load_br_football,
        }[source]
        rows = loader(self._path(source))
        self.source_row_counts[source] = len(rows)
        self.matches.extend(rows)

    def _load_brasileirao(self, path: Path) -> List[Match]:
        out = []
        for row in _read_csv(path):
            out.append(
                Match(
                    source="brasileirao",
                    competition="brasileirao",
                    date=parse_datetime(_cell(row, "datetime")),
                    season=normalize_season(row.get("season")),
                    home_team=normalize_team_name(_cell(row, "home_team")),
                    away_team=normalize_team_name(_cell(row, "away_team")),
                    home_name_raw=_cell(row, "home_team"),
                    away_name_raw=_cell(row, "away_team"),
                    home_goals=safe_int(row.get("home_goal")),
                    away_goals=safe_int(row.get("away_goal")),
                    round=_cell(row, "round"),
                )
            )
        return out

    def _load_historical(self, path: Path) -> List[Match]:
        out = []
        for row in _read_csv(path):
            out.append(
                Match(
                    source="historical",
                    competition="brasileirao",
                    date=parse_datetime(_cell(row, "Data")),
                    season=normalize_season(row.get("Ano")),
                    home_team=normalize_team_name(_cell(row, "Equipe_mandante")),
                    away_team=normalize_team_name(_cell(row, "Equipe_visitante")),
                    home_name_raw=_cell(row, "Equipe_mandante"),
                    away_name_raw=_cell(row, "Equipe_visitante"),
                    home_goals=safe_int(row.get("Gols_mandante")),
                    away_goals=safe_int(row.get("Gols_visitante")),
                    round=_cell(row, "Rodada"),
                    stats={
                        "arena": _cell(row, "Arena"),
                        "vencedor": _cell(row, "Vencedor"),
                        "home_uf": _cell(row, "Mandante_UF"),
                        "away_uf": _cell(row, "Visitante_UF"),
                    },
                )
            )
        return out

    def _load_cup(self, path: Path) -> List[Match]:
        out = []
        for row in _read_csv(path):
            out.append(
                Match(
                    source="copa_do_brasil",
                    competition="copa_do_brasil",
                    date=parse_datetime(_cell(row, "datetime")),
                    season=normalize_season(row.get("season")),
                    home_team=normalize_team_name(_cell(row, "home_team")),
                    away_team=normalize_team_name(_cell(row, "away_team")),
                    home_name_raw=_cell(row, "home_team"),
                    away_name_raw=_cell(row, "away_team"),
                    home_goals=safe_int(row.get("home_goal")),
                    away_goals=safe_int(row.get("away_goal")),
                    round=_cell(row, "round"),
                )
            )
        return out

    def _load_libertadores(self, path: Path) -> List[Match]:
        out = []
        for row in _read_csv(path):
            out.append(
                Match(
                    source="libertadores",
                    competition="libertadores",
                    date=parse_datetime(_cell(row, "datetime")),
                    season=normalize_season(row.get("season")),
                    home_team=normalize_team_name(_cell(row, "home_team")),
                    away_team=normalize_team_name(_cell(row, "away_team")),
                    home_name_raw=_cell(row, "home_team"),
                    away_name_raw=_cell(row, "away_team"),
                    home_goals=safe_int(row.get("home_goal")),
                    away_goals=safe_int(row.get("away_goal")),
                    stage=_cell(row, "stage"),
                )
            )
        return out

    def _load_br_football(self, path: Path) -> List[Match]:
        out = []
        for row in _read_csv(path):
            tournament = _cell(row, "tournament").lower()
            competition = _BRFB_TOURNAMENTS.get(tournament, tournament.replace(" ", "_"))
            date_text = _cell(row, "date")
            time_text = _cell(row, "time")
            if date_text and time_text:
                date = parse_datetime(f"{date_text} {time_text}")
            else:
                date = parse_datetime(date_text)
            stats = {}
            for key in ("home_corner", "away_corner", "total_corners",
                        "home_attack", "away_attack", "home_shots", "away_shots"):
                value = safe_int(row.get(key))
                if value is not None:
                    stats[key] = value
            for key in ("ht_result", "at_result"):
                value = _cell(row, key)
                if value:
                    stats[key] = value
            out.append(
                Match(
                    source="br_football",
                    competition=competition,
                    date=date,
                    season=(date.strftime("%Y") if date else ""),
                    home_team=normalize_team_name(_cell(row, "home")),
                    away_team=normalize_team_name(_cell(row, "away")),
                    home_name_raw=_cell(row, "home"),
                    away_name_raw=_cell(row, "away"),
                    home_goals=safe_int(row.get("home_goal")),
                    away_goals=safe_int(row.get("away_goal")),
                    tournament_label=_cell(row, "tournament"),
                    stats=stats,
                )
            )
        return out

    def _load_players(self) -> None:
        path = self._path("fifa")
        rows = _read_csv(path)
        self.source_row_counts["fifa"] = len(rows)
        for row in rows:
            name = _cell(row, "Name")
            club = _cell(row, "Club")
            attributes = {
                key: value
                for key, value in row.items()
                if key and key not in _FIFA_DROP_COLUMNS
                and key not in ("ID", "Name", "Age", "Nationality", "Overall",
                                "Potential", "Club", "Position", "Jersey Number",
                                "Height", "Weight", "Preferred Foot")
            }
            self.players.append(
                Player(
                    id=_cell(row, "ID"),
                    name=name,
                    age=safe_int(row.get("Age")),
                    nationality=_cell(row, "Nationality"),
                    overall=safe_int(row.get("Overall")),
                    potential=safe_int(row.get("Potential")),
                    club=club,
                    club_key=normalize_team_name(club),
                    position=_cell(row, "Position"),
                    jersey_number=_cell(row, "Jersey Number"),
                    height=_cell(row, "Height"),
                    weight=_cell(row, "Weight"),
                    preferred_foot=_cell(row, "Preferred Foot"),
                    attributes=attributes,
                )
            )

    # ------------------------------------------------------------------ indexes

    def _build_indexes(self) -> None:
        # Primary corpus = curated native files only, deduplicated:
        #  * BR-Football-Dataset rows are "extended" (opt-in), never primary.
        #  * The historical file overlaps Brasileirao_Matches for 2012-2019,
        #    so it is kept only for seasons before 2012.
        self._primary: List[Match] = [
            m for m in self.matches
            if m.source != "br_football"
            and not (
                m.source == "historical"
                and m.season.isdigit()
                and int(m.season) >= _PREFERRED_BRASILEIRAO_START
            )
        ]
        self._extended: List[Match] = [m for m in self.matches if m.source == "br_football"]

        self._primary_by_team: Dict[str, List[Match]] = {}
        for m in self._primary:
            for key in m.teams:
                if key:
                    self._primary_by_team.setdefault(key, []).append(m)
        self._extended_by_team: Dict[str, List[Match]] = {}
        for m in self._extended:
            for key in m.teams:
                if key:
                    self._extended_by_team.setdefault(key, []).append(m)

        self._matches_by_team: Dict[str, List[Match]] = {}
        for m in self.matches:
            for key in m.teams:
                if key:
                    self._matches_by_team.setdefault(key, []).append(m)

        self._players_by_club_key: Dict[str, List[Player]] = {}
        for p in self.players:
            if p.club_key:
                self._players_by_club_key.setdefault(p.club_key, []).append(p)

        # Raw-name variants per canonical key (for display + data quality).
        variants: Dict[str, Counter] = {}
        for m in self.matches:
            for raw, key in ((m.home_name_raw, m.home_team), (m.away_name_raw, m.away_team)):
                if key and raw:
                    variants.setdefault(key, Counter())[raw] += 1
        self._name_variants = variants

        self.team_keys = frozenset(self._matches_by_team)
        self.club_keys = frozenset(self._players_by_club_key)

    # ------------------------------------------------------------------ views

    @property
    def primary_matches(self) -> List[Match]:
        """Deduplicated corpus: no overlapping Brasileirão seasons, no extended rows."""
        return self._primary

    @property
    def extended_matches(self) -> List[Match]:
        """Rows from BR-Football-Dataset.csv (opt-in source)."""
        return self._extended

    def matches_for_team(self, team_key: str, *, include_extended: bool = False) -> List[Match]:
        if include_extended:
            return (
                self._primary_by_team.get(team_key, [])
                + self._extended_by_team.get(team_key, [])
            )
        return self._primary_by_team.get(team_key, [])

    def matches_for_team_all(self, team_key: str) -> List[Match]:
        return list(self._matches_by_team.get(team_key, []))

    def players_for_club_key(self, club_key: str) -> List[Player]:
        return list(self._players_by_club_key.get(club_key, []))

    # ------------------------------------------------------------------ display

    def display_name(self, team_key: str) -> str:
        """Human-readable name for a canonical team key."""
        if team_key in CURATED_DISPLAY:
            return CURATED_DISPLAY[team_key]
        counter = self._name_variants.get(team_key)
        if counter:
            raw = counter.most_common(1)[0][0]
            # Clean state suffixes for a nicer display ("Palmeiras-SP" -> "Palmeiras").
            import re

            cleaned = re.sub(r"\s*-\s*[A-Za-z]{2,3}\s*$", "", raw).strip()
            cleaned = re.sub(r"\s*\(.*?\)\s*", " ", cleaned).strip()
            return cleaned or raw
        return team_key.replace("-", "-").title() if "-" in team_key else team_key.title()

    def name_variants(self, team_key: str, limit: int = 10) -> List[dict]:
        counter = self._name_variants.get(team_key, Counter())
        return [{"name": name, "count": count} for name, count in counter.most_common(limit)]

    # ------------------------------------------------------------------ summary

    def data_summary(self) -> dict:
        seasons = {}
        dates = []
        for m in self.matches:
            if m.season and m.season != "NA":
                seasons.setdefault(m.source, set()).add(m.season)
            if m.date:
                dates.append(m.date)
        summary = {
            "data_dir": str(self.data_dir),
            "sources": {},
            "totals": {
                "matches_all_sources": len(self.matches),
                "matches_primary": len(self._primary),
                "matches_extended": len(self._extended),
                "players": len(self.players),
                "teams_in_matches": len(self.team_keys),
                "date_range": [
                    min(dates).strftime("%Y-%m-%d"),
                    max(dates).strftime("%Y-%m-%d"),
                ] if dates else None,
            },
        }
        for source, info in SOURCE_INFO.items():
            entry = {
                "file": info["file"],
                "label": info["label"],
                "description": info["description"],
                "rows": self.source_row_counts.get(source, 0),
            }
            if source in seasons:
                entry["seasons"] = sorted(seasons[source])
            summary["sources"][source] = entry
        return summary