"""Team-name normalisation, date parsing and small helpers.

The source datasets use inconsistent team naming:

- state suffixes:        "Palmeiras-SP", "Flamengo - RJ", "Atletico-MG"
- accented vs plain:     "São Paulo" vs "Sao Paulo", "Grêmio" vs "Gremio"
- full club names:       "Sport Club Corinthians Paulista", "Vasco da Gama"
- parenthetical noise:   "Boavista Sport Club (antigo Esporte Clube Barreira) - RJ"
- different spellings:   "Athletico Paranaense" vs "Atletico Paranaense"

``normalize_team_name`` maps all of those variants onto a single canonical
key so that queries like "Palmeiras" find matches recorded as "Palmeiras-SP".

Disambiguation rule: some base names are shared by clubs from different
states (e.g. "Flamengo-RJ" vs "Flamengo do Piauí-PI", "Santos-SP" vs
"Santos-AP").  For those ambiguous bases the state abbreviation is kept as
part of the canonical key ("flamengo rj", "santos sp"); unambiguous bases
are reduced to the bare name ("palmeiras", "corinthians").
"""

from __future__ import annotations

import re
import unicodedata
from datetime import datetime

# All 27 Brazilian state abbreviations (UFs).
BRAZILIAN_STATES = {
    "ac", "al", "ap", "am", "ba", "ce", "df", "es", "go", "ma", "mt", "ms",
    "pa", "pb", "pe", "pi", "pr", "rj", "rn", "rs", "ro", "rr", "sc", "se",
    "sp", "to",
}

# Base names used by clubs from more than one state in the datasets.
# For these the state is retained in the canonical key.
AMBIGUOUS_BASES = {
    "atletico", "america", "botafogo", "flamengo", "fluminense", "santos",
    "vitoria", "juventude", "nautico", "internacional", "guarani", "brasilia",
}

# Base names that are single-word prefixes of several distinct clubs.
# A single-word query matching one of these prefixes matches the whole
# family (e.g. "atletico" -> atletico mg / atletico pr / atletico go).
FAMILY_PREFIXES = {"atletico", "america"}

# Alias map applied to the cleaned base name (after accent stripping,
# suffix removal and punctuation cleanup).  Keys must already be in
# normalised form (lowercase, no accents).
ALIASES = {
    # Rio de Janeiro clubs
    "flamengo": "flamengo rj",
    "clube de regatas flamengo": "flamengo rj",
    "c r flamengo": "flamengo rj",
    "cr flamengo": "flamengo rj",
    "flamengo fc": "flamengo rj",
    "flamengo rj": "flamengo rj",
    "fluminense": "fluminense rj",
    "c r fluminense": "fluminense rj",
    "fluminense fc": "fluminense rj",
    "fluminense rj": "fluminense rj",
    "vasco da gama": "vasco",
    "vasco": "vasco",
    "clube de regatas botafogo": "botafogo rj",
    "botafogo fc": "botafogo rj",
    "botafogo": "botafogo rj",
    # São Paulo clubs
    "palmeiras": "palmeiras",
    "se palmeiras": "palmeiras",
    "sociedade esportiva palmeiras": "palmeiras",
    "palmeiras sp": "palmeiras",
    "corinthians": "corinthians",
    "sport club corinthians paulista": "corinthians",
    "sc corinthians paulista": "corinthians",
    "corinthians fc": "corinthians",
    "corinthians sp": "corinthians",
    "sao paulo": "sao paulo",
    "sao paulo fc": "sao paulo",
    "spfc": "sao paulo",
    "santos": "santos sp",
    "santos fc": "santos sp",
    # Other well-known clubs
    "gremio": "gremio",
    "gremio rs": "gremio",
    "gremio fbpa": "gremio",
    "atletico mineiro": "atletico mg",
    "clube atletico mineiro": "atletico mg",
    "atletico paranaense": "atletico pr",
    "athletico paranaense": "atletico pr",
    "athletico": "atletico pr",
    "atletico goianiense": "atletico go",
    "america fc minas gerais": "america mg",
    "america fc": "america mg",  # FIFA naming "América FC (Minas Gerais)"
    "america mineiro": "america mg",
    "sport club do recife": "sport recife",
    "sport recife": "sport recife",
    "sport": "sport recife",
    "ceara sporting club": "ceara",
    "ceara sporting": "ceara",
    "sc internacional": "internacional rs",
    "internacional": "internacional rs",
    "internacional fc": "internacional rs",
    "juventude": "juventude rs",
    "nautico": "nautico pe",
    "guarani": "guarani sp",
    "vitoria": "vitoria ba",
}

_STATE_SUFFIX_RE = re.compile(r"^(.*?)\s+([a-z]{2})$")
_PAREN_RE = re.compile(r"\([^)]*\)")

