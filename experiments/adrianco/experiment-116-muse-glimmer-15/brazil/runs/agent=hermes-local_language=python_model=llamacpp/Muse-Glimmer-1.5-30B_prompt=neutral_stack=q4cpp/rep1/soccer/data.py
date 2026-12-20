"""Load all six Kaggle CSVs into unified Match / Player records.

Each loader is tolerant: a missing file, a malformed row, or a bad score
is skipped (and counted) rather than aborting the load. Matches duplicated
across sources (same date, teams and score) are de-duplicated, keeping the
first occurrence; per-file raw counts are retained in ``file_counts``.
"""
from __future__ import annotations

import csv
from pathlib import Path

from .models import Match, Player
from .normalize import (display_team, normalize_competition, normalize_team,
                        parse_date, parse_int)

_SKILL_COLS = ["Crossing", "Finishing", "HeadingAccuracy", "ShortPassing",
               "Dribbling", "Curve", "FKAccuracy", "LongPassing", "BallControl",
               "Acceleration", "SprintSpeed", "Agility", "Reactions", "Balance",
               "ShotPower", "Jumping", "Stamina", "Strength", "LongShots",
               "Aggression", "Interceptions", "Positioning", "Vision",
               "Penalties", "Composure", "Marking", "StandingTackle",
               "SlidingTackle", "GKDiving", "GKHandling", "GKKicking",
               "GKPositioning", "GKReflexes"]


def _read(path: Path) -> list[dict]:
    with open(path, encoding="utf-8-sig", newline="") as fh:
        return list(csv.DictReader(fh))


def _get(row: dict, *names: str) -> str:
    for n in names:
        if row.get(n) not in (None, ""):
            return str(row[n]).strip()
    return ""


def _make_match(*, date_s, home, away, hg, ag, season, competition, source,
                round_s=None, stage=None, stadium=None, home_state=None,
                away_state=None, extra=None) -> Match | None:
    if not home or not away:
        return None
    hg_i, ag_i = parse_int(hg), parse_int(ag)
    if hg_i is None or ag_i is None:
        return None
    return Match(
        date=parse_date(date_s), home=display_team(home), away=display_team(away),
        home_key=normalize_team(home), away_key=normalize_team(away),
        home_goal=hg_i, away_goal=ag_i, season=parse_int(season),
        competition=normalize_competition(competition), source=source,
        round=parse_int(round_s), stage=stage or None, stadium=stadium or None,
        home_state=home_state or None, away_state=away_state or None,
        extra=extra or {},
    )


def load_brasileirao(path: Path) -> list[Match]:
    out = []
    for r in _read(path):
        m = _make_match(date_s=_get(r, "datetime"), home=_get(r, "home_team"),
                        away=_get(r, "away_team"), hg=_get(r, "home_goal"),
                        ag=_get(r, "away_goal"), season=_get(r, "season"),
                        competition="Brasileirao", source=path.name,
                        round_s=_get(r, "round"), home_state=_get(r, "home_team_state"),
                        away_state=_get(r, "away_team_state"))
        if m:
            out.append(m)
    return out


def load_brazilian_cup(path: Path) -> list[Match]:
    out = []
    for r in _read(path):
        m = _make_match(date_s=_get(r, "datetime"), home=_get(r, "home_team"),
                        away=_get(r, "away_team"), hg=_get(r, "home_goal"),
                        ag=_get(r, "away_goal"), season=_get(r, "season"),
                        competition="Copa do Brasil", source=path.name,
                        round_s=_get(r, "round"))
        if m:
            out.append(m)
    return out


def load_libertadores(path: Path) -> list[Match]:
    out = []
    for r in _read(path):
        m = _make_match(date_s=_get(r, "datetime"), home=_get(r, "home_team"),
                        away=_get(r, "away_team"), hg=_get(r, "home_goal"),
                        ag=_get(r, "away_goal"), season=_get(r, "season"),
                        competition="Libertadores", source=path.name,
                        stage=_get(r, "stage") or None)
        if m:
            out.append(m)
    return out


def load_br_dataset(path: Path) -> list[Match]:
    out = []
    for r in _read(path):
        extra = {k: parse_int(_get(r, k)) for k in
                 ("home_corner", "away_corner", "home_attack", "away_attack",
                  "home_shots", "away_shots", "total_corners")}
        extra = {k: v for k, v in extra.items() if v is not None}
        d = parse_date(_get(r, "date"))
        m = _make_match(date_s=_get(r, "date"), home=_get(r, "home"),
                        away=_get(r, "away"), hg=_get(r, "home_goal"),
                        ag=_get(r, "away_goal"), season=d.year if d else None,
                        competition=_get(r, "tournament"), source=path.name, extra=extra)
        if m:
            out.append(m)
    return out


