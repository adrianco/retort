"""CSV loaders for the six datasets in ``data/kaggle/``.

Every loader is tolerant of the data-quality issues present in the files:

* missing scores (``"NA"`` / ``"-"``) -> row skipped, but parsed date/team
  context is retained so league tables can be backfilled from secondary
  sources (see :mod:`brazilian_soccer_mcp.store`);
* float-formatted scores (``"1.0"`` in BR-Football-Dataset.csv);
* mixed date formats (ISO, ISO+time, ``DD/MM/YYYY``);
* a UTF-8 BOM in ``fifa_data.csv``;
* one fully-empty Libertadores row (``season == "NA"``).

Match rows from different files that describe the same game (same date,
teams and score) are deduplicated into a single :class:`~brazilian_soccer_mcp.models.Match`;
the first-loaded source wins and statistics from later sources are merged in
when the kept record has none.
"""

from __future__ import annotations

import csv
from dataclasses import dataclass, field
from pathlib import Path

from .models import Match, Player, SkippedRow
from .normalize import (
    COMPETITIONS,
    akey,
    label_for_raw,
    parse_date_time,
)

DEFAULT_DATA_DIR = Path(__file__).resolve().parents[1] / "data" / "kaggle"

# Load order matters: earlier sources win during deduplication.
MATCH_LOAD_ORDER = (
    "Brasileirao_Matches.csv",
    "novo_campeonato_brasileiro.csv",
    "BR-Football-Dataset.csv",
    "Brazilian_Cup_Matches.csv",
    "Libertadores_Matches.csv",
)

DATASETS: dict[str, dict] = {
    "Brasileirao_Matches.csv": {
        "description": "Brasileirão Série A matches (2012-2022)",
        "source": "https://www.kaggle.com/datasets/ricardomattos05/jogos-do-campeonato-brasileiro",
        "license": "CC BY 4.0",
        "competition": "brasileirao",
    },
    "Brazilian_Cup_Matches.csv": {
        "description": "Copa do Brasil matches (2012-2021)",
        "source": "https://www.kaggle.com/datasets/ricardomattos05/jogos-do-campeonato-brasileiro",
        "license": "CC BY 4.0",
        "competition": "copa_do_brasil",
    },
    "Libertadores_Matches.csv": {
        "description": "Copa Libertadores matches (2013-2022, incl. non-Brazilian clubs)",
        "source": "https://www.kaggle.com/datasets/ricardomattos05/jogos-do-campeonato-brasileiro",
        "license": "CC BY 4.0",
        "competition": "libertadores",
    },
    "BR-Football-Dataset.csv": {
        "description": "Extended match statistics: Série A/B/C and Copa do Brasil (2014-2023) with corners, attacks, shots",
        "source": "https://www.kaggle.com/datasets/cuecacuela/brazilian-football-matches",
        "license": "CC0 Public Domain",
        "competition": None,  # per-row tournament column
    },
    "novo_campeonato_brasileiro.csv": {
        "description": "Historical Campeonato Brasileiro (Brasileirão) 2003-2019 with stadiums",
        "source": "https://www.kaggle.com/datasets/macedojleo/campeonato-brasileiro-2003-a-2019",
        "license": "CC BY 4.0",
        "competition": "brasileirao",
    },
    "fifa_data.csv": {
        "description": "FIFA player database (18,207 players: ratings, attributes, clubs, nationalities)",
        "source": "https://www.kaggle.com/datasets/youssefelbadry10/fifa-players-data",
        "license": "Apache 2.0",
        "competition": None,
    },
}

BRFOOTBALL_TOURNAMENTS = {
    "serie a": "brasileirao",
    "serie b": "serie_b",
    "serie c": "serie_c",
    "copa do brasil": "copa_do_brasil",
}


# --------------------------------------------------------------------------
# Parsing helpers
# --------------------------------------------------------------------------

def to_int(value: str | None) -> int | None:
    """Parse an integer, tolerating float strings ('2.0') and junk ('NA')."""
    if value is None:
        return None
    text = value.strip()
    if not text:
        return None
    try:
        return int(text)
    except ValueError:
        pass
    try:
        as_float = float(text)
    except ValueError:
        return None
    if as_float.is_integer():
        return int(as_float)
    return None


def _clean(value: str | None) -> str:
    return (value or "").strip()


def _make_match(
    *,
    source: str,
    line: int,
    competition: str,
    season: int | None,
    date_text: str | None,
    home_raw: str | None,
    away_raw: str | None,
    home_goals_raw: str | None,
    away_goals_raw: str | None,
    round_: str | None = None,
    stage: str | None = None,
    extras: dict | None = None,
) -> tuple[Match | None, SkippedRow | None]:
    """Build a Match from raw fields; return (match, None) or (None, skip)."""
    home = _clean(home_raw)
    away = _clean(away_raw)
    if not home or not away:
        return None, SkippedRow(
            source, line, "missing team name", f"{home_raw} vs {away_raw}"
        )
    match_date, match_time = parse_date_time(date_text)
    home_goals = to_int(home_goals_raw)
    away_goals = to_int(away_goals_raw)
    if match_date is None and (home_goals is None or away_goals is None):
        return None, SkippedRow(
            source, line, "missing date and score",
            f"{date_text} {home_raw} ?-{away_raw}",
        )
    if home_goals is None or away_goals is None:
        # Score missing but date/teams parseable: keep context for backfill.
        home_label = label_for_raw(home)
        away_label = label_for_raw(away)
        return None, SkippedRow(
            source, line, "missing score",
            f"{date_text} {home_raw} vs {away_raw}",
            context={
                "date": match_date.isoformat() if match_date else None,
                "home_key": akey(home_label),
                "away_key": akey(away_label),
                "home_label": home_label,
                "away_label": away_label,
                "season": season,
                "competition": competition,
            },
        )
    home_label = label_for_raw(home)
    away_label = label_for_raw(away)
    match = Match(
        uid=f"{source}:{line}",
        source=source,
        competition=competition,
        competition_label=COMPETITIONS[competition].label,
        season=season,
        date=match_date,
        time=match_time,
        home_team=home,
        away_team=away,
        home_label=home_label,
        away_label=away_label,
        home_key=akey(home_label),
        away_key=akey(away_label),
        home_goals=home_goals,
        away_goals=away_goals,
        round=round_,
        stage=stage,
        extras=extras or {},
    )
    return match, None


# --------------------------------------------------------------------------
# Per-file loaders
# --------------------------------------------------------------------------

def load_brasileirao_file(path: Path) -> tuple[list[Match], list[SkippedRow]]:
    matches: list[Match] = []
    skipped: list[SkippedRow] = []
    with open(path, encoding="utf-8-sig", newline="") as fh:
        for line, row in enumerate(csv.DictReader(fh), start=2):
            season = to_int(row.get("season"))
            match, skip = _make_match(
                source=path.name,
                line=line,
                competition="brasileirao",
                season=season,
                date_text=row.get("datetime"),
                home_raw=row.get("home_team"),
                away_raw=row.get("away_team"),
                home_goals_raw=row.get("home_goal"),
                away_goals_raw=row.get("away_goal"),
                round_=row.get("round"),
            )
            if match:
                matches.append(match)
            elif skip:
                skipped.append(skip)
    return matches, skipped


def load_cup_file(path: Path) -> tuple[list[Match], list[SkippedRow]]:
    matches: list[Match] = []
    skipped: list[SkippedRow] = []
    with open(path, encoding="utf-8-sig", newline="") as fh:
        for line, row in enumerate(csv.DictReader(fh), start=2):
            season = to_int(row.get("season"))
            match, skip = _make_match(
                source=path.name,
                line=line,
                competition="copa_do_brasil",
                season=season,
                date_text=row.get("datetime"),
                home_raw=row.get("home_team"),
                away_raw=row.get("away_team"),
                home_goals_raw=row.get("home_goal"),
                away_goals_raw=row.get("away_goal"),
                round_=row.get("round"),
            )
            if match:
                matches.append(match)
            elif skip:
                skipped.append(skip)
    return matches, skipped


def load_libertadores_file(path: Path) -> tuple[list[Match], list[SkippedRow]]:
    matches: list[Match] = []
    skipped: list[SkippedRow] = []
    with open(path, encoding="utf-8-sig", newline="") as fh:
        for line, row in enumerate(csv.DictReader(fh), start=2):
            season = to_int(row.get("season"))
            if season is None:
                skipped.append(SkippedRow(
                    path.name, line, "missing season",
                    f"{row.get('datetime')} {row.get('home_team')} vs {row.get('away_team')}",
                ))
                continue
            match, skip = _make_match(
                source=path.name,
                line=line,
                competition="libertadores",
                season=season,
                date_text=row.get("datetime"),
                home_raw=row.get("home_team"),
                away_raw=row.get("away_team"),
                home_goals_raw=row.get("home_goal"),
                away_goals_raw=row.get("away_goal"),
                stage=row.get("stage"),
            )
            if match:
                matches.append(match)
            elif skip:
                skipped.append(skip)
    return matches, skipped


_BRFOOTBALL_EXTRA_COLS = (
    "home_corner", "away_corner", "home_attack", "away_attack",
    "home_shots", "away_shots", "ht_result", "at_result", "total_corners",
)


def load_brfootball_file(path: Path) -> tuple[list[Match], list[SkippedRow]]:
    matches: list[Match] = []
    skipped: list[SkippedRow] = []
    with open(path, encoding="utf-8-sig", newline="") as fh:
        for line, row in enumerate(csv.DictReader(fh), start=2):
            competition = BRFOOTBALL_TOURNAMENTS.get(akey(_clean(row.get("tournament"))))
            if competition is None:
                skipped.append(SkippedRow(
                    path.name, line, "unknown tournament",
                    str(row.get("tournament")),
                ))
                continue
            date_text = row.get("date")
            season = to_int((date_text or "")[:4])
            extras = {c: _clean(row.get(c)) for c in _BRFOOTBALL_EXTRA_COLS if _clean(row.get(c))}
            # Combine date + kick-off time for a usable timestamp.
            combined = date_text
            time_part = _clean(row.get("time"))
            if combined and time_part:
                combined = f"{combined} {time_part}"
            match, skip = _make_match(
                source=path.name,
                line=line,
                competition=competition,
                season=season,
                date_text=combined,
                home_raw=row.get("home"),
                away_raw=row.get("away"),
                home_goals_raw=row.get("home_goal"),
                away_goals_raw=row.get("away_goal"),
                extras=extras,
            )
            if match:
                matches.append(match)
            elif skip:
                skipped.append(skip)
    return matches, skipped


def load_novo_file(path: Path) -> tuple[list[Match], list[SkippedRow], int]:
    """Load the historical 2003-2019 Brasileirão file.

    Also cross-checks the ``Vencedor`` column against the parsed scores and
    returns the number of mismatches (a data-quality metric; 0 in the data).
    """
    matches: list[Match] = []
    skipped: list[SkippedRow] = []
    vencedor_mismatches = 0
    with open(path, encoding="utf-8-sig", newline="") as fh:
        for line, row in enumerate(csv.DictReader(fh), start=2):
            season = to_int(row.get("Ano"))
            home_goals_raw = row.get("Gols_mandante")
            away_goals_raw = row.get("Gols_visitante")
            match, skip = _make_match(
                source=path.name,
                line=line,
                competition="brasileirao",
                season=season,
                date_text=row.get("Data"),
                home_raw=row.get("Equipe_mandante"),
                away_raw=row.get("Equipe_visitante"),
                home_goals_raw=home_goals_raw,
                away_goals_raw=away_goals_raw,
                round_=row.get("Rodada"),
                extras={"arena": _clean(row.get("Arena"))} if _clean(row.get("Arena")) else {},
            )
            if match:
                matches.append(match)
                vencedor = _clean(row.get("Vencedor"))
                if vencedor:
                    expected = {"home": "Mandante", "draw": "Empate", "away": "Visitante"}[
                        match.result() or "draw"
                    ]
                    if vencedor != expected:
                        vencedor_mismatches += 1
            elif skip:
                skipped.append(skip)
    return matches, skipped, vencedor_mismatches


# --------------------------------------------------------------------------
# Player loader
# --------------------------------------------------------------------------

_PLAYER_CONSUMED = {
    "ID", "Name", "Age", "Nationality", "Overall", "Potential", "Club",
    "Position", "Jersey Number", "Height", "Weight", "Value", "Wage",
    "Preferred Foot",
}


def load_players(path: Path) -> tuple[list[Player], list[SkippedRow]]:
    players: list[Player] = []
    skipped: list[SkippedRow] = []
    with open(path, encoding="utf-8-sig", newline="") as fh:
        reader = csv.DictReader(fh)
        for line, row in enumerate(reader, start=2):
            name = _clean(row.get("Name"))
            if not name:
                skipped.append(SkippedRow(path.name, line, "missing name", ""))
                continue
            attributes = {
                key: _clean(value)
                for key, value in row.items()
                if key and key not in _PLAYER_CONSUMED and _clean(value)
            }
            players.append(Player(
                id=_clean(row.get("ID")),
                name=name,
                age=to_int(row.get("Age")),
                nationality=_clean(row.get("Nationality")),
                overall=to_int(row.get("Overall")),
                potential=to_int(row.get("Potential")),
                club=_clean(row.get("Club")),
                position=_clean(row.get("Position")),
                jersey_number=to_int(row.get("Jersey Number")),
                height=_clean(row.get("Height")),
                weight=_clean(row.get("Weight")),
                value=_clean(row.get("Value")),
                wage=_clean(row.get("Wage")),
                preferred_foot=_clean(row.get("Preferred Foot")),
                attributes=attributes,
            ))
    return players, skipped


# --------------------------------------------------------------------------
# Whole-dataset loading
# --------------------------------------------------------------------------

