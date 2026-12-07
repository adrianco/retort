"""CSV loading for the Brazilian Soccer MCP server.

Reads every dataset in ``data/kaggle`` and converts rows into :class:`RawMatch`
/ :class:`Player` objects with normalized team keys, parsed dates and tolerant
integer parsing (``NA``/``-``/empty -> ``None``).

Source priority (used later when merging overlapping fixtures):

* Brasileirão:  ``Brasileirao_Matches.csv`` > ``novo_campeonato_brasileiro.csv``
  > ``BR-Football-Dataset.csv`` (Serie A)
* Copa do Brasil: ``Brazilian_Cup_Matches.csv`` > ``BR-Football-Dataset.csv``
* Copa Libertadores: ``Libertadores_Matches.csv`` (sole source)
* Serie B / Serie C: ``BR-Football-Dataset.csv`` (sole source)
"""

from __future__ import annotations

import csv
import re
from datetime import date
from pathlib import Path

from .models import FileInfo, LoadedData, Player, RawMatch
from .normalization import (
    STATE_CODES,
    fold_accents,
    normalize_team,
    parse_datetime,
    parse_int,
    parse_season,
    season_for_league_date,
)

DATA_DIR = Path(__file__).resolve().parent.parent / "data" / "kaggle"

# Canonical competition names used across the whole package.
BRASILEIRAO = "Brasileirão"
COPA_DO_BRASIL = "Copa do Brasil"
LIBERTADORES = "Copa Libertadores"
SERIE_B = "Serie B"
SERIE_C = "Serie C"

# brf "tournament" column -> canonical competition
BRF_TOURNAMENTS = {
    "serie a": BRASILEIRAO,
    "copa do brasil": COPA_DO_BRASIL,
    "serie b": SERIE_B,
    "serie c": SERIE_C,
}

# Leagues whose season year needs the Jan-Mar -> previous-year correction.
LEAGUE_COMPETITIONS = {BRASILEIRAO, SERIE_B, SERIE_C}

SOURCE_URLS = {
    "Brasileirao_Matches.csv": "https://www.kaggle.com/datasets/ricardomattos05/jogos-do-campeonato-brasileiro",
    "Brazilian_Cup_Matches.csv": "https://www.kaggle.com/datasets/ricardomattos05/jogos-do-campeonato-brasileiro",
    "Libertadores_Matches.csv": "https://www.kaggle.com/datasets/ricardomattos05/jogos-do-campeonato-brasileiro",
    "BR-Football-Dataset.csv": "https://www.kaggle.com/datasets/cuecacuela/brazilian-football-matches",
    "novo_campeonato_brasileiro.csv": "https://www.kaggle.com/datasets/macedojleo/campeonato-brasileiro-2003-a-2019",
    "fifa_data.csv": "https://www.kaggle.com/datasets/youssefelbadry10/fifa-players-data",
}

LICENSES = {
    "Brasileirao_Matches.csv": "CC BY 4.0",
    "Brazilian_Cup_Matches.csv": "CC BY 4.0",
    "Libertadores_Matches.csv": "CC BY 4.0",
    "BR-Football-Dataset.csv": "CC0 Public Domain",
    "novo_campeonato_brasileiro.csv": "CC BY 4.0",
    "fifa_data.csv": "Apache 2.0",
}

_STATE_SUFFIX_RE = re.compile(
    r"(?:^|[\s\-,])(" + "|".join(sorted(STATE_CODES)) + r")$", re.IGNORECASE
)
_VALID_UF = {s.upper() for s in STATE_CODES}


def _read_rows(path: Path) -> list[dict]:
    # utf-8-sig handles the BOM in fifa_data.csv; newline="" lets csv handle CRLF.
    with open(path, encoding="utf-8-sig", newline="") as f:
        return list(csv.DictReader(f))


def _ensure_state(raw: str, uf: str | None) -> str:
    """Append the state code when the raw name lacks one and the UF column has it.

    Used for ``novo_campeonato_brasileiro.csv``, which carries explicit
    ``Mandante_UF``/``Visitante_UF`` columns — more reliable than guessing a
    default state for ambiguous club names.
    """
    uf = (uf or "").strip().upper()
    if uf not in _VALID_UF:
        return raw
    if _STATE_SUFFIX_RE.search(fold_accents(raw or "")):
        return raw
    return f"{raw}-{uf}"


