"""Loading and indexing of the Brazilian soccer datasets.

Six CSV files live in ``data/kaggle/`` (see TASK.md for sources and
licenses). This module loads them once into memory and exposes:

* ``Match`` / ``Player`` dataclasses with canonical, cross-file consistent
  team ids (via :class:`~soccer_mcp.normalization.TeamRegistry`), parsed
  dates and nullable goal counts ("NA"/"-" placeholders become ``None``).
* Indexes (by team, season, competition) so that every query answered by
  the MCP server runs in milliseconds — well inside the 2s/5s budgets.
* A :class:`SoccerStore` singleton (``get_store``) shared by the server,
  the query engine and the tests.

Source-of-truth policy for the Brasileirão (documented in the README):

* 2003-2011  -> novo_campeonato_brasileiro.csv (historical file)
* 2012-2022  -> Brasileirao_Matches.csv
* 2023       -> BR-Football-Dataset.csv (Serie A rows only)

BR-Football-Dataset.csv overlaps with the other league files for
2014-2022, so by default it only contributes to seasons the other files
do not cover (2023) plus the Série B / Série C competitions; its extra
statistics (corners, shots, attacks) are kept on each match for detail
lookups. Pass an explicit ``source`` to a query to override.
"""

from __future__ import annotations

import csv
import os
import time
from dataclasses import dataclass, field
from datetime import date
from pathlib import Path
from typing import Iterator

from .normalization import (
    COMPETITION_BRASILEIRAO,
    COMPETITION_COPA_DO_BRASIL,
    COMPETITION_LIBERTADORES,
    COMPETITION_SERIE_B,
    COMPETITION_SERIE_C,
    TeamRegistry,
    parse_date,
    parse_goals,
    parse_int,
    parse_time,
    parse_team_name,
)

DATA_DIR_ENV = "BRAZILIAN_SOCCER_DATA_DIR"
DEFAULT_DATA_SUBPATH = Path("data") / "kaggle"

# Position groups used by player queries ("forwards from São Paulo FC", ...)
POSITION_GROUPS: dict[str, frozenset[str]] = {
    "GK": frozenset({"GK"}),
    "DF": frozenset({"LB", "RB", "LWB", "RWB", "CB", "LCB", "RCB"}),
    "MF": frozenset({"LM", "RM", "LCM", "RCM", "CM", "CDM", "LDM", "RDM",
                     "CAM", "LAM", "RAM"}),
    "FW": frozenset({"LS", "ST", "RS", "LW", "RW", "LF", "CF", "RF"}),
}

_POSITION_GROUP_ALIASES = {
    "forward": "FW", "forwards": "FW", "striker": "FW", "strikers": "FW",
    "attacker": "FW", "attackers": "FW", "wife": "FW",  # (typo-tolerant NL)
    "midfielder": "MF", "midfielders": "MF", "midfield": "MF",
    "defender": "DF", "defenders": "DF", "defence": "DF", "defense": "DF",
    "goalkeeper": "GK", "goalkeepers": "GK", "keeper": "GK", "gk": "GK",
}

# Curated player attributes kept per player (everything else in the wide
# FIFA table is ignored to keep memory and parse time down).
_PLAYER_ATTRIBUTES = (
    "Crossing", "Finishing", "HeadingAccuracy", "ShortPassing", "Volleys",
    "Dribbling", "Curve", "FKAccuracy", "LongPassing", "BallControl",
    "Acceleration", "SprintSpeed", "Agility", "Reactions", "Balance",
    "ShotPower", "Jumping", "Stamina", "Strength", "LongShots", "Aggression",
    "Interceptions", "Positioning", "Vision", "Penalties", "Composure",
    "Marking", "StandingTackle", "SlidingTackle", "GKDiving", "GKHandling",
    "GKKicking", "GKPositioning", "GKReflexes",
)

_BRFOOTBALL_TOURNAMENTS = {
    "serie a": COMPETITION_BRASILEIRAO,
    "serie b": COMPETITION_SERIE_B,
    "serie c": COMPETITION_SERIE_C,
    "copa do brasil": COMPETITION_COPA_DO_BRASIL,
}


