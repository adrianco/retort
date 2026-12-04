"""In-memory dataset and query operations over matches and players.

All public query methods take plain Python values (team names, competition
names, seasons, dates) and return dataclasses or lists, so they can be used
directly from tests, the natural-language front end and the MCP server.
"""

from __future__ import annotations

from collections import Counter, defaultdict
from dataclasses import dataclass, field
from datetime import date
from pathlib import Path
from typing import Iterable

from .loaders import Match, Player, load_all
from .normalize import base_team_name, canonical_competition, normalize_key, state_of, team_key

POSITION_GROUPS: dict[str, frozenset[str]] = {
    "goalkeeper": frozenset({"GK"}),
    "defender": frozenset({"CB", "LCB", "RCB", "LB", "RB", "LWB", "RWB"}),
    "midfielder": frozenset({"CDM", "LDM", "RDM", "CM", "LCM", "RCM", "LM", "RM", "CAM", "LAM", "RAM"}),
    "forward": frozenset({"ST", "CF", "LF", "RF", "LW", "RW", "LS", "RS"}),
}
VENUES = ("any", "home", "away")


class UnknownEntityError(ValueError):
    """Raised when a team or competition name cannot be resolved."""


@dataclass
class TeamRecord:
    team: str
    matches: int = 0
    wins: int = 0
    draws: int = 0
    losses: int = 0
    goals_for: int = 0
    goals_against: int = 0

    @property
    def win_rate(self) -> float:
        return round(100 * self.wins / self.matches, 1) if self.matches else 0.0


@dataclass
class HeadToHead:
    team_a: str
    team_b: str
    matches: list[Match] = field(default_factory=list)
    a_wins: int = 0
    draws: int = 0
    b_wins: int = 0
    a_goals: int = 0
    b_goals: int = 0


@dataclass
class StandingRow:
    position: int
    team: str
    played: int = 0
    wins: int = 0
    draws: int = 0
    losses: int = 0
    goals_for: int = 0
    goals_against: int = 0

    @property
    def points(self) -> int:
        return 3 * self.wins + self.draws

    @property
    def goal_difference(self) -> int:
        return self.goals_for - self.goals_against