@dataclass
class FileReport:
    file: str
    rows_read: int = 0
    matches_loaded: int = 0
    players_loaded: int = 0
    rows_skipped: int = 0
    duplicates_removed: int = 0


@dataclass
class LoadResult:
    matches: list[Match] = field(default_factory=list)
    matches_by_source: dict[str, list[Match]] = field(default_factory=dict)
    players: list[Player] = field(default_factory=list)
    skipped: list[SkippedRow] = field(default_factory=list)
    reports: dict[str, FileReport] = field(default_factory=dict)
    novo_vencedor_mismatches: int = 0


def _count_rows(path: Path) -> int:
    with open(path, encoding="utf-8-sig", newline="") as fh:
        return sum(1 for _ in csv.DictReader(fh))


def load_all(data_dir: str | Path | None = None) -> LoadResult:
    """Load every dataset from ``data_dir`` (default: ``data/kaggle``)."""
    directory = Path(data_dir) if data_dir else DEFAULT_DATA_DIR
    result = LoadResult()

    loaders = {
        "Brasileirao_Matches.csv": load_brasileirao_file,
        "Brazilian_Cup_Matches.csv": load_cup_file,
        "Libertadores_Matches.csv": load_libertadores_file,
        "BR-Football-Dataset.csv": load_brfootball_file,
    }

    raw_by_source: dict[str, list[Match]] = {}
    for file_name in MATCH_LOAD_ORDER:
        path = directory / file_name
        report = FileReport(file=file_name)
        result.reports[file_name] = report
        if not path.exists():
            report.rows_skipped = -1  # marker: file missing
            continue
        if file_name == "novo_campeonato_brasileiro.csv":
            matches, skipped, mismatches = load_novo_file(path)
            result.novo_vencedor_mismatches += mismatches
        else:
            matches, skipped = loaders[file_name](path)
        report.rows_read = _count_rows(path)
        report.matches_loaded = len(matches)
        report.rows_skipped = len(skipped)
        result.skipped.extend(skipped)
        raw_by_source[file_name] = matches

    # Deduplicate across sources: same date + canonical teams + score.
    seen: dict[tuple, Match] = {}
    deduped: list[Match] = []
    dup_counts: dict[str, int] = {name: 0 for name in MATCH_LOAD_ORDER}
    for file_name in MATCH_LOAD_ORDER:
        for match in raw_by_source.get(file_name, []):
            key = match.dedup_key()
            existing = seen.get(key)
            if existing is None:
                seen[key] = match
                deduped.append(match)
            else:
                dup_counts[file_name] += 1
                # Merge richer statistics from the losing duplicate.
                if not existing.extras and match.extras:
                    existing.extras = match.extras

    # Second pass: the same game is sometimes recorded with dates one day
    # apart in different files. Merge records with identical canonical teams,
    # score and competition whose dates fall within 2 days of each other.
    from collections import defaultdict as _defaultdict
    from datetime import date as _date

    fuzzy_groups: dict[tuple, list[tuple[Match, _date]]] = _defaultdict(list)
    for m in deduped:
        if m.date is not None:
            fuzzy_groups[(m.home_key, m.away_key, m.home_goals, m.away_goals, m.competition)].append((m, m.date))
    dropped_ids: set[int] = set()
    for group in fuzzy_groups.values():
        if len(group) < 2:
            continue
        group.sort(key=lambda md: (md[1], md[0].uid))
        kept: list[tuple[Match, _date]] = [group[0]]
        for m, m_date in group[1:]:
            if (m_date - kept[-1][1]).days <= 2:
                dropped_ids.add(id(m))
                dup_counts[m.source] += 1
                if not kept[0][0].extras and m.extras:
                    kept[0][0].extras = m.extras
            else:
                kept.append((m, m_date))
    if dropped_ids:
        deduped = [m for m in deduped if id(m) not in dropped_ids]

    for file_name, count in dup_counts.items():
        if file_name in result.reports:
            result.reports[file_name].duplicates_removed = count

    result.matches = deduped
    result.matches_by_source = raw_by_source

    # Players
    players_path = directory / "fifa_data.csv"
    report = FileReport(file="fifa_data.csv")
    result.reports["fifa_data.csv"] = report
    if players_path.exists():
        players, skipped = load_players(players_path)
        report.rows_read = _count_rows(players_path)
        report.players_loaded = len(players)
        report.rows_skipped = len(skipped)
        result.players = players
        result.skipped.extend(skipped)

    # Deterministic order: newest first, stable tie-break.
    result.matches.sort(
        key=lambda m: (
            m.date is None,
            -(m.date.toordinal()) if m.date else 0,
            m.source,
            m.uid,
        )
    )
    return result