@dataclass
class Match:
    """One match from any of the match datasets."""

    match_id: str
    source: str                      # CSV file name
    competition: str                 # canonical competition name
    competition_raw: str             # as written in the file
    season: int | None
    round: str | None
    stage: str | None
    date: date | None
    time: str | None
    home_raw: str
    away_raw: str
    home_id: str                     # canonical team id
    away_id: str
    home_display: str
    away_display: str
    home_state: str | None
    away_state: str | None
    home_goals: int | None
    away_goals: int | None
    venue: str | None
    stats: dict | None = None        # BR-Football extras (corners/shots/...)

    @property
    def has_result(self) -> bool:
        return self.home_goals is not None and self.away_goals is not None

    def outcome(self) -> str:
        """'home' / 'away' / 'draw' / 'unknown'."""
        hg, ag = self.home_goals, self.away_goals
        if hg is None or ag is None:
            return "unknown"
        if hg > ag:
            return "home"
        if ag > hg:
            return "away"
        return "draw"

    def score(self) -> str:
        if not self.has_result:
            return "—"
        return f"{self.home_goals}-{self.away_goals}"

    def involves(self, team_id: str) -> bool:
        return team_id in (self.home_id, self.away_id)

    def team_id(self, team_id: str) -> str:
        """The id of *team_id* in this match, or '' if not involved."""
        return team_id if team_id in (self.home_id, self.away_id) else ""


@dataclass
class Player:
    """One player from the FIFA dataset."""

    player_id: str
    name: str
    age: int | None
    nationality: str
    overall: int | None
    potential: int | None
    club: str | None
    club_id: str | None              # canonical team id when the club is known
    position: str | None
    position_group: str | None
    jersey_number: str | None
    height: str | None
    weight: str | None
    preferred_foot: str | None
    weak_foot: str | None
    skill_moves: int | None
    international_reputation: int | None
    value: str | None
    wage: str | None
    attributes: dict = field(default_factory=dict)


def _resolve_data_dir(data_dir: str | os.PathLike[str] | None) -> Path:
    if data_dir is not None:
        return Path(data_dir)
    env = os.environ.get(DATA_DIR_ENV)
    if env:
        return Path(env)
    # package lives in <repo>/soccer_mcp/, data in <repo>/data/kaggle
    here = Path(__file__).resolve().parent
    for parent in (here, here.parent, here.parent.parent):
        candidate = parent / DEFAULT_DATA_SUBPATH
        if candidate.is_dir():
            return candidate
    raise FileNotFoundError(
        f"Could not locate the data directory (looked for "
        f"{DEFAULT_DATA_SUBPATH} near {here}). Set {DATA_DIR_ENV}.")


