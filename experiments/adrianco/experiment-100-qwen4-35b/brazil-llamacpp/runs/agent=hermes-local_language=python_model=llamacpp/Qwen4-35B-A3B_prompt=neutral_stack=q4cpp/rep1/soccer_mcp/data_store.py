"""Loading and indexing of the Brazilian soccer datasets in ``data/kaggle/``.

All five match files are merged into one list of :class:`Match` records with
a canonical competition name, canonical team keys and parsed dates.  The
FIFA player file is loaded into a list of dicts with the interesting columns
kept.

Because several datasets cover the same real-world matches (e.g. the
Brasileirão file and the 2003-2019 historical file both contain 2012-2019),
every match carries a ``primary`` flag marking it as the authoritative
record for its competition/season.  Aggregate statistics use only primary
records; search results de-duplicate across sources.

Competition groups (canonical):
    Brasileirao     <- Brasileirao_Matches.csv (2012-2022),
                       novo_campeonato_brasileiro.csv (2003-2011),
                       BR-Football-Dataset.csv "Serie A" (2023)
    Copa do Brasil  <- Brazilian_Cup_Matches.csv (2012-2021),
                       BR-Football-Dataset.csv "Copa do Brasil" (2022+)
    Libertadores    <- Libertadores_Matches.csv
    Serie B / Serie C <- BR-Football-Dataset.csv only
"""

from __future__ import annotations

import csv
import os
from dataclasses import dataclass, field
from datetime import datetime
from typing import Any

from .normalize import normalize_team_name, parse_datetime

DATA_DIR = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "data", "kaggle")

BRASILEIRAO_FILE = "Brasileirao_Matches.csv"
CUP_FILE = "Brazilian_Cup_Matches.csv"
LIBERTADORES_FILE = "Libertadores_Matches.csv"
EXTENDED_FILE = "BR-Football-Dataset.csv"
HISTORICAL_FILE = "novo_campeonato_brasileiro.csv"
FIFA_FILE = "fifa_data.csv"

MATCH_FILES = (BRASILEIRAO_FILE, CUP_FILE, LIBERTADORES_FILE, EXTENDED_FILE, HISTORICAL_FILE)

# Canonical competition names used by the "Serie A"/"Serie B"/"Serie C"
# tournament column of the extended dataset.
_EXTENDED_COMPETITION_MAP = {
    "serie a": "Brasileirao",
    "copa do brasil": "Copa do Brasil",
    "serie b": "Serie B",
    "serie c": "Serie C",
}

_FIFA_COLUMNS = (
    "ID", "Name", "Age", "Nationality", "Overall", "Potential", "Club",
    "Position", "Jersey Number", "Height", "Weight", "Preferred Foot",
)


@dataclass
class Match:
    """One match record, unified across all source files."""

    competition: str                 # canonical group name
    competition_raw: str             # competition label as found in the source
    source: str                      # source file name
    primary: bool                    # authoritative record for aggregation?
    date: datetime | None
    season: str | None
    round: str | None                # round number (league/cup) ...
    stage: str | None                # ... or tournament stage (Libertadores)
    home_team: str                   # raw home team name as recorded
    away_team: str                   # raw away team name as recorded
    home_key: str                    # canonical home team key
    away_key: str                    # canonical away team key
    home_state: str | None = None
    away_state: str | None = None
    home_goal: int | None = None
    away_goal: int | None = None
    stadium: str | None = None
    winner: str | None = None        # historical file "Vencedor" column
    extra: dict[str, Any] = field(default_factory=dict)  # e.g. corners/shots

    @property
    def date_iso(self) -> str | None:
        return self.date.date().isoformat() if self.date else None

    def to_dict(self) -> dict[str, Any]:
        d: dict[str, Any] = {
            "date": self.date_iso,
            "competition": self.competition,
            "season": self.season,
            "home_team": self.home_team,
            "away_team": self.away_team,
            "home_goal": self.home_goal,
            "away_goal": self.away_goal,
            "source": self.source,
        }
        if self.round:
            d["round"] = self.round
        if self.stage:
            d["stage"] = self.stage
        if self.home_state:
            d["home_state"] = self.home_state
        if self.away_state:
            d["away_state"] = self.away_state
        if self.stadium:
            d["stadium"] = self.stadium
        if self.extra:
            d["stats"] = self.extra
        return d