# ---------------------------------------------------------------------------
# Per-file loaders
# ---------------------------------------------------------------------------


def load_brasileirao(path: Path) -> list[RawMatch]:
    out: list[RawMatch] = []
    for row in _read_rows(path):
        d, t = parse_datetime(row.get("datetime"))
        home = normalize_team(row.get("home_team", ""))
        away = normalize_team(row.get("away_team", ""))
        dq = []
        if parse_int(row.get("home_goal")) is None or parse_int(row.get("away_goal")) is None:
            dq.append("score missing in source (NA)")
        out.append(RawMatch(
            competition=BRASILEIRAO,
            season=parse_season(row.get("season")),
            match_date=d, time=t,
            home_key=home.key, away_key=away.key,
            home_raw=row.get("home_team", ""), away_raw=row.get("away_team", ""),
            home_goals=parse_int(row.get("home_goal")),
            away_goals=parse_int(row.get("away_goal")),
            round=row.get("round") or None,
            source=path.name, data_quality=dq,
        ))
    return out


def load_cup(path: Path) -> list[RawMatch]:
    out: list[RawMatch] = []
    for row in _read_rows(path):
        d, t = parse_datetime(row.get("datetime"))
        home = normalize_team(row.get("home_team", ""))
        away = normalize_team(row.get("away_team", ""))
        dq = []
        if parse_int(row.get("home_goal")) is None or parse_int(row.get("away_goal")) is None:
            dq.append("score missing in source (NA)")
        if home.ambiguous or away.ambiguous:
            dq.append("team name ambiguous in source")
        out.append(RawMatch(
            competition=COPA_DO_BRASIL,
            season=parse_season(row.get("season")),
            match_date=d, time=t,
            home_key=home.key, away_key=away.key,
            home_raw=row.get("home_team", ""), away_raw=row.get("away_team", ""),
            home_goals=parse_int(row.get("home_goal")),
            away_goals=parse_int(row.get("away_goal")),
            round=row.get("round") or None,
            source=path.name, data_quality=dq,
        ))
    return out


def load_libertadores(path: Path) -> list[RawMatch]:
    out: list[RawMatch] = []
    for row in _read_rows(path):
        d, t = parse_datetime(row.get("datetime"))
        home = normalize_team(row.get("home_team", ""))
        away = normalize_team(row.get("away_team", ""))
        dq = []
        season = parse_season(row.get("season"))
        if season is None:
            dq.append("season missing in source (NA)")
        if parse_int(row.get("home_goal")) is None or parse_int(row.get("away_goal")) is None:
            dq.append("score missing in source (-)")
        out.append(RawMatch(
            competition=LIBERTADORES,
            season=season,
            match_date=d, time=t,
            home_key=home.key, away_key=away.key,
            home_raw=row.get("home_team", ""), away_raw=row.get("away_team", ""),
            home_goals=parse_int(row.get("home_goal")),
            away_goals=parse_int(row.get("away_goal")),
            stage=row.get("stage") or None,
            source=path.name, data_quality=dq,
        ))
    return out


def load_brf(path: Path) -> list[RawMatch]:
    out: list[RawMatch] = []
    for row in _read_rows(path):
        tournament = (row.get("tournament") or "").strip()
        competition = BRF_TOURNAMENTS.get(fold_accents(tournament))
        if competition is None:
            competition = tournament or "Unknown"
        d, _ = parse_datetime(row.get("date"))
        t = (row.get("time") or "").strip() or None
        home = normalize_team(row.get("home", ""))
        away = normalize_team(row.get("away", ""))
        if competition in LEAGUE_COMPETITIONS:
            season = season_for_league_date(d)
        else:
            season = d.year if d else None
        hg = parse_int(row.get("home_goal"))
        ag = parse_int(row.get("away_goal"))
        dq = []
        if hg is None or ag is None:
            dq.append("score missing in source")
        out.append(RawMatch(
            competition=competition,
            season=season,
            match_date=d, time=t,
            home_key=home.key, away_key=away.key,
            home_raw=row.get("home", ""), away_raw=row.get("away", ""),
            home_goals=hg, away_goals=ag,
            source=path.name,
            extras={
                "home_corner": parse_int(row.get("home_corner")),
                "away_corner": parse_int(row.get("away_corner")),
                "home_attack": parse_int(row.get("home_attack")),
                "away_attack": parse_int(row.get("away_attack")),
                "home_shots": parse_int(row.get("home_shots")),
                "away_shots": parse_int(row.get("away_shots")),
                "ht_result": row.get("ht_result") or None,
                "at_result": row.get("at_result") or None,
                "total_corners": parse_int(row.get("total_corners")),
            },
            data_quality=dq,
        ))
    return out


