"""Data classes for the Brazilian Soccer knowledge graph."""

from __future__ import annotations

from dataclasses import dataclass, field
from datetime import date


@dataclass
class RawMatch:
    """One match row as loaded from a single source CSV (before merging)."""

    competition: str
    season: int | None
    match_date: date | None
    time: str | None
    home_key: str
    away_key: str
    home_raw: str
    away_raw: str
    home_goals: int | None
    away_goals: int | None
    round: str | None = None
    stage: str | None = None
    venue: str | None = None
    source: str = ""
    extras: dict = field(default_factory=dict)
    data_quality: list[str] = field(default_factory=list)


@dataclass
class Match:
    """A real-world match, merged across source files.

    ``sources`` lists every CSV that contained this fixture (priority order).
    Goals are taken from the highest-priority source that has them; when
    sources disagree the conflict is recorded in ``data_quality``.
    """

    competition: str
    season: int | None
    match_date: date | None
    time: str | None
    home_key: str
    away_key: str
    home_name: str
    away_name: str
    home_goals: int | None
    away_goals: int | None
    round: str | None = None
    stage: str | None = None
    venue: str | None = None
    sources: list[str] = field(default_factory=list)
    extras: dict = field(default_factory=dict)
    data_quality: list[str] = field(default_factory=list)

    @property
    def played(self) -> bool:
        """True when both goals are known (match can count for statistics)."""
        return self.home_goals is not None and self.away_goals is not None

    @property
    def result(self) -> str | None:
        """``H`` / ``D`` / ``A`` from the home team's perspective, or None."""
        if not self.played:
            return None
        assert self.home_goals is not None and self.away_goals is not None
        if self.home_goals > self.away_goals:
            return "H"
        if self.home_goals < self.away_goals:
            return "A"
        return "D"

    @property
    def goal_margin(self) -> int:
        if not self.played:
            return 0
        return abs(self.home_goals - self.away_goals)  # type: ignore[arg-type]

    def score(self) -> str:
        if not self.played:
            return "?"
        return f"{self.home_goals}-{self.away_goals}"  # type: ignore[f-string]

    def date_iso(self) -> str:
        return self.match_date.isoformat() if self.match_date else "unknown-date"


@dataclass
class TeamInfo:
    """A team node in the knowledge graph."""

    key: str
    display: str                       # most frequent raw name seen
    state: str | None = None
    variants: set[str] = field(default_factory=set)      # raw names seen
    keys_seen: set[str] = field(default_factory=set)     # canonical keys it maps to (should be 1)
    competitions: set[str] = field(default_factory=set)
    seasons: set[int] = field(default_factory=set)
    home_matches: int = 0
    away_matches: int = 0


@dataclass
class Player:
    """A FIFA player record (curated columns + full raw row in ``extras``)."""

    id: int | None
    name: str
    name_folded: str
    age: int | None = None
    nationality: str = ""
    overall: int | None = None
    potential: int | None = None
    club: str = ""
    club_key: str | None = None
    position: str = ""
    jersey: int | None = None
    height: str = ""
    weight: str = ""
    value: str = ""
    wage: str = ""
    extras: dict = field(default_factory=dict)


@dataclass
class FileInfo:
    """Provenance information for one loaded CSV."""

    filename: str
    path: str
    rows: int
    competition: str
    seasons: list[int]
    source_url: str = ""
    license: str = ""
    description: str = ""


@dataclass
class LoadedData:
    """Everything loaded from ``data/kaggle`` (raw, not yet merged)."""

    raw_matches: list[RawMatch]
    players: list[Player]
    files: list[FileInfo]