def load_historical(path: Path) -> list[Match]:
    out = []
    for r in _read(path):
        m = _make_match(date_s=_get(r, "Data"), home=_get(r, "Equipe_mandante"),
                        away=_get(r, "Equipe_visitante"), hg=_get(r, "Gols_mandante"),
                        ag=_get(r, "Gols_visitante"), season=_get(r, "Ano"),
                        competition="Brasileirao", source=path.name,
                        round_s=_get(r, "Rodada"), stadium=_get(r, "Arena") or None,
                        home_state=_get(r, "Mandante_UF"), away_state=_get(r, "Visitante_UF"))
        if m:
            out.append(m)
    return out


def load_players(path: Path) -> list[Player]:
    out = []
    for r in _read(path):
        skills = {c: parse_int(_get(r, c)) for c in _SKILL_COLS}
        skills = {k: v for k, v in skills.items() if v is not None}
        out.append(Player(
            player_id=_get(r, "ID"), name=_get(r, "Name") or "Unknown",
            age=parse_int(_get(r, "Age")), nationality=_get(r, "Nationality") or None,
            overall=parse_int(_get(r, "Overall")), potential=parse_int(_get(r, "Potential")),
            club=_get(r, "Club") or None, position=_get(r, "Position") or None,
            jersey_number=parse_int(_get(r, "Jersey Number")),
            height=_get(r, "Height") or None, weight=_get(r, "Weight") or None,
            skills=skills))
    return out


_LOADERS = {
    "Brasileirao_Matches.csv": load_brasileirao,
    "Brazilian_Cup_Matches.csv": load_brazilian_cup,
    "Libertadores_Matches.csv": load_libertadores,
    "BR-Football-Dataset.csv": load_br_dataset,
    "novo_campeonato_brasileiro.csv": load_historical,
    "fifa_data.csv": load_players,
}


class SoccerData:
    """In-memory, de-duplicated view of all datasets under a directory."""

    def __init__(self, data_dir: str | Path = "data/kaggle"):
        self.data_dir = Path(data_dir)
        self.matches: list[Match] = []
        self.players: list[Player] = []
        self.file_counts: dict[str, int] = {}
        self.duplicates_skipped = 0
        self.missing_files: list[str] = []
        self._load()

    def _load(self) -> None:
        seen: list[tuple] = []
        for fname, loader in _LOADERS.items():
            path = self.data_dir / fname
            if not path.exists():
                self.missing_files.append(fname)
                continue
            try:
                rows = loader(path)
            except Exception:
                self.missing_files.append(fname)
                continue
            self.file_counts[fname] = len(rows)
            if fname == "fifa_data.csv":
                self.players = rows  # type: ignore[assignment]
            else:
                # Sources disagree by up to a day on kick-off date (timezone);
                # treat same pair/score/season/competition within 2 days as a dup.
                for m in rows:
                    key = (m.home_key, m.away_key, m.home_goal, m.away_goal, m.season, m.competition)
                    if any(k == key and m.date and d and abs((m.date - d).days) <= 2
                           for k, d in seen):
                        self.duplicates_skipped += 1
                        continue
                    seen.append((key, m.date))
                    self.matches.append(m)
        self.matches.sort(key=lambda m: (m.date or __import__("datetime").date.min, m.home, m.away))
        self.players.sort(key=lambda p: (-(p.overall or 0), p.name))

    def team_keys(self) -> list[str]:
        return sorted({m.home_key for m in self.matches} | {m.away_key for m in self.matches})

    def dataset_info(self) -> dict:
        comps: dict[str, int] = {}
        for m in self.matches:
            comps[m.competition] = comps.get(m.competition, 0) + 1
        years = sorted({m.season for m in self.matches if m.season})
        return {
            "data_dir": str(self.data_dir),
            "files": self.file_counts,
            "missing_files": self.missing_files,
            "matches_total_unique": len(self.matches),
            "matches_raw": sum(v for k, v in self.file_counts.items() if k != "fifa_data.csv"),
            "duplicates_skipped": self.duplicates_skipped,
            "players_total": len(self.players),
            "competitions": comps,
            "seasons": years,
            "teams": len(self.team_keys()),
        }