def load_novo(path: Path) -> list[RawMatch]:
    out: list[RawMatch] = []
    for row in _read_rows(path):
        d, t = parse_datetime(row.get("Data"))
        home_raw = _ensure_state(row.get("Equipe_mandante", ""), row.get("Mandante_UF"))
        away_raw = _ensure_state(row.get("Equipe_visitante", ""), row.get("Visitante_UF"))
        home = normalize_team(home_raw)
        away = normalize_team(away_raw)
        dq = []
        if (row.get("OBS") or "").strip():
            dq.append(f"source note: {row['OBS'].strip()}")
        if parse_int(row.get("Gols_mandante")) is None or parse_int(row.get("Gols_visitante")) is None:
            dq.append("score missing in source")
        out.append(RawMatch(
            competition=BRASILEIRAO,
            season=parse_season(row.get("Ano")),
            match_date=d, time=t,
            home_key=home.key, away_key=away.key,
            home_raw=row.get("Equipe_mandante", ""), away_raw=row.get("Equipe_visitante", ""),
            home_goals=parse_int(row.get("Gols_mandante")),
            away_goals=parse_int(row.get("Gols_visitante")),
            round=row.get("Rodada") or None,
            venue=row.get("Arena") or None,
            source=path.name, data_quality=dq,
        ))
    return out


# FIFA player columns kept as first-class fields; everything else goes to extras.
_PLAYER_CURATED = {
    "ID", "Name", "Age", "Nationality", "Overall", "Potential", "Club",
    "Position", "Jersey Number", "Height", "Weight", "Value", "Wage",
}
_PLAYER_SKIP = {"Photo", "Flag", "Club Logo", ""}


def load_fifa_players(path: Path) -> list[Player]:
    out: list[Player] = []
    for row in _read_rows(path):
        name = (row.get("Name") or "").strip()
        if not name:
            continue
        club = (row.get("Club") or "").strip()
        club_key = normalize_team(club).key if club else None
        extras = {k: v for k, v in row.items()
                  if k and k not in _PLAYER_CURATED and k not in _PLAYER_SKIP}
        out.append(Player(
            id=parse_int(row.get("ID")),
            name=name,
            name_folded=fold_accents(name),
            age=parse_int(row.get("Age")),
            nationality=(row.get("Nationality") or "").strip(),
            overall=parse_int(row.get("Overall")),
            potential=parse_int(row.get("Potential")),
            club=club,
            club_key=club_key,
            position=(row.get("Position") or "").strip(),
            jersey=parse_int(row.get("Jersey Number")),
            height=(row.get("Height") or "").strip(),
            weight=(row.get("Weight") or "").strip(),
            value=(row.get("Value") or "").strip(),
            wage=(row.get("Wage") or "").strip(),
            extras=extras,
        ))
    return out


# ---------------------------------------------------------------------------
# Cross-file season correction for brf Copa do Brasil rows
# ---------------------------------------------------------------------------


