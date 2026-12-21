"""Load and unify the six Kaggle CSVs in ``data/kaggle/``.

Each source file has its own columns; loaders map them onto one
:class:`Match` record. The same fixture appears in several files (e.g.
1,134 Brasileirão matches occur in both Brasileirao_Matches.csv and
novo_campeonato_brasileiro.csv), so matches are deduplicated on
``(date, normalized home, normalized away, home goals, away goals)``,
keeping the first source in priority order. Players load into
:class:`Player` records. Loading is pure stdlib (csv) and UTF-8 with BOM
tolerance.
"""
from __future__ import annotations

import csv
from collections import Counter, defaultdict
from dataclasses import dataclass, field
from datetime import date
from pathlib import Path

from .normalize import TeamNormalizer, competition_family, fold, parse_date, to_int

# Load order = dedup priority (richest/primary source first).
MATCH_FILES = [
    ("Brasileirao_Matches.csv", "Brasileirão"),
    ("Brazilian_Cup_Matches.csv", "Copa do Brasil"),
    ("Libertadores_Matches.csv", "Copa Libertadores"),
    ("BR-Football-Dataset.csv", None),  # competition from `tournament` column
    ("novo_campeonato_brasileiro.csv", "Brasileirão"),
]
PLAYER_FILE = "fifa_data.csv"


@dataclass(frozen=True)
class Match:
    date: date
    home_team: str            # display form (accents kept; suffix kept only if ambiguous)
    away_team: str
    home_goals: int
    away_goals: int
    competition: str          # canonical: Brasileirão / Copa do Brasil / ...
    season: int | None
    round: str | None = None
    stage: str | None = None
    source: str = ""
    venue: str | None = None
    home_corners: int | None = None
    away_corners: int | None = None
    home_shots: int | None = None
    away_shots: int | None = None
    home_key: str = ""        # canonical matching key, e.g. "atletico-mg"
    away_key: str = ""

    @property
    def family(self) -> str:
        return competition_family(self.competition)

    @property
    def total_goals(self) -> int:
        return self.home_goals + self.away_goals

    @property
    def result(self) -> str:
        if self.home_goals > self.away_goals:
            return "home"
        if self.away_goals > self.home_goals:
            return "away"
        return "draw"

    def involves(self, team_key: str) -> bool:
        return self.home_key == team_key or self.away_key == team_key

    def between(self, key_a: str, key_b: str) -> bool:
        return {self.home_key, self.away_key} == {key_a, key_b}

    def to_dict(self) -> dict:
        return {
            "date": self.date.isoformat(),
            "home_team": self.home_team,
            "away_team": self.away_team,
            "home_goals": self.home_goals,
            "away_goals": self.away_goals,
            "score": f"{self.home_goals}-{self.away_goals}",
            "competition": self.competition,
            "season": self.season,
            "round": self.round,
            "stage": self.stage,
            "source": self.source,
            "venue": self.venue,
            "home_corners": self.home_corners,
            "away_corners": self.away_corners,
            "home_shots": self.home_shots,
            "away_shots": self.away_shots,
        }

    def format_line(self) -> str:
        label = self.competition
        if self.stage:
            label += f" ({self.stage})"
        elif self.round:
            label += f" Round {self.round}"
        return f"{self.date.isoformat()}: {self.home_team} {self.home_goals}-{self.away_goals} {self.away_team} ({label})"


@dataclass(frozen=True)
class Player:
    player_id: str
    name: str
    age: int | None
    nationality: str
    overall: int | None
    potential: int | None
    club: str
    position: str
    jersey_number: int | None = None
    height: str = ""
    weight: str = ""
    preferred_foot: str = ""
    attributes: dict = field(default_factory=dict)

    def to_dict(self) -> dict:
        return {
            "id": self.player_id, "name": self.name, "age": self.age,
            "nationality": self.nationality, "overall": self.overall,
            "potential": self.potential, "club": self.club,
            "position": self.position, "jersey_number": self.jersey_number,
            "height": self.height, "weight": self.weight,
            "preferred_foot": self.preferred_foot,
        }

    def format_line(self) -> str:
        return (f"{self.name} - Overall: {self.overall}, Position: {self.position}, "
                f"Club: {self.club}, Nationality: {self.nationality}")


_ATTR_COLS = ["Crossing", "Finishing", "Dribbling", "BallControl", "SprintSpeed",
              "Strength", "Vision", "LongShots", "GKDiving", "GKReflexes"]


def _read_csv(path: Path) -> list[dict]:
    with open(path, encoding="utf-8-sig", newline="") as fh:
        return list(csv.DictReader(fh))


