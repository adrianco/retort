"""Normalization helpers: team names, dates, seasons and numbers.

The provided Kaggle datasets are inconsistent:

* Team names appear with state suffixes ("Palmeiras-SP"), without them
  ("Palmeiras"), as full names ("Sport Club Corinthians Paulista"), with
  country parentheticals ("Nacional (URU)") or with cup qualifiers
  ("Boavista Sport Club (antigo Esporte Clube Barreira) - RJ").
* Dates appear as ISO ("2023-09-24"), ISO with time ("2012-05-19
  18:30:00") and Brazilian format ("29/03/2003").
* Accents/cedillas differ between files ("Grêmio" vs "Gremio",
  "São Paulo" vs "Sao Paulo").

Everything that is matched, grouped or aggregated on goes through this
module so that all variants of one entity resolve to a single canonical
key (e.g. ``"Gremio-RS"``, ``"Grêmio"`` and ``"gremio"`` all become
``"gremio"``).
"""

from __future__ import annotations

import re
import unicodedata
from datetime import datetime
from typing import Optional

# Trailing state / country code after a dash, e.g. "-SP", " - RJ", "-PAR", "-EQU".
_STATE_SUFFIX_RE = re.compile(r"\s*-\s*([A-Za-z]{2,3})\s*$")
# Trailing space-separated Brazilian state code, e.g. "Botafogo RJ".
_STATE_TOKEN_RE = re.compile(r"\s+([A-Za-z]{2})\s*$")
# The 27 Brazilian federation units (UFs); a trailing token equal to one of
# these is treated as a state qualifier ("Botafogo RJ", "America MG").
_STATE_CODES = {
    "ac", "al", "ap", "am", "ba", "ce", "df", "es", "go", "ma", "mt", "ms",
    "pa", "pb", "pe", "pi", "pr", "rj", "rn", "ro", "rr", "rs", "sc", "se",
    "sp", "to",
}
# Parenthetical content, e.g. "(URU)", "(antigo Esporte Clube Barreira)".
_PAREN_RE = re.compile(r"\(([^)]*)\)")
# Base names where the state/country suffix carries the identity of the
# club: Atlético-MG != Atlético-PR != Atlético-GO, América-MG !=
# América-RN, Botafogo-RJ != Botafogo-SP != Botafogo-PB.
# ("athletico" is the h-spelling used by Athletico Paranaense.)
_AMBIGUOUS_BASES = {"atletico", "athletico", "america", "botafogo"}

#: Maps normalized variant spellings onto a single canonical key.
ALIASES = {
    # Spelling variants of Atlético clubs (h vs no h, full state names).
    "athletico-pr": "atletico-pr",
    "athletico-mg": "atletico-mg",
    "athletico-go": "atletico-go",
    "athletico paranaense": "atletico-pr",
    "atletico paranaense": "atletico-pr",
    "clube atletico paranaense": "atletico-pr",
    "atletico mineiro": "atletico-mg",
    "clube atletico mineiro": "atletico-mg",
    "atletico mg": "atletico-mg",
    "atletico goianiense": "atletico-go",
    "clube atletico goianiense": "atletico-go",
    # América variants.
    "america fc": "america-mg",  # "América FC (Minas Gerais)" in FIFA data
    "america fc minas gerais": "america-mg",
    "america mineiro": "america-mg",
    "america mg": "america-mg",
    "america rn": "america-rn",
    # Bare "Botafogo" in Brazilian datasets means the Rio de Janeiro club.
    "botafogo": "botafogo-rj",
    "botafogo fc": "botafogo-rj",
    "botafogo de futebol e regatas": "botafogo-rj",
    # Vasco.
    "vasco da gama": "vasco",
    "clube de regatas vasco da gama": "vasco",
    # Corinthians.
    "sport club corinthians paulista": "corinthians",
    "sc corinthians paulista": "corinthians",
    "corinthians fc": "corinthians",
    # Palmeiras.
    "se palmeiras": "palmeiras",
    "sociedade esportiva palmeiras paulista": "palmeiras",
    "palmeiras fc": "palmeiras",
    "palmeiras sp": "palmeiras",
    # Flamengo / Fluminense.
    "clube de regatas do flamengo": "flamengo",
    "flamengo fc": "flamengo",
    "flamengo football club": "flamengo",
    "fluminense fc": "fluminense",
    "fluminense football club": "fluminense",
    # Grêmio (not Grêmio Prudente, a different club).
    "gremio fbpa": "gremio",
    "gremio foot ball porto alegrense": "gremio",
    "gremio porto alegrense": "gremio",
    # Internacional (not Inter de Limeira).
    "sport club internacional": "internacional",
    "sc internacional": "internacional",
    # Cruzeiro.
    "cruzeiro esporte clube": "cruzeiro",
    "cruzeiro ec": "cruzeiro",
    # Bahia (not Bahia de Feira).
    "ec bahia": "bahia",
    "esporte bahia": "bahia",
    "bahia esporte clube": "bahia",
    # São Paulo / Santos.
    "sao paulo fc": "sao paulo",
    "spfc": "sao paulo",
    "santos fc": "santos",
    # Ceará.
    "ceara sporting club": "ceara",
    # Sport Recife.
    "sport club do recife": "sport",
    "sport club de recife": "sport",
    "sport recife": "sport",
    # Bragantino (Red Bull Bragantino is the same club renamed).
    "red bull bragantino": "bragantino",
    # Vitória.
    "ec vitoria": "vitoria",
    "esporte clube vitoria": "vitoria",
    # Others with common full-name variants.
    "fortaleza ec": "fortaleza",
    "fortaleza fc": "fortaleza",
    "goias ec": "goias",
    "parana clube": "parana",
    "cuiaba ec": "cuiaba",
    "associacao chapecoense de futebol": "chapecoense",
    "ec baiano": "bahia",  # historical name used in some datasets
}

#: Curated display names for canonical keys (fallback: cleaned key).
CURATED_DISPLAY = {
    "atletico-mg": "Atlético-MG",
    "atletico-pr": "Atlético-PR",
    "atletico-go": "Atlético-GO",
    "america-mg": "América-MG",
    "america-rn": "América-RN",
    "botafogo-rj": "Botafogo",
    "botafogo-sp": "Botafogo-SP",
    "vasco": "Vasco da Gama",
    "corinthians": "Corinthians",
    "palmeiras": "Palmeiras",
    "flamengo": "Flamengo",
    "fluminense": "Fluminense",
    "santos": "Santos",
    "sao paulo": "São Paulo",
    "gremio": "Grêmio",
    "internacional": "Internacional",
    "cruzeiro": "Cruzeiro",
    "bahia": "Bahia",
    "ceara": "Ceará",
    "sport": "Sport",
    "fortaleza": "Fortaleza",
    "goias": "Goiás",
    "parana": "Paraná",
    "csa": "CSA",
    "avai": "Avaí",
    "criciuma": "Criciúma",
    "nautico": "Náutico",
    "chapecoense": "Chapecoense",
    "coritiba": "Coritiba",
    "vitoria": "Vitória",
    "cuiaba": "Cuiabá",
    "juventude": "Juventude",
    "bragantino": "Bragantino",
    "ponte pretas": "Ponte Preta",
}


def strip_accents(text: str) -> str:
    """Remove combining diacritics: ``"Grêmio" -> "Gremio"``."""
    decomposed = unicodedata.normalize("NFKD", text)
    return "".join(ch for ch in decomposed if not unicodedata.combining(ch))


def normalize_team_name(name: Optional[str]) -> str:
    """Return the canonical key for a team name from any dataset variant.

    >>> normalize_team_name("Palmeiras-SP")
    'palmeiras'
    >>> normalize_team_name("Grêmio")
    'gremio'
    >>> normalize_team_name("Atletico-MG")
    'atletico-mg'
    >>> normalize_team_name("Atlético Mineiro")
    'atletico-mg'
    >>> normalize_team_name("Nacional (URU)")
    'nacional'
    """
    if not name:
        return ""
    text = name.strip()
    # Drop parentheticals first ("Nacional (URU)", "... (antigo ...)").
    text = _PAREN_RE.sub(" ", text)
    # Extract a trailing state/country code before other cleanup. Two forms:
    # dash-separated ("-SP", "-PAR") or a space-separated 2-letter UF code
    # ("Botafogo RJ", "America MG").
    state = ""
    match = _STATE_SUFFIX_RE.search(text)
    if match:
        state = match.group(1).lower()
        text = text[: match.start()]
    else:
        match = _STATE_TOKEN_RE.search(text)
        if match and match.group(1).lower() in _STATE_CODES:
            state = match.group(1).lower()
            text = text[: match.start()]
    text = strip_accents(text).lower()
    text = re.sub(r"[^a-z0-9 ]", " ", text)
    text = re.sub(r"\s+", " ", text).strip()
    if not text:
        return ""
    # For ambiguous bases the suffix is part of the identity.
    if state and text in _AMBIGUOUS_BASES:
        key = f"{text}-{state}"
    else:
        key = text
    return ALIASES.get(key, key)


_DATE_FORMATS = (
    "%Y-%m-%d %H:%M:%S",
    "%Y-%m-%dT%H:%M:%S",
    "%Y-%m-%d %H:%M",
    "%Y-%m-%d",
    "%d/%m/%Y %H:%M:%S",
    "%d/%m/%Y",
    "%d/%m/%y",
)


def parse_datetime(value: Optional[str]) -> Optional[datetime]:
    """Parse the date/time formats found across the datasets.

    Handles ISO ("2023-09-24", "2012-05-19 18:30:00") and Brazilian
    ("29/03/2003") formats. Returns ``None`` for empty/invalid values
    such as the ``"NA"`` placeholders in the Libertadores file.
    """
    if value is None:
        return None
    text = str(value).strip()
    if not text or text.upper() in {"NA", "N/A", "-", "NULL"}:
        return None
    for fmt in _DATE_FORMATS:
        try:
            return datetime.strptime(text, fmt)
        except ValueError:
            continue
    return None


def parse_date_arg(value: Optional[str]):
    """Parse a user-supplied date argument (date or datetime, ISO or BR)."""
    parsed = parse_datetime(value)
    return parsed.date() if parsed else None


def normalize_season(value) -> str:
    """Normalize a season value to a comparable string (``2019`` -> ``"2019"``)."""
    if value is None:
        return ""
    text = str(value).strip()
    if text.isdigit():
        return str(int(text))
    return text


def safe_int(value) -> Optional[int]:
    """Parse an int from messy cells; ``"-"``, ``"NA"``, ``""`` -> None."""
    if value is None:
        return None
    text = str(value).strip()
    if not text:
        return None
    try:
        return int(float(text))
    except ValueError:
        return None