class Dataset:
    def __init__(self, matches: Iterable[Match], players: Iterable[Player]):
        self.matches: list[Match] = sorted(matches, key=lambda m: (m.date, m.home, m.away))
        self.players: list[Player] = list(players)
        self._team_matches: dict[str, list[Match]] = defaultdict(list)
        names: dict[str, Counter] = defaultdict(Counter)
        for match in self.matches:
            self._team_matches[match.home_id].append(match)
            self._team_matches[match.away_id].append(match)
            names[match.home_id][match.home] += 1
            names[match.away_id][match.away] += 1
        self._team_display = {key: counter.most_common(1)[0][0] for key, counter in names.items()}

    def team_mentions(self) -> dict[str, str]:
        """Lowercase phrases that refer to a team -> the team id they most likely mean.

        Phrases include the full display name ("Atletico-MG"), its base name
        ("Atletico") and the id itself. Ambiguous phrases resolve to the team with
        the most matches.
        """
        candidates: dict[str, set[str]] = defaultdict(set)
        for team_id, display in self._team_display.items():
            for phrase in {normalize_key(display), normalize_key(base_team_name(display)), team_id}:
                if phrase:
                    candidates[phrase].add(team_id)
        return {
            phrase: max(ids, key=lambda k: (len(self._team_matches[k]), k))
            for phrase, ids in candidates.items()
        }

    @classmethod
    def load(cls, data_dir: str | Path) -> "Dataset":
        matches, players = load_all(Path(data_dir))
        return cls(matches, players)

    # ----- entity resolution -------------------------------------------------

    def resolve_team(self, name: str) -> str:
        """Return the team key for a user-supplied name (accents/state suffix tolerant)."""
        key = team_key(name)
        if not key:
            raise UnknownEntityError("Team name is empty")
        state = state_of(name)
        if state and f"{key} {state.lower()}" in self._team_display:
            return f"{key} {state.lower()}"
        if key in self._team_display:
            return key
        padded = f" {key} "
        candidates = [
            k for k in self._team_display
            if padded in f" {k} " or f" {k} " in padded
        ]
        if not candidates:
            raise UnknownEntityError(f"Unknown team: {name!r}")
        return max(candidates, key=lambda k: (len(self._team_matches[k]), k))

    def team_name(self, key: str) -> str:
        return self._team_display[key]

    def resolve_competition(self, name: str | None) -> str | None:
        if name is None or not name.strip():
            return None
        canonical = canonical_competition(name)
        if canonical is None:
            raise UnknownEntityError(f"Unknown competition: {name!r}")
        return canonical

    @property
    def seasons(self) -> list[int]:
        return sorted({m.season for m in self.matches})

    # ----- matches -----------------------------------------------------------

    def search_matches(
        self,
        team: str | None = None,
        opponent: str | None = None,
        competition: str | None = None,
        season: int | None = None,
        start: date | None = None,
        end: date | None = None,
        venue: str = "any",
        limit: int | None = None,
    ) -> list[Match]:
        """Matches newest first, filtered by any combination of criteria."""
        if venue not in VENUES:
            raise ValueError(f"venue must be one of {VENUES}")
        team_k = self.resolve_team(team) if team else None
        opp_k = self.resolve_team(opponent) if opponent else None
        comp = self.resolve_competition(competition)
        source = self._team_matches.get(team_k, []) if team_k else self.matches
        result = []
        for match in source:
            if team_k and not _venue_ok(match, team_k, venue):
                continue
            if opp_k and not _opponent_ok(match, opp_k, team_k):
                continue
            if comp and match.competition != comp:
                continue
            if season is not None and match.season != season:
                continue
            if start and match.date < start:
                continue
            if end and match.date > end:
                continue
            result.append(match)
        result.sort(key=lambda m: (m.date, m.home, m.away), reverse=True)
        return result[:limit] if limit else result

    def finals(self, competition: str, season: int | None = None) -> list[Match]:
        """Final-round matches of a knockout competition, per season (newest first).

        Libertadores labels its final stage. Copa do Brasil has only round numbers, so
        its final is taken to be the highest-numbered round of a season when that round
        is a single tie (at most two matches); otherwise the season is left out.
        """
        comp = self.resolve_competition(competition)
        if comp not in ("Copa do Brasil", "Copa Libertadores"):
            raise ValueError(f"finals are only defined for knockout competitions, not {comp}")
        by_season: dict[int, list[Match]] = defaultdict(list)
        for match in self.search_matches(competition=comp, season=season):
            by_season[match.season].append(match)
        result: list[Match] = []
        for season_matches in by_season.values():
            labelled = [m for m in season_matches if normalize_key(m.stage) == "final"]
            if labelled:
                result.extend(labelled)
                continue
            rounds = [int(m.stage.split()[-1]) for m in season_matches
                      if m.stage.startswith("Round ") and m.stage.split()[-1].isdigit()]
            if rounds:
                top = max(rounds)
                final_round = [m for m in season_matches if m.stage == f"Round {top}"]
                # A final is one tie (at most two legs). A larger top round is a whole
                # phase, so the final cannot be identified from round numbers alone.
                if len(final_round) <= 2:
                    result.extend(final_round)
        return sorted(result, key=lambda m: (m.date, m.home, m.away), reverse=True)

    def team_record(
        self,
        team: str,
        season: int | None = None,
        competition: str | None = None,
        venue: str = "any",
    ) -> TeamRecord:
        key = self.resolve_team(team)
        record = TeamRecord(team=self.team_name(key))
        for match in self.search_matches(team=team, competition=competition, season=season, venue=venue):
            gf, ga = _goals_for(match, key)
            record.matches += 1
            record.goals_for += gf
            record.goals_against += ga
            outcome = _outcome(match, key)
            if outcome == "W":
                record.wins += 1
            elif outcome == "D":
                record.draws += 1
            else:
                record.losses += 1
        return record

    def head_to_head(self, team_a: str, team_b: str, competition: str | None = None,
                     season: int | None = None) -> HeadToHead:
        key_a = self.resolve_team(team_a)
        key_b = self.resolve_team(team_b)
        if key_a == key_b:
            raise ValueError("Head-to-head needs two different teams")
        h2h = HeadToHead(team_a=self.team_name(key_a), team_b=self.team_name(key_b))
        h2h.matches = self.search_matches(team=team_a, opponent=team_b, competition=competition,
                                          season=season)
        for match in h2h.matches:
            ga_, gb_ = _goals_for(match, key_a)
            h2h.a_goals += ga_
            h2h.b_goals += gb_
            outcome = _outcome(match, key_a)
            if outcome == "W":
                h2h.a_wins += 1
            elif outcome == "L":
                h2h.b_wins += 1
            else:
                h2h.draws += 1
        return h2h

    def standings(self, competition: str, season: int) -> list[StandingRow]:
        comp = self.resolve_competition(competition)
        if comp is None:
            raise UnknownEntityError("A competition is required for standings")
        rows: dict[str, StandingRow] = {}
        for match in self.search_matches(competition=comp, season=season):
            for key in (match.home_id, match.away_id):
                rows.setdefault(key, StandingRow(0, self.team_name(key)))
            for key in (match.home_id, match.away_id):
                row = rows[key]
                gf, ga = _goals_for(match, key)
                row.played += 1
                row.goals_for += gf
                row.goals_against += ga
                outcome = _outcome(match, key)
                if outcome == "W":
                    row.wins += 1
                elif outcome == "D":
                    row.draws += 1
                else:
                    row.losses += 1
        ordered = sorted(rows.values(), key=lambda r: (-r.points, -r.wins, -r.goal_difference,
                                                       -r.goals_for, r.team))
        for position, row in enumerate(ordered, start=1):
            row.position = position
        return ordered

    def season_stats(self, season: int | None = None, competition: str | None = None) -> dict:
        matches = self.search_matches(competition=competition, season=season)
        total = len(matches)
        goals = sum(m.home_goals + m.away_goals for m in matches)
        counts = Counter(m.result for m in matches)

        def pct(n: int) -> float:
            return round(100 * n / total, 1) if total else 0.0

        return {
            "matches": total,
            "goals": goals,
            "goals_per_match": round(goals / total, 2) if total else 0.0,
            "home_win_pct": pct(counts["home"]),
            "draw_pct": pct(counts["draw"]),
            "away_win_pct": pct(counts["away"]),
        }

    def biggest_wins(self, season: int | None = None, competition: str | None = None,
                     limit: int = 5) -> list[Match]:
        decisive = [m for m in self.search_matches(competition=competition, season=season)
                    if m.home_goals != m.away_goals]
        decisive.sort(key=lambda m: (-abs(m.home_goals - m.away_goals),
                                     -(m.home_goals + m.away_goals), -m.date.toordinal()))
        return decisive[:limit]

    def rank_teams(self, venue: str = "any", season: int | None = None,
                   competition: str | None = None, min_matches: int = 10,
                   limit: int = 10) -> list[TeamRecord]:
        """Teams ranked by win rate for the given venue (home/away/any)."""
        records = [self.team_record(self.team_name(key), season=season, competition=competition,
                                    venue=venue)
                   for key in self._team_matches]
        eligible = [r for r in records if r.matches >= min_matches]
        eligible.sort(key=lambda r: (-r.win_rate, -r.wins, r.team))
        return eligible[:limit]

    # ----- players -----------------------------------------------------------

    def search_players(
        self,
        name: str | None = None,
        nationality: str | None = None,
        club: str | None = None,
        position: str | None = None,
        min_overall: int | None = None,
        sort_by: str = "overall",
        limit: int = 20,
    ) -> list[Player]:
        if sort_by not in ("overall", "potential", "age", "name"):
            raise ValueError("sort_by must be one of overall, potential, age, name")
        name_k = normalize_key(name) if name else None
        nat_k = normalize_key(nationality) if nationality else None
        club_k = normalize_key(club) if club else None
        codes = None
        if position:
            codes = POSITION_GROUPS.get(position.strip().lower(), {position.strip().upper()})
        found = []
        for player in self.players:
            if name_k and not _name_matches(player.name, name_k):
                continue
            if nat_k and normalize_key(player.nationality) != nat_k:
                continue
            if club_k and not _contains_words(player.club, club_k):
                continue
            if codes and player.position.upper() not in codes:
                continue
            if min_overall is not None and (player.overall is None or player.overall < min_overall):
                continue
            found.append(player)
        if sort_by == "name":
            found.sort(key=lambda p: p.name)
        else:
            found.sort(key=lambda p: (getattr(p, sort_by) is None, -(getattr(p, sort_by) or 0),
                                      p.name))
        return found[:limit]

    def players_by_club(self, nationality: str | None = None, limit: int = 10) -> list[dict]:
        """Clubs ranked by number of matching players, with average overall rating."""
        nat_k = normalize_key(nationality) if nationality else None
        groups: dict[str, list[int]] = defaultdict(list)
        for player in self.players:
            if not player.club:
                continue
            if nat_k and normalize_key(player.nationality) != nat_k:
                continue
            groups[player.club].append(player.overall or 0)
        rows = [
            {"club": club, "players": len(ratings), "avg_overall": round(sum(ratings) / len(ratings), 1)}
            for club, ratings in groups.items()
        ]
        rows.sort(key=lambda r: (-r["players"], -r["avg_overall"], r["club"]))
        return rows[:limit]


def _venue_ok(match: Match, team_key_: str, venue: str) -> bool:
    if venue == "home":
        return match.home_id == team_key_
    if venue == "away":
        return match.away_id == team_key_
    return team_key_ in (match.home_id, match.away_id)


def _opponent_ok(match: Match, opp_key: str, team_key_: str | None) -> bool:
    if team_key_ is not None:
        other = match.away_id if match.home_id == team_key_ else match.home_id
        return other == opp_key
    return opp_key in (match.home_id, match.away_id)


def _goals_for(match: Match, key: str) -> tuple[int, int]:
    if match.home_id == key:
        return match.home_goals, match.away_goals
    return match.away_goals, match.home_goals


def _outcome(match: Match, key: str) -> str:
    gf, ga = _goals_for(match, key)
    if gf > ga:
        return "W"
    if gf < ga:
        return "L"
    return "D"


def _contains_words(text: str, needle_key: str) -> bool:
    return f" {needle_key} " in f" {normalize_key(text)} "


def _name_matches(name: str, query_key: str) -> bool:
    """Match a player name: whole-word containment, or 'First Surname' against 'F. Surname'."""
    if _contains_words(name, query_key):
        return True
    query = query_key.split()
    target = normalize_key(name).split()
    if len(query) < 2 or query[-1] not in target:
        return False
    return all(any(t[0] == q[0] for t in target) for q in query[:-1])
