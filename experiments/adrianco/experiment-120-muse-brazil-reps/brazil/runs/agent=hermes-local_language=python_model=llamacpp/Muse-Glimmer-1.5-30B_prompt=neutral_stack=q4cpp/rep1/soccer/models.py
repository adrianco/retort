"""Unified data models for the six source CSVs."""
from dataclasses import dataclass, field
from datetime import date
from typing import Optional


@dataclass(frozen=True)
class Match:
    date: Optional[date]
    home_team: str
    away_team: str
    home_goals: int
    away_goals: int
    season: Optional[int] = None
    competition: str = "Unknown"
    round: Optional[str] = None
    stage: Optional[str] = None
    home_state: Optional[str] = None
    away_state: Optional[str] = None
    stadium: Optional[str] = None
    source: str = ""
    extras: dict = field(default_factory=dict)

    @property
    def total_goals(self) -> int:
        return self.home_goals + self.away_goals

    @property
    def winner(self) -> Optional[str]:
        if self.home_goals > self.away_goals:
            return self.home_team
        if self.away_goals > self.home_goals:
            return self.away_team
        return None

    def to_dict(self) -> dict:
        return {
            "date": self.date.isoformat() if self.date else None,
            "home_team": self.home_team,
            "away_team": self.away_team,
            "home_goals": self.home_goals,
            "away_goals": self.away_goals,
            "score": f"{self.home_goals}-{self.away_goals}",
            "season": self.season,
            "competition": self.competition,
            "round": self.round,
            "stage": self.stage,
            "home_state": self.home_state,
            "away_state": self.away_state,
            "stadium": self.stadium,
            "source": self.source,
            "extras": self.extras,
        }


@dataclass(frozen=True)
class Player:
    id: Optional[str]
    name: str
    age: Optional[int]
    nationality: Optional[str]
    overall: Optional[int]
    potential: Optional[int]
    club: Optional[str]
    position: Optional[str]
    jersey_number: Optional[int] = None
    height: Optional[str] = None
    weight: Optional[str] = None
    raw: dict = field(default_factory=dict)

    def to_dict(self) -> dict:
        return {k: v for k, v in {
            "id": self.id, "name": self.name, "age": self.age,
            "nationality": self.nationality, "overall": self.overall,
            "potential": self.potential, "club": self.club,
            "position": self.position, "jersey_number": self.jersey_number,
            "height": self.height, "weight": self.weight,
        }.items() if v is not None}
