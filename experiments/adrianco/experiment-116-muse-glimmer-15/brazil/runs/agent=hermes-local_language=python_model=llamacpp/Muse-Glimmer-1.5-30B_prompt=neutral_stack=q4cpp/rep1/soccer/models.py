"""Dataclasses for matches and players."""
from __future__ import annotations

from dataclasses import dataclass, field
from datetime import date


@dataclass(frozen=True)
class Match:
    date: date | None
    home: str          # display name (suffix removed)
    away: str
    home_key: str      # canonical key from normalize_team
    away_key: str
    home_goal: int
    away_goal: int
    season: int | None
    competition: str
    source: str
    round: int | None = None
    stage: str | None = None
    stadium: str | None = None
    home_state: str | None = None
    away_state: str | None = None
    extra: dict = field(default_factory=dict)  # corners/attacks/shots for BR dataset

    @property
    def total_goals(self) -> int:
        return self.home_goal + self.away_goal

    @property
    def margin(self) -> int:
        return abs(self.home_goal - self.away_goal)

    def winner(self) -> str | None:
        """Display name of winning team, or None for a draw."""
        if self.home_goal > self.away_goal:
            return self.home
        if self.away_goal > self.home_goal:
            return self.away
        return None

    def to_dict(self) -> dict:
        return {
            "date": self.date.isoformat() if self.date else None,
            "home_team": self.home, "away_team": self.away,
            "home_goal": self.home_goal, "away_goal": self.away_goal,
            "season": self.season, "competition": self.competition,
            "source": self.source, "round": self.round, "stage": self.stage,
            "stadium": self.stadium, "home_state": self.home_state,
            "away_state": self.away_state, "extra": self.extra,
        }


@dataclass(frozen=True)
class Player:
    player_id: str
    name: str
    age: int | None
    nationality: str | None
    overall: int | None
    potential: int | None
    club: str | None
    position: str | None
    jersey_number: int | None
    height: str | None = None
    weight: str | None = None
    skills: dict = field(default_factory=dict)

    def to_dict(self) -> dict:
        return {
            "id": self.player_id, "name": self.name, "age": self.age,
            "nationality": self.nationality, "overall": self.overall,
            "potential": self.potential, "club": self.club,
            "position": self.position, "jersey_number": self.jersey_number,
            "height": self.height, "weight": self.weight, "skills": self.skills,
        }