def _correct_brf_cup_seasons(brf_matches: list[RawMatch], cup_matches: list[RawMatch]) -> int:
    """Fix season labels for brf Copa do Brasil rows using the dedicated cup file.

    The 2020 Copa do Brasil final legs were played in early 2021 (pandemic
    scheduling).  For every brf CdB row we look for a cup-file row with the
    same fixture within 60 days and adopt that row's season label.  Returns the
    number of rows whose season changed.
    """
    from datetime import timedelta

    cup_index: dict[tuple[str, str], list[tuple[date, int | None]]] = {}
    for m in cup_matches:
        if m.match_date and m.season is not None:
            cup_index.setdefault((m.home_key, m.away_key), []).append((m.match_date, m.season))

    changed = 0
    for m in brf_matches:
        if m.competition != COPA_DO_BRASIL or m.source != "BR-Football-Dataset.csv":
            continue
        if m.match_date is None:
            continue
        cands = cup_index.get((m.home_key, m.away_key))
        if not cands:
            continue
        best_d, best_season = min(cands, key=lambda cs: abs((cs[0] - m.match_date).days))  # type: ignore[arg-type]
        if abs((best_d - m.match_date).days) <= 60 and best_season != m.season:
            m.season = best_season
            m.data_quality.append(f"season corrected from cup file ({best_season})")
            changed += 1
    return changed


# ---------------------------------------------------------------------------
# Top-level
# ---------------------------------------------------------------------------

_FILE_META = {
    "Brasileirao_Matches.csv": (BRASILEIRAO, "Brasileirão Serie A matches 2012-2022"),
    "Brazilian_Cup_Matches.csv": (COPA_DO_BRASIL, "Copa do Brasil matches 2012-2021"),
    "Libertadores_Matches.csv": (LIBERTADORES, "Copa Libertadores matches 2013-2022"),
    "BR-Football-Dataset.csv": ("multiple", "Extended match statistics: Serie A/B/C and Copa do Brasil 2014-2023"),
    "novo_campeonato_brasileiro.csv": (BRASILEIRAO, "Historical Brasileirão matches 2003-2019"),
    "fifa_data.csv": ("players", "FIFA player database (18k players, club/nationality/ratings)"),
}


def load_all(data_dir: str | Path | None = None) -> LoadedData:
    """Load every dataset from ``data_dir`` (default: ``data/kaggle``)."""
    data_dir = Path(data_dir) if data_dir else DATA_DIR

    raw_matches: list[RawMatch] = []
    files: list[FileInfo] = []
    players: list[Player] = []

    def add_file(path: Path, matches: list[RawMatch]) -> None:
        comps: list[str] = []
        for m in matches:
            if m.competition not in comps:
                comps.append(m.competition)
        seasons = sorted({m.season for m in matches if m.season is not None})
        competition, description = _FILE_META.get(path.name, ("unknown", ""))
        files.append(FileInfo(
            filename=path.name, path=str(path), rows=len(matches),
            competition=", ".join(comps) if competition != "multiple" else ", ".join(comps),
            seasons=seasons,
            source_url=SOURCE_URLS.get(path.name, ""),
            license=LICENSES.get(path.name, ""),
            description=description,
        ))
        raw_matches.extend(matches)

    bras_path = data_dir / "Brasileirao_Matches.csv"
    cup_path = data_dir / "Brazilian_Cup_Matches.csv"
    lib_path = data_dir / "Libertadores_Matches.csv"
    brf_path = data_dir / "BR-Football-Dataset.csv"
    novo_path = data_dir / "novo_campeonato_brasileiro.csv"
    fifa_path = data_dir / "fifa_data.csv"

    add_file(bras_path, load_brasileirao(bras_path))
    add_file(cup_path, load_cup(cup_path))
    add_file(lib_path, load_libertadores(lib_path))
    brf_matches = load_brf(brf_path)
    cup_matches = [m for m in raw_matches if m.competition == COPA_DO_BRASIL
                   and m.source == "Brazilian_Cup_Matches.csv"]
    _correct_brf_cup_seasons(brf_matches, cup_matches)
    add_file(brf_path, brf_matches)
    add_file(novo_path, load_novo(novo_path))

    players = load_fifa_players(fifa_path)
    files.append(FileInfo(
        filename="fifa_data.csv", path=str(fifa_path), rows=len(players),
        competition="players", seasons=[],
        source_url=SOURCE_URLS["fifa_data.csv"], license=LICENSES["fifa_data.csv"],
        description="FIFA player database (18k players, club/nationality/ratings)",
    ))

    return LoadedData(raw_matches=raw_matches, players=players, files=files)