class SoccerStore:
    """In-memory store over all six datasets plus lookup indexes."""

    def __init__(self, data_dir: str | os.PathLike[str] | None = None):
        self.data_dir = _resolve_data_dir(data_dir)
        self.registry = TeamRegistry()
        self.matches: list[Match] = []
        self.players: list[Player] = []
        self.by_team: dict[str, list[int]] = {}
        self.by_season: dict[int, list[int]] = {}
        self.by_competition: dict[str, list[int]] = {}
        self.by_nationality: dict[str, list[int]] = {}
        self.by_club: dict[str, list[int]] = {}
        self.load_stats: dict = {}
        self._graph = None
        self._team_pattern_cache: list | None = None
        self._load()

    # -- loading -----------------------------------------------------------

    def _load(self) -> None:
        started = time.perf_counter()
        files = {
            "Brasileirao_Matches.csv": self._load_brasileirao,
            "Brazilian_Cup_Matches.csv": self._load_cup,
            "Libertadores_Matches.csv": self._load_libertadores,
            "BR-Football-Dataset.csv": self._load_brfootball,
            "novo_campeonato_brasileiro.csv": self._load_historical,
            "fifa_data.csv": self._load_fifa,
        }
        per_file: dict[str, int] = {}
        for name, loader in files.items():
            path = self.data_dir / name
            if not path.is_file():
                raise FileNotFoundError(f"Missing dataset file: {path}")
            per_file[name] = loader(path)
        self.registry.finalize()
        self._build_indexes()
        self.load_stats = {
            "load_seconds": round(time.perf_counter() - started, 3),
            "rows_per_file": per_file,
            "matches": len(self.matches),
            "players": len(self.players),
            "teams": len(self.registry.all_ids()),
        }

    @staticmethod
    def _rows(path: Path) -> Iterator[dict]:
        with open(path, newline="", encoding="utf-8-sig") as fh:
            yield from csv.DictReader(fh)

    def _register(self, raw: str) -> tuple[str, str, str | None]:
        """Register a raw team name; return (canonical_id, display, state)."""
        cid = self.registry.register_raw(raw)
        return cid, self.registry.display(cid), parse_team_name(raw).state

    def _make_match(self, source: str, competition: str, competition_raw: str,
                    season, round_, stage, dt_raw, time_raw,
                    home_raw, away_raw, home_goals, away_goals,
                    venue=None, stats=None) -> Match:
        home_id, home_display, home_state = self._register(home_raw)
        away_id, away_display, away_state = self._register(away_raw)
        return Match(
            match_id=f"{source}:{len(self.matches)}",
            source=source,
            competition=competition,
            competition_raw=competition_raw,
            season=parse_int(str(season)) if season not in (None, "") else None,
            round=round_ if round_ not in (None, "") else None,
            stage=stage,
            date=parse_date(dt_raw),
            time=parse_time(time_raw),
            home_raw=home_raw,
            away_raw=away_raw,
            home_id=home_id,
            away_id=away_id,
            home_display=home_display,
            away_display=away_display,
            home_state=home_state,
            away_state=away_state,
            home_goals=parse_goals(home_goals),
            away_goals=parse_goals(away_goals),
            venue=venue or None,
            stats=stats,
        )

    def _load_brasileirao(self, path: Path) -> int:
        count = 0
        for row in self._rows(path):
            self.matches.append(self._make_match(
                source="Brasileirao_Matches.csv",
                competition=COMPETITION_BRASILEIRAO,
                competition_raw="Brasileirão (Série A)",
                season=row.get("season"),
                round_=row.get("round"),
                stage=None,
                dt_raw=row.get("datetime"),
                time_raw=None,
                home_raw=row.get("home_team", ""),
                away_raw=row.get("away_team", ""),
                home_goals=row.get("home_goal"),
                away_goals=row.get("away_goal"),
            ))
            count += 1
        return count

    def _load_cup(self, path: Path) -> int:
        count = 0
        for row in self._rows(path):
            self.matches.append(self._make_match(
                source="Brazilian_Cup_Matches.csv",
                competition=COMPETITION_COPA_DO_BRASIL,
                competition_raw="Copa do Brasil",
                season=row.get("season"),
                round_=row.get("round"),
                stage=None,
                dt_raw=row.get("datetime"),
                time_raw=None,
                home_raw=row.get("home_team", ""),
                away_raw=row.get("away_team", ""),
                home_goals=row.get("home_goal"),
                away_goals=row.get("away_goal"),
            ))
            count += 1
        return count

    def _load_libertadores(self, path: Path) -> int:
        count = 0
        for row in self._rows(path):
            season = row.get("season")
            self.matches.append(self._make_match(
                source="Libertadores_Matches.csv",
                competition=COMPETITION_LIBERTADORES,
                competition_raw="Copa Libertadores",
                season=None if season == "NA" else season,
                round_=None,
                stage=row.get("stage"),
                dt_raw=row.get("datetime"),
                time_raw=None,
                home_raw=row.get("home_team", ""),
                away_raw=row.get("away_team", ""),
                home_goals=row.get("home_goal"),
                away_goals=row.get("away_goal"),
            ))
            count += 1
        return count

    def _load_brfootball(self, path: Path) -> int:
        count = 0
        for row in self._rows(path):
            tournament = (row.get("tournament") or "").strip()
            competition = _BRFOOTBALL_TOURNAMENTS.get(
                tournament.lower().replace("é", "e"), tournament)
            dt = row.get("date")
            season = None
            if dt:
                year = parse_date(dt)
                season = year.year if year else None
            stats = None
            if row.get("home_corner") or row.get("home_shots"):
                stats = {
                    "home_corner": parse_goals(row.get("home_corner")),
                    "away_corner": parse_goals(row.get("away_corner")),
                    "home_attack": parse_goals(row.get("home_attack")),
                    "away_attack": parse_goals(row.get("away_attack")),
                    "home_shots": parse_goals(row.get("home_shots")),
                    "away_shots": parse_goals(row.get("away_shots")),
                    "total_corners": parse_goals(row.get("total_corners")),
                    "ht_result": row.get("ht_result") or None,
                    "at_result": row.get("at_result") or None,
                }
            self.matches.append(self._make_match(
                source="BR-Football-Dataset.csv",
                competition=competition or tournament,
                competition_raw=tournament,
                season=season,
                round_=None,
                stage=None,
                dt_raw=dt,
                time_raw=row.get("time"),
                home_raw=row.get("home", ""),
                away_raw=row.get("away", ""),
                home_goals=row.get("home_goal"),
                away_goals=row.get("away_goal"),
                stats=stats,
            ))
            count += 1
        return count

    def _load_historical(self, path: Path) -> int:
        count = 0
        for row in self._rows(path):
            self.matches.append(self._make_match(
                source="novo_campeonato_brasileiro.csv",
                competition=COMPETITION_BRASILEIRAO,
                competition_raw="Campeonato Brasileiro (histórico)",
                season=row.get("Ano"),
                round_=row.get("Rodada"),
                stage=None,
                dt_raw=row.get("Data"),
                time_raw=None,
                home_raw=row.get("Equipe_mandante", ""),
                away_raw=row.get("Equipe_visitante", ""),
                home_goals=row.get("Gols_mandante"),
                away_goals=row.get("Gols_visitante"),
                venue=row.get("Arena"),
            ))
            count += 1
        return count

    def _load_fifa(self, path: Path) -> int:
        count = 0
        for row in self._rows(path):
            name = (row.get("Name") or "").strip()
            if not name:
                continue
            club = (row.get("Club") or "").strip() or None
            club_id = None
            if club:
                club_id = self.registry.register_raw(club)
            position = (row.get("Position") or "").strip().upper() or None
            position_group = None
            if position:
                for group, positions in POSITION_GROUPS.items():
                    if position in positions:
                        position_group = group
                        break
            attributes = {}
            for attr in _PLAYER_ATTRIBUTES:
                value = parse_int(row.get(attr))
                if value is not None:
                    attributes[attr] = value
            self.players.append(Player(
                player_id=(row.get("ID") or "").strip() or f"fifa:{count}",
                name=name,
                age=parse_int(row.get("Age")),
                nationality=(row.get("Nationality") or "").strip(),
                overall=parse_int(row.get("Overall")),
                potential=parse_int(row.get("Potential")),
                club=club,
                club_id=club_id,
                position=position,
                position_group=position_group,
                jersey_number=(row.get("Jersey Number") or "").strip() or None,
                height=(row.get("Height") or "").strip() or None,
                weight=(row.get("Weight") or "").strip() or None,
                preferred_foot=(row.get("Preferred Foot") or "").strip() or None,
                weak_foot=(row.get("Weak Foot") or "").strip() or None,
                skill_moves=parse_int(row.get("Skill Moves")),
                international_reputation=parse_int(
                    row.get("International Reputation")),
                value=(row.get("Value") or "").strip() or None,
                wage=(row.get("Wage") or "").strip() or None,
                attributes=attributes,
            ))
            count += 1
        return count

    # -- indexes -----------------------------------------------------------

    def _build_indexes(self) -> None:
        for idx, m in enumerate(self.matches):
            self.by_team.setdefault(m.home_id, []).append(idx)
            if m.away_id != m.home_id:
                self.by_team.setdefault(m.away_id, []).append(idx)
            if m.season is not None:
                self.by_season.setdefault(m.season, []).append(idx)
            self.by_competition.setdefault(m.competition, []).append(idx)
        for idx, p in enumerate(self.players):
            self.by_nationality.setdefault(p.nationality.lower(), []).append(idx)
            if p.club_id:
                self.by_club.setdefault(p.club_id, []).append(idx)

    # -- convenience -------------------------------------------------------

    @property
    def graph(self):
        """Lazily built knowledge graph (see knowledge_graph.py)."""
        graph = getattr(self, "_graph", None)
        if graph is None:
            from .knowledge_graph import KnowledgeGraph
            graph = KnowledgeGraph.build(self)
            self._graph = graph
        return graph

    def match_dicts(self, indices, include_stats: bool = False) -> list[dict]:
        from .queries import serialize_match
        return [serialize_match(self.matches[i], include_stats=include_stats)
                for i in indices]


_STORE: SoccerStore | None = None


def get_store(data_dir: str | os.PathLike[str] | None = None) -> SoccerStore:
    """Return the process-wide store, loading it on first use."""
    global _STORE
    if _STORE is None:
        _STORE = SoccerStore(data_dir)
    return _STORE


def reset_store() -> None:
    """Drop the singleton (used by tests)."""
    global _STORE
    _STORE = None