# Trailing generic club-type words that carry no identifying information
# ("Fortaleza Esporte Clube" -> "fortaleza").  Applied before the alias map.
_CLUB_PHRASE_SUFFIXES = (
    "esporte clube", "sport club", "clube de regatas", "clube de futebol",
    "futebol clube", "clube desportivo", "associacao desportiva", "clube",
)
_DT_FORMATS = (
    "%Y-%m-%d %H:%M:%S",
    "%Y-%m-%dT%H:%M:%S",
    "%Y-%m-%d %H:%M",
    "%Y-%m-%dT%H:%M",
    "%Y-%m-%d",
    "%d/%m/%Y %H:%M:%S",
    "%d/%m/%Y",
    "%d/%m/%y",
)


def strip_accents(text: str) -> str:
    """Return ``text`` with combining diacritics removed (São -> Sao)."""
    decomposed = unicodedata.normalize("NFKD", text)
    return decomposed.encode("ascii", "ignore").decode("ascii")


def normalize_team_name(name: str) -> str:
    """Canonicalise a team name for consistent cross-dataset matching.

    Handles accents, state suffixes, parenthetical noise, punctuation,
    dashes and known alias spellings.  See module docstring for the
    ambiguity rule.
    """
    if not name:
        return ""
    s = strip_accents(str(name)).lower().strip()
    s = _PAREN_RE.sub(" ", s)          # "Boavista ... (antigo ...)" -> keep base
    s = s.replace("–", " ").replace("-", " ")
    s = s.replace(".", " ").replace(",", " ")
    s = re.sub(r"\s+", " ", s).strip()

    base, state = s, None
    m = _STATE_SUFFIX_RE.match(s)
    if m and m.group(2) in BRAZILIAN_STATES and m.group(1).strip():
        base, state = m.group(1).strip(), m.group(2)

    if state and base in AMBIGUOUS_BASES:
        canonical = f"{base} {state}"
    else:
        canonical = base

    # drop trailing generic club-type phrases, then apply aliases
    for phrase in _CLUB_PHRASE_SUFFIXES:
        if canonical.endswith(" " + phrase) and len(canonical) > len(phrase) + 1:
            canonical = canonical[: -(len(phrase) + 1)].strip()
            break

    return ALIASES.get(canonical, canonical)


def team_matches(name: str, query: str) -> bool:
    """True when ``query`` refers to the team recorded as ``name``.

    Matching rules:
    - exact canonical match ("Palmeiras-SP" ~ "SE Palmeiras" ~ "palmeiras")
    - multi-word queries also match on word-boundary prefix either way
      ("atletico mineiro" ~ "Atletico-MG" via alias, "flamengo rj" ~ ...)
    - single-word family prefixes ("atletico") match the whole family
    """
    q = normalize_team_name(query)
    n = normalize_team_name(name)
    if not q or not n:
        return False
    if q == n:
        return True
    if len(q.split()) >= 2:
        return n.startswith(q + " ") or q.startswith(n + " ")
    if q in FAMILY_PREFIXES and n.startswith(q + " "):
        return True
    return False


def parse_datetime(value: str) -> datetime | None:
    """Parse a date/datetime string in any of the dataset formats.

    Supported: ISO ("2023-09-24", "2012-05-19 18:30:00"), Brazilian
    ("29/03/2003") and ISO-with-T variants.  Returns None when unparseable.
    """
    if not value:
        return None
    s = str(value).strip()
    for fmt in _DT_FORMATS:
        try:
            return datetime.strptime(s, fmt)
        except ValueError:
            continue
    return None


def parse_date(value: str):
    """Parse to a date-only value (midnight) using :func:`parse_datetime`."""
    dt = parse_datetime(value)
    return dt.date() if dt else None


_POSITION_FAMILIES = {
    "GK": {"GK"},
    "DF": {"LB", "RB", "CB", "LWB", "RWB", "LCB", "RCB"},
    "MF": {"LM", "RM", "CM", "CDM", "CAM", "LCM", "RCM", "LAM", "RAM", "RDM", "LDM"},
    "FW": {"LS", "ST", "RS", "LW", "LF", "CF", "RF", "RW"},
}


def position_family(position: str) -> str | None:
    """Map a detailed position (LW, CDM, ...) or family name to its family.

    Accepts both detailed positions ("LW" -> "FW") and the family names
    themselves ("FW" -> "FW", "GK" -> "GK").
    """
    if not position:
        return None
    pos = str(position).strip().upper()
    if pos in _POSITION_FAMILIES:
        return pos
    for family, members in _POSITION_FAMILIES.items():
        if pos in members:
            return family
    return None


def parse_height_cm(height: str) -> int | None:
    """Parse FIFA-style height ("6'2", "5'7") into centimetres."""
    if not height:
        return None
    m = re.match(r"^(\d+)'(\d+)$", str(height).strip())
    if not m:
        return None
    inches = int(m.group(1)) * 12 + int(m.group(2))
    return round(inches * 2.54)


def parse_weight_kg(weight: str) -> int | None:
    """Parse FIFA-style weight ("159lbs", "180lbs") into kilograms."""
    if not weight:
        return None
    m = re.match(r"^(\d+)\s*lbs?$", str(weight).strip(), re.IGNORECASE)
    if not m:
        return None
    return round(int(m.group(1)) * 0.453592)