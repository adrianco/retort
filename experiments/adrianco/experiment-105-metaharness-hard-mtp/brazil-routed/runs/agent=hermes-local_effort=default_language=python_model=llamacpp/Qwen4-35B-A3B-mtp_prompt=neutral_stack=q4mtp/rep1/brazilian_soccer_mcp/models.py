"""Data model for matches and players."""

from __future__ import annotations

from dataclasses import dataclass, field
from datetime import date


@dataclass
class Match:
    """A single match, normalized across the five match datasets.

    ``home_key``/``away_key`` are the akeys of the canonical team labels and
    are used for grouping, head-to-head records and cross-file deduplication.
    """

    uid: str                       # f"{source}:{line_number}"
    source: str                    # CSV file name
    competition: str               # competition key (see normalize.COMPETITIONS)
    competition_label: str
    season: int | None
    date: date | None
    time: str | None
    home_team: str                 # raw name as it appears in the file
    away_team: str
    home_label: str                # canonical display label
    away_label: str
    home_key: str                  # akey(home_label)
    away_key: str                  # akey(away_label)
    home_goals: int | None
    away_goals: int | None
    round: str | None = None       # league round or cup round
    stage: str | None = None       # tournament stage (Libertadores)
    extras: dict = field(default_factory=dict)  # e.g. corners/shots/attacks

    @property
    def has_score(self) -> bool:
        return self.home_goals is not None and self.away_goals is not None

    def result(self) -> str | None:
        """'home' | 'draw' | 'away' | None (when score unknown)."""
        if not self.has_score:
            return None
        assert self.home_goals is not None and self.away_goals is not None
        if self.home_goals > self.away_goals:
            return "home"
        if self.home_goals < self.away_goals:
            return "away"
        return "draw"

    def margin(self) -> int | None:
        if not self.has_score:
            return None
        assert self.home_goals is not None and self.away_goals is not None
        return abs(self.home_goals - self.away_goals)

    def dedup_key(self) -> tuple:
        return (
            self.date.isoformat() if self.date else None,
            self.home_key,
            self.away_key,
            self.home_goals,
            self.away_goals,
            self.competition,
        )

    def to_dict(self) -> dict:
        return {
            "date": self.date.isoformat() if self.date else None,
            "time": self.time,
            "competition": self.competition_label,
            "season": self.season,
            "home_team": self.home_label,
            "away_team": self.away_label,
            "home_goals": self.home_goals,
            "away_goals": self.away_goals,
            "score": (
                f"{self.home_goals}-{self.away_goals}" if self.has_score else None
            ),
            "result": self.result(),
            "round": self.round,
            "stage": self.stage,
            "source": self.source,
        }


@dataclass
class Player:
    """A player from the FIFA database (curated fields + raw attributes)."""

    id: str
    name: str
    age: int | None
    nationality: str
    overall: int | None
    potential: int | None
    club: str
    position: str
    jersey_number: int | None
    height: str
    weight: str
    value: str
    wage: str
    preferred_foot: str
    attributes: dict = field(default_factory=dict)  # remaining raw columns

    def summary(self) -> dict:
        return {
            "name": self.name,
            "age": self.age,
            "nationality": self.nationality,
            "club": self.club,
            "position": self.position,
            "overall": self.overall,
            "potential": self.potential,
            "jersey_number": self.jersey_number,
        }

    def to_dict(self) -> dict:
        data = self.summary()
        data.update({
            "id": self.id,
            "height": self.height,
            "weight": self.weight,
            "value": self.value,
            "wage": self.wage,
            "preferred_foot": self.preferred_foot,
        })
        if self.attributes:
            data["attributes"] = self.attributes
        return data


@dataclass
class SkippedRow:
    """A dataset row that could not be loaded, with the reason."""

    source: str
    line: int
    reason: str
    raw: str
    context: dict = field(default_factory=dict)
    # ``context`` carries parsed date/team/season info for rows that were
    # skipped only because of a missing score; the store uses it to backfill
    # league tables from secondary sources.