def _to_int(value: Any) -> int | None:
    if value is None:
        return None
    s = str(value).strip()
    if not s:
        return None
    try:
        return int(float(s))
    except ValueError:
        return None


def _read_csv(path: str) -> list[dict[str, str]]:
    # utf-8-sig handles the BOM present in some files (e.g. fifa_data.csv)
    with open(path, newline="", encoding="utf-8-sig") as fh:
        return list(csv.DictReader(fh))


class DataStore:
    """In-memory dataset holding all matches and players."""

    def __init__(self, data_dir: str = DATA_DIR):
        self.data_dir = data_dir
        self.matches: list[Match] = []
        self.players: list[dict[str, Any]] = []
        self.file_counts: dict[str, int] = {}
        # canonical team key -> match indices, for fast team lookups
        self.team_index: dict[str, list[int]] = {}
        self._loaded = False

    # -- loading ---------------------------------------------------------

    def load(self) -> "DataStore":
        if self._loaded:
            return self
        self._load_brasileirao()
        self._load_cup()
        self._load_libertadores()
        self._load_historical()
        self._load_extended()
        self._load_players()
        self._build_index()
        self._loaded = True
        return self

    def _add(self, match: Match, count_key: str) -> None:
        self.matches.append(match)
        self.file_counts[count_key] = self.file_counts.get(count_key, 0) + 1

    def _load_brasileirao(self) -> None:
        for row in _read_csv(os.path.join(self.data_dir, BRASILEIRAO_FILE)):
            self._add(Match(
                competition="Brasileirao",
                competition_raw="Brasileirao Serie A",
                source=BRASILEIRAO_FILE,
                primary=True,
                date=parse_datetime(row.get("datetime", "")),
                season=(row.get("season") or "").strip() or None,
                round=(row.get("round") or "").strip() or None,
                stage=None,
                home_team=row["home_team"],
                away_team=row["away_team"],
                home_key=normalize_team_name(row["home_team"]),
                away_key=normalize_team_name(row["away_team"]),
                home_state=(row.get("home_team_state") or "").strip() or None,
                away_state=(row.get("away_team_state") or "").strip() or None,
                home_goal=_to_int(row.get("home_goal")),
                away_goal=_to_int(row.get("away_goal")),
            ), BRASILEIRAO_FILE)

    def _load_cup(self) -> None:
        for row in _read_csv(os.path.join(self.data_dir, CUP_FILE)):
            self._add(Match(
                competition="Copa do Brasil",
                competition_raw="Copa do Brasil",
                source=CUP_FILE,
                primary=True,
                date=parse_datetime(row.get("datetime", "")),
                season=(row.get("season") or "").strip() or None,
                round=(row.get("round") or "").strip() or None,
                stage=None,
                home_team=row["home_team"],
                away_team=row["away_team"],
                home_key=normalize_team_name(row["home_team"]),
                away_key=normalize_team_name(row["away_team"]),
                home_goal=_to_int(row.get("home_goal")),
                away_goal=_to_int(row.get("away_goal")),
            ), CUP_FILE)

    def _load_libertadores(self) -> None:
        for row in _read_csv(os.path.join(self.data_dir, LIBERTADORES_FILE)):
            season = (row.get("season") or "").strip()
            if season.upper() == "NA":  # placeholder, not a real season
                season = ""
            self._add(Match(
                competition="Libertadores",
                competition_raw="Copa Libertadores",
                source=LIBERTADORES_FILE,
                primary=True,
                date=parse_datetime(row.get("datetime", "")),
                season=season or None,
                round=None,
                stage=(row.get("stage") or "").strip() or None,
                home_team=row["home_team"],
                away_team=row["away_team"],
                home_key=normalize_team_name(row["home_team"]),
                away_key=normalize_team_name(row["away_team"]),
                home_goal=_to_int(row.get("home_goal")),
                away_goal=_to_int(row.get("away_goal")),
            ), LIBERTADORES_FILE)

    def _load_historical(self) -> None:
        for row in _read_csv(os.path.join(self.data_dir, HISTORICAL_FILE)):
            season = (row.get("Ano") or "").strip()
            self._add(Match(
                competition="Brasileirao",
                competition_raw="Campeonato Brasileiro (historical)",
                source=HISTORICAL_FILE,
                # 2003-2011 only: 2012+ is covered by the dedicated file
                primary=season <= "2011",
                date=parse_datetime(row.get("Data", "")),
                season=season or None,
                round=(row.get("Rodada") or "").strip() or None,
                stage=None,
                home_team=row["Equipe_mandante"],
                away_team=row["Equipe_visitante"],
                home_key=normalize_team_name(row["Equipe_mandante"]),
                away_key=normalize_team_name(row["Equipe_visitante"]),
                home_state=(row.get("Mandante_UF") or "").strip() or None,
                away_state=(row.get("Visitante_UF") or "").strip() or None,
                home_goal=_to_int(row.get("Gols_mandante")),
                away_goal=_to_int(row.get("Gols_visitante")),
                stadium=(row.get("Arena") or "").strip() or None,
                winner=(row.get("Vencedor") or "").strip() or None,
            ), HISTORICAL_FILE)

    def _load_extended(self) -> None:
        for row in _read_csv(os.path.join(self.data_dir, EXTENDED_FILE)):
            tournament = (row.get("tournament") or "").strip()
            competition = _EXTENDED_COMPETITION_MAP.get(tournament.lower(), tournament)
            season = (row.get("date") or "")[:4] or None
            # BR-Football overlaps the dedicated files for 2014-2022; treat
            # it as authoritative only where no other source covers the match
            # (2023+, and the Serie B / Serie C competitions).
            primary = competition in ("Serie B", "Serie C") or (season or "") >= "2023"
            date = parse_datetime(row.get("date", ""))
            match = Match(
                competition=competition,
                competition_raw=tournament,
                source=EXTENDED_FILE,
                primary=primary,
                date=date,
                season=season,
                round=None,
                stage=None,
                home_team=row["home"],
                away_team=row["away"],
                home_key=normalize_team_name(row["home"]),
                away_key=normalize_team_name(row["away"]),
                home_goal=_to_int(row.get("home_goal")),
                away_goal=_to_int(row.get("away_goal")),
                extra={
                    "time": (row.get("time") or "").strip() or None,
                    "home_corner": _to_int(row.get("home_corner")),
                    "away_corner": _to_int(row.get("away_corner")),
                    "total_corners": _to_int(row.get("total_corners")),
                    "home_attack": _to_int(row.get("home_attack")),
                    "away_attack": _to_int(row.get("away_attack")),
                    "home_shots": _to_int(row.get("home_shots")),
                    "away_shots": _to_int(row.get("away_shots")),
                    "ht_result": (row.get("ht_result") or "").strip() or None,
                    "at_result": (row.get("at_result") or "").strip() or None,
                },
            )
            self._add(match, EXTENDED_FILE)

    def _load_players(self) -> None:
        from .normalize import parse_height_cm, parse_weight_kg

        for row in _read_csv(os.path.join(self.data_dir, FIFA_FILE)):
            player: dict[str, Any] = {col: (row.get(col) or "").strip() for col in _FIFA_COLUMNS}
            player["Overall"] = _to_int(player.get("Overall"))
            player["Potential"] = _to_int(player.get("Potential"))
            player["Age"] = _to_int(player.get("Age"))
            player["jersey"] = _to_int(player.get("Jersey Number"))
            player["height_cm"] = parse_height_cm(player.get("Height", ""))
            player["weight_kg"] = parse_weight_kg(player.get("Weight", ""))
            player["club_key"] = normalize_team_name(player.get("Club", ""))
            self.players.append(player)
        self.file_counts[FIFA_FILE] = len(self.players)

    def _build_index(self) -> None:
        for i, m in enumerate(self.matches):
            for key in (m.home_key, m.away_key):
                if key:
                    self.team_index.setdefault(key, []).append(i)

    # -- convenience ------------------------------------------------------

    @property
    def competitions(self) -> list[str]:
        return sorted({m.competition for m in self.matches})

    @property
    def seasons(self) -> list[str]:
        return sorted({m.season for m in self.matches if m.season})


_store: DataStore | None = None


def get_store(data_dir: str = DATA_DIR) -> DataStore:
    """Return the process-wide lazily-loaded :class:`DataStore`."""
    global _store
    if _store is None or _store.data_dir != data_dir:
        _store = DataStore(data_dir).load()
    return _store