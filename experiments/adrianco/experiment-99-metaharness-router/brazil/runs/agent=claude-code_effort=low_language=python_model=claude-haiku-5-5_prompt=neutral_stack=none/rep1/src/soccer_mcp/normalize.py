"""Normalisation helpers for team names, competitions, dates and numbers.

Team names differ across the source files:
  "Palmeiras-SP"                      (Brasileirão files, state suffix)
  "Sport-PE"                          (Brasileirão files)
  "América - MG"                      (Copa do Brasil file)
  "Boavista Sport Club (antigo ...) - RJ"  (Copa do Brasil file, historic name)
  "Nacional (URU)"                    (Libertadores file, country code)
  "Sao Paulo" / "São Paulo"           (accent variants)
All of these are reduced to a base name for display and to a lowercase ASCII
key for matching.
"""

from __future__ import annotations

import re
import unicodedata
from datetime import date, datetime

_DATE_FORMATS = ("%Y-%m-%d %H:%M:%S", "%Y-%m-%d", "%d/%m/%Y", "%Y.%m.%d")

_STATE_SUFFIX = re.compile(r"\s*[-–]\s*[A-Za-z]{2,3}$")
_DASH_STATE_SUFFIX = re.compile(r"\s+-\s+[A-Za-z]{2}$")
_CODE_PAREN = re.compile(r"\s*\([A-Za-z]{2,4}\)$")
_ANY_PAREN = re.compile(r"\s*\([^()]*\)")
_TRAILING_STATE = re.compile(r"(?:\s*[-–]\s*|\s+-\s+)([A-Za-z]{2})$")

# Canonical competition name -> accepted aliases (already normalised with normalize_key).
COMPETITION_ALIASES: dict[str, tuple[str, ...]] = {
    "Brasileirão": ("brasileirao", "brasileirao serie a", "serie a", "campeonato brasileiro"),
    "Brasileirão Série B": ("brasileirao serie b", "serie b"),
    "Brasileirão Série C": ("brasileirao serie c", "serie c"),
    "Copa do Brasil": ("copa do brasil", "copa brasil", "brazilian cup"),
    "Copa Libertadores": ("copa libertadores", "libertadores"),
}


def base_team_name(raw: str) -> str:
    """Strip state/country suffixes and parenthetical notes from a team name."""
    name = raw.strip()
    while True:
        previous = name
        name = _DASH_STATE_SUFFIX.sub("", name)
        name = _STATE_SUFFIX.sub("", name)
        name = _CODE_PAREN.sub("", name)
        name = _ANY_PAREN.sub("", name)
        name = name.strip()
        if name == previous:
            return name


def state_of(raw: str) -> str:
    """Two-letter Brazilian state code suffix (e.g. 'RJ' in 'Flamengo-RJ'), or ''."""
    match = _TRAILING_STATE.search(raw.strip())
    return match.group(1).upper() if match else ""


def normalize_key(text: str) -> str:
    """Lowercase ASCII key: accents removed, punctuation collapsed to single spaces."""
    decomposed = unicodedata.normalize("NFKD", text)
    ascii_text = "".join(ch for ch in decomposed if not unicodedata.combining(ch))
    return " ".join(re.findall(r"[a-z0-9]+", ascii_text.lower()))


def team_key(raw: str) -> str:
    """Matching key for a raw team name, ignoring state suffixes and accents."""
    return normalize_key(base_team_name(raw))


def canonical_competition(text: str) -> str | None:
    """Map a free-text competition name to its canonical name, or None if unknown."""
    key = normalize_key(text)
    for canonical, aliases in COMPETITION_ALIASES.items():
        if key == normalize_key(canonical) or key in aliases:
            return canonical
    return None


def parse_date(text: str) -> date:
    """Parse ISO, ISO-with-time, Brazilian DD/MM/YYYY and dotted dates."""
    value = text.strip()
    for fmt in _DATE_FORMATS:
        try:
            return datetime.strptime(value, fmt).date()
        except ValueError:
            continue
    raise ValueError(f"Unrecognised date format: {text!r}")


def parse_int(text: str | None) -> int | None:
    """Parse ints written as '2', '2.0' or '2,0'. Returns None for blanks/garbage."""
    if text is None:
        return None
    value = text.strip().replace(",", ".")
    if not value:
        return None
    try:
        return int(float(value))
    except ValueError:
        return None
