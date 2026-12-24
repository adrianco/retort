"""CSV loaders: each source file -> unified Match / Player records.

Load order is priority order for de-duplication: the curated
Brasileirao/Cup/Libertadores files win over the historical and
BR-Football files when the same fixture appears in both.
"""
import csv
import os
from datetime import date

from .models import Match, Player
from .normalize import parse_date, parse_int

DEFAULT_DATA_DIR = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))),
                                "data", "kaggle")


def _rows(path):
    if not os.path.exists(path):
        return []
    with open(path, newline="", encoding="utf-8-sig") as fh:
        return list(csv.DictReader(fh))


def _season_or_year(value, fallback_date=None):
    s = parse_int(value)
    if s is not None:
        return s
    return fallback_date.year if fallback_date else None


def load_brasileirao(path):
    out = []
    for r in _rows(path):
        d = parse_date(r.get("datetime"))
        out.append(Match(d, (r.get("home_team") or "").strip(), (r.get("away_team") or "").strip(),
                         parse_int(r.get("home_goal")) or 0, parse_int(r.get("away_goal")) or 0,
                         season=_season_or_year(r.get("season"), d),
                         competition="Brasileirão Serie A", round=str(r.get("round") or "").strip() or None,
                         home_state=(r.get("home_team_state") or "").strip() or None,
                         away_state=(r.get("away_team_state") or "").strip() or None,
                         source="Brasileirao_Matches.csv"))
    return out


def load_brazilian_cup(path):
    out = []
    for r in _rows(path):
        d = parse_date(r.get("datetime"))
        out.append(Match(d, (r.get("home_team") or "").strip(), (r.get("away_team") or "").strip(),
                         parse_int(r.get("home_goal")) or 0, parse_int(r.get("away_goal")) or 0,
                         season=_season_or_year(r.get("season"), d),
                         competition="Copa do Brasil", round=str(r.get("round") or "").strip() or None,
                         source="Brazilian_Cup_Matches.csv"))
    return out


def load_libertadores(path):
    out = []
    for r in _rows(path):
        d = parse_date(r.get("datetime"))
        out.append(Match(d, (r.get("home_team") or "").strip(), (r.get("away_team") or "").strip(),
                         parse_int(r.get("home_goal")) or 0, parse_int(r.get("away_goal")) or 0,
                         season=_season_or_year(r.get("season"), d),
                         competition="Copa Libertadores", stage=(r.get("stage") or "").strip() or None,
                         source="Libertadores_Matches.csv"))
    return out


def load_br_football(path):
    out = []
    for r in _rows(path):
        d = parse_date(r.get("date"))
        out.append(Match(d, (r.get("home") or "").strip(), (r.get("away") or "").strip(),
                         parse_int(r.get("home_goal")) or 0, parse_int(r.get("away_goal")) or 0,
                         season=_season_or_year(None, d),
                         competition=(r.get("tournament") or "Unknown").strip(),
                         source="BR-Football-Dataset.csv",
                         extras={k: r.get(k) for k in ("home_corner", "away_corner", "home_attack",
                                                       "away_attack", "home_shots", "away_shots",
                                                       "total_corners", "ht_result", "at_result") if r.get(k)}))
    return out


def load_historical(path):
    out = []
    for r in _rows(path):
        d = parse_date(r.get("Data"))
        out.append(Match(d, (r.get("Equipe_mandante") or "").strip(), (r.get("Equipe_visitante") or "").strip(),
                         parse_int(r.get("Gols_mandante")) or 0, parse_int(r.get("Gols_visitante")) or 0,
                         season=_season_or_year(r.get("Ano"), d),
                         competition="Brasileirão Serie A", round=str(r.get("Rodada") or "").strip() or None,
                         home_state=(r.get("Mandante_UF") or "").strip() or None,
                         away_state=(r.get("Visitante_UF") or "").strip() or None,
                         stadium=(r.get("Arena") or "").strip() or None,
                         source="novo_campeonato_brasileiro.csv"))
    return out


def load_players(path):
    out = []
    for r in _rows(path):
        name = (r.get("Name") or "").strip()
        if not name:
            continue
        out.append(Player(id=(r.get("ID") or "").strip() or None, name=name,
                          age=parse_int(r.get("Age")), nationality=(r.get("Nationality") or "").strip() or None,
                          overall=parse_int(r.get("Overall")), potential=parse_int(r.get("Potential")),
                          club=(r.get("Club") or "").strip() or None,
                          position=(r.get("Position") or "").strip() or None,
                          jersey_number=parse_int(r.get("Jersey Number")),
                          height=(r.get("Height") or "").strip() or None,
                          weight=(r.get("Weight") or "").strip() or None, raw=r))
    return out


LOADERS = [
    ("Brasileirao_Matches.csv", load_brasileirao),
    ("Brazilian_Cup_Matches.csv", load_brazilian_cup),
    ("Libertadores_Matches.csv", load_libertadores),
    ("novo_campeonato_brasileiro.csv", load_historical),
    ("BR-Football-Dataset.csv", load_br_football),
]


def _dedupe(matches):
    """Drop duplicate fixtures across files, keeping the first (highest priority).

    Keyed on season + competition group + ordered teams + score, ignoring
    date: BR-Football-Dataset dates are off by a day from the curated
    files, and a pair meets only once per direction per season in a
    round-robin competition.
    """
    seen, out = set(), []
    from .normalize import team_key, normalize_name

    def group(competition):
        c = normalize_name(competition)
        if c in ("brasileirao serie a", "serie a", "campeonato brasileiro"):
            return "brasileirao"
        if "copa do brasil" in c or "brazilian cup" in c:
            return "copa do brasil"
        if "libertadores" in c:
            return "libertadores"
        return c

    for m in matches:
        if m.home_goals is None or m.away_goals is None:
            continue
        g = group(m.competition)
        if g in ("brasileirao", "serie b", "serie c"):
            key = (m.season, g, team_key(m.home_team), team_key(m.away_team),
                   m.home_goals, m.away_goals)
        else:  # knockout two-leg ties legitimately repeat pair+score: keep date
            key = (m.date, g, team_key(m.home_team), team_key(m.away_team),
                   m.home_goals, m.away_goals)
        if key in seen:
            continue
        seen.add(key)
        out.append(m)
    return out


def load_all(data_dir=DEFAULT_DATA_DIR):
    matches, counts = [], {}
    for filename, loader in LOADERS:
        loaded = loader(os.path.join(data_dir, filename))
        counts[filename] = len(loaded)
        matches.extend(loaded)
    players = load_players(os.path.join(data_dir, "fifa_data.csv"))
    counts["fifa_data.csv"] = len(players)
    return _dedupe(matches), players, counts