def _make_match(norm: TeamNormalizer, *, raw_date, home, away, hg, ag, competition, season=None,
                round_=None, stage=None, source="", venue=None,
                home_corners=None, away_corners=None, home_shots=None, away_shots=None):
    d = parse_date(raw_date)
    hg_i, ag_i = to_int(hg), to_int(ag)
    if d is None or hg_i is None or ag_i is None or not home or not away:
        return None
    return Match(date=d, home_team=norm.display(home), away_team=norm.display(away),
                 home_goals=hg_i, away_goals=ag_i, competition=competition,
                 season=to_int(season) if season is not None else d.year,
                 round=str(round_).strip() or None if round_ not in (None, "") else None,
                 stage=str(stage).strip() or None if stage not in (None, "") else None,
                 source=source, venue=venue or None,
                 home_corners=home_corners, away_corners=away_corners,
                 home_shots=home_shots, away_shots=away_shots,
                 home_key=norm.key(home), away_key=norm.key(away))


def _load_brasileirao(path: Path, norm: TeamNormalizer) -> list[Match]:
    out = []
    for r in _read_csv(path):
        m = _make_match(norm, raw_date=r.get("datetime"), home=r.get("home_team"), away=r.get("away_team"),
                        hg=r.get("home_goal"), ag=r.get("away_goal"), competition="Brasileirão",
                        season=r.get("season"), round_=r.get("round"), source=path.name)
        if m: out.append(m)
    return out


def _load_cup(path: Path, norm: TeamNormalizer) -> list[Match]:
    out = []
    for r in _read_csv(path):
        m = _make_match(norm, raw_date=r.get("datetime"), home=r.get("home_team"), away=r.get("away_team"),
                        hg=r.get("home_goal"), ag=r.get("away_goal"), competition="Copa do Brasil",
                        season=r.get("season"), round_=r.get("round"), source=path.name)
        if m: out.append(m)
    return out


def _load_libertadores(path: Path, norm: TeamNormalizer) -> list[Match]:
    out = []
    for r in _read_csv(path):
        m = _make_match(norm, raw_date=r.get("datetime"), home=r.get("home_team"), away=r.get("away_team"),
                        hg=r.get("home_goal"), ag=r.get("away_goal"), competition="Copa Libertadores",
                        season=r.get("season"), stage=r.get("stage"), source=path.name)
        if m: out.append(m)
    return out


def _load_br_football(path: Path, norm: TeamNormalizer) -> list[Match]:
    out = []
    for r in _read_csv(path):
        raw_comp = (r.get("tournament") or "").strip()
        comp = {"Serie A": "Brasileirão", "Serie B": "Série B", "Serie C": "Série C",
                "Copa do Brasil": "Copa do Brasil"}.get(raw_comp, raw_comp or "Unknown")
        m = _make_match(norm, raw_date=r.get("date"), home=r.get("home"), away=r.get("away"),
                        hg=r.get("home_goal"), ag=r.get("away_goal"), competition=comp,
                        home_corners=to_int(r.get("home_corner")), away_corners=to_int(r.get("away_corner")),
                        home_shots=to_int(r.get("home_shots")), away_shots=to_int(r.get("away_shots")),
                        source=path.name)
        if m: out.append(m)
    return out


def _load_novo(path: Path, norm: TeamNormalizer) -> list[Match]:
    out = []
    for r in _read_csv(path):
        m = _make_match(norm, raw_date=r.get("Data"), home=r.get("Equipe_mandante"), away=r.get("Equipe_visitante"),
                        hg=r.get("Gols_mandante"), ag=r.get("Gols_visitante"), competition="Brasileirão",
                        season=r.get("Ano"), round_=r.get("Rodada"), venue=r.get("Arena"), source=path.name)
        if m: out.append(m)
    return out


_LOADERS = {
    "Brasileirao_Matches.csv": _load_brasileirao,
    "Brazilian_Cup_Matches.csv": _load_cup,
    "Libertadores_Matches.csv": _load_libertadores,
    "BR-Football-Dataset.csv": _load_br_football,
    "novo_campeonato_brasileiro.csv": _load_novo,
}


class SoccerData:
    """Unified, deduplicated view over all match and player files."""

    def __init__(self, matches: list[Match], players: list[Player], files_loaded: list[str],
                 normalizer: TeamNormalizer | None = None):
        self.matches = sorted(matches, key=lambda m: m.date)
        self.players = players
        self.files_loaded = files_loaded
        self.normalizer = normalizer or TeamNormalizer()
        # Display name per normalized key: most common cleaned spelling wins.
        variants: dict[str, Counter] = defaultdict(Counter)
        for m in self.matches:
            variants[m.home_key][m.home_team] += 1
            variants[m.away_key][m.away_team] += 1
        self.team_display: dict[str, str] = {k: c.most_common(1)[0][0] for k, c in variants.items()}

    @staticmethod
    def _build_normalizer(base: Path) -> TeamNormalizer:
        """Pre-scan raw team names so bare forms can resolve to their unique suffix."""
        raw_names: list[str] = []
        team_cols = {"Brasileirao_Matches.csv": ("home_team", "away_team"),
                     "Brazilian_Cup_Matches.csv": ("home_team", "away_team"),
                     "Libertadores_Matches.csv": ("home_team", "away_team"),
                     "BR-Football-Dataset.csv": ("home", "away"),
                     "novo_campeonato_brasileiro.csv": ("Equipe_mandante", "Equipe_visitante")}
        for filename, cols in team_cols.items():
            path = base / filename
            if not path.exists():
                continue
            for row in _read_csv(path):
                raw_names.extend(row.get(c, "") for c in cols)
        return TeamNormalizer.from_raw_names(raw_names)

    @staticmethod
    def _deduplicate(matches: list[Match], window_days: int = 4) -> list[Match]:
        """Drop cross-file repeats: same unordered pair, same score per team,
        within `window_days`. BR-Football dates drift a day or two vs the
        other files, so exact-date dedup alone leaves ~16 duplicates/season;
        genuine return fixtures are weeks apart, so the window is safe."""
        kept: list[Match] = []
        by_fixture: dict[tuple, list[date]] = defaultdict(list)
        for m in matches:  # priority order: first source wins
            fixture = (frozenset({m.home_key, m.away_key}),
                       tuple(sorted(((m.home_key, m.home_goals), (m.away_key, m.away_goals)))))
            if any(abs((m.date - d).days) <= window_days for d in by_fixture[fixture]):
                continue
            by_fixture[fixture].append(m.date)
            kept.append(m)
        return kept

    @classmethod
    def load(cls, data_dir: str | Path = "data/kaggle") -> "SoccerData":
        base = Path(data_dir)
        norm = cls._build_normalizer(base)
        matches: list[Match] = []
        loaded: list[str] = []
        for filename, _comp in MATCH_FILES:
            path = base / filename
            if not path.exists():
                continue
            loaded.append(filename)
            matches.extend(_LOADERS[filename](path, norm))
        matches = cls._deduplicate(matches)
        players = cls._load_players(base / PLAYER_FILE) if (base / PLAYER_FILE).exists() else []
        if (base / PLAYER_FILE).exists():
            loaded.append(PLAYER_FILE)
        return cls(matches, players, loaded, norm)

    @staticmethod
    def _load_players(path: Path) -> list[Player]:
        out = []
        for r in _read_csv(path):
            if not r.get("Name") or not r.get("ID"):
                continue
            attrs = {c: to_int(r.get(c)) for c in _ATTR_COLS}
            out.append(Player(
                player_id=r["ID"], name=r["Name"], age=to_int(r.get("Age")),
                nationality=(r.get("Nationality") or "").strip(), overall=to_int(r.get("Overall")),
                potential=to_int(r.get("Potential")), club=(r.get("Club") or "").strip(),
                position=(r.get("Position") or "").strip(), jersey_number=to_int(r.get("Jersey Number")),
                height=(r.get("Height") or "").strip(), weight=(r.get("Weight") or "").strip(),
                preferred_foot=(r.get("Preferred Foot") or "").strip(),
                attributes={k: v for k, v in attrs.items() if v is not None}))
        return out

    def display_name(self, team_key: str) -> str:
        return self.team_display.get(team_key, team_key)

    def competitions(self) -> list[dict]:
        counts = Counter(m.competition for m in self.matches)
        return [{"competition": c, "matches": n,
                 "seasons": sorted({m.season for m in self.matches if m.competition == c and m.season}),
                 "date_range": [min(m.date.isoformat() for m in self.matches if m.competition == c),
                                max(m.date.isoformat() for m in self.matches if m.competition == c)]}
                for c, n in sorted(counts.items())]

    def __len__(self) -> int:
        return len(self.matches)


def team_key(name: str) -> str:
    """Public helper: normalized key for a user-supplied team name
    (stateless fallback; prefer ``SoccerData.normalizer.key``)."""
    return TeamNormalizer().key(name)


def fold_text(text: str) -> str:
    return fold(text)
