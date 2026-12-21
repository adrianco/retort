"""Team-name and date normalization for Brazilian soccer data.

Datasets spell the same club differently: "Palmeiras-SP", "Palmeiras",
"São Paulo" / "Sao Paulo", "Sport Club Corinthians Paulista", "Nacional (URU)",
"América - MG", "Athletico Paranaense". Matching uses a :class:`TeamNormalizer`
built from a pre-scan of the raw files: when a base name occurs with exactly
one state suffix, the bare form maps to that suffixed key; when a base is
ambiguous ("Atlético-MG" vs "Atlético-PR") the suffix is preserved in both
key and display form. Dates appear as ISO, ISO+time, DD/MM/YYYY, parsed by
:func:`parse_date`.
"""
from __future__ import annotations

import re
import unicodedata
from datetime import datetime, date

# Folded full/legal names -> canonical key. Suffixed keys are built by the
# normalizer; aliases for full names map directly onto them.
ALIASES: dict[str, str] = {
    "sport club corinthians paulista": "corinthians-sp",
    "sport club corinthians": "corinthians-sp",
    "sao paulo fc": "sao paulo-sp",
    "sao paulo futebol clube": "sao paulo-sp",
    "atletico mineiro": "atletico-mg",
    "atletico paranaense": "atletico-pr",
    "athletico paranaense": "atletico-pr",
    "athletico": "atletico-pr",
    "atletico goianiense": "atletico-go",
    "atletico go": "atletico-go",
    "sport recife": "sport-pe",
    "esporte clube bahia": "bahia-ba",
    "botafogo de futebol e regatas": "botafogo-rj",
    "botafogo fr": "botafogo-rj",
    "vasco da gama": "vasco-rj",
    "club de regatas vasco da gama": "vasco-rj",
    "cr fluminense": "fluminense-rj",
    "fluminense fc": "fluminense-rj",
    "sc internacional": "internacional-rs",
    "ec internacional": "internacional-rs",
    "ec bahia": "bahia-ba",
    "ec vitoria": "vitoria-ba",
    "fortaleza fc": "fortaleza-ce",
    "fortaleza esporte clube": "fortaleza-ce",
    "gremio fbpa": "gremio-rs",
    "botafogo rj": "botafogo-rj",
    "vasco da gama rj": "vasco-rj",
    "palmeiras": "palmeiras-sp",
    "flamengo": "flamengo-rj",
    "corinthians": "corinthians-sp",
    "sao paulo": "sao paulo-sp",
    "gremio": "gremio-rs",
    "internacional": "internacional-rs",
    "botafogo": "botafogo-rj",
    "vasco": "vasco-rj",
    "santos": "santos-sp",
    "cruzeiro": "cruzeiro-mg",
    "bahia": "bahia-ba",
    "fluminense": "fluminense-rj",
    "goias": "goias-go",
    "chapecoense": "chapecoense-sc",
    "fortaleza": "fortaleza-ce",
    "ceara": "ceara-ce",
    "avai": "avai-sc",
    "sport": "sport-pe",
    "nautico": "nautico-pe",
    "america mg": "america-mg",
    "america-mg": "america-mg",
    "atletico": "atletico-mg",  # bare "Atlético" (suffix stripped upstream) defaults to MG
}

_STATE_SUFFIX = re.compile(r"\s*[-–]\s*([A-Z]{2})\s*$")
_PAREN = re.compile(r"\s*\([^)]*\)\s*")
_WS = re.compile(r"\s+")


def fold(text: str) -> str:
    """Lowercase and strip accents/cedilla: 'São Paulo' -> 'sao paulo'."""
    decomposed = unicodedata.normalize("NFKD", text or "")
    return "".join(c for c in decomposed if not unicodedata.combining(c)).lower().strip()


def clean_display(raw: str) -> str:
    """Human display form: parentheticals and state suffix removed, accents kept."""
    text = _WS.sub(" ", (raw or "").strip())
    text = _PAREN.sub(" ", text).strip()
    text = _STATE_SUFFIX.sub("", text).strip()
    text = re.sub(r"\s*-\s*$", "", text).strip()
    return text or raw


def _suffix_of(raw: str) -> str | None:
    m = _STATE_SUFFIX.search((raw or "").strip())
    return m.group(1).lower() if m else None


# Multi-word base names -> short base, applied before appending a state suffix.
BASE_ALIASES: dict[str, str] = {
    "vasco da gama": "vasco",
    "club de regatas vasco da gama": "vasco",
    "atletico mineiro": "atletico",
    "atletico paranaense": "atletico",
    "athletico paranaense": "atletico",
    "atletico goianiense": "atletico",
    "athletico": "atletico",
    "sport club corinthians paulista": "corinthians",
    "sport club corinthians": "corinthians",
    "sao paulo futebol clube": "sao paulo",
    "sao paulo fc": "sao paulo",
    "botafogo de futebol e regatas": "botafogo",
    "botafogo fr": "botafogo",
    "esporte clube bahia": "bahia",
    "ec bahia": "bahia",
    "fortaleza esporte clube": "fortaleza",
    "gremio fbpa": "gremio",
    "sc internacional": "internacional",
    "ec internacional": "internacional",
    "cr fluminense": "fluminense",
    "fluminense fc": "fluminense",
    "sport recife": "sport",
}


class TeamNormalizer:
    """Builds stable team keys from raw names, using observed suffixes."""

    def __init__(self, base_to_suffixes: dict[str, set[str]] | None = None):
        self.base_to_suffixes = base_to_suffixes or {}

    @classmethod
    def from_raw_names(cls, raw_names) -> "TeamNormalizer":
        mapping: dict[str, set[str]] = {}
        for raw in raw_names:
            suffix = _suffix_of(raw)
            if suffix:
                mapping.setdefault(fold(clean_display(raw)), set()).add(suffix)
        return cls(mapping)

    def key(self, raw: str) -> str:
        if not raw:
            return ""
        base = fold(clean_display(raw))
        suffix = _suffix_of(raw)
        if suffix:
            # Suffix is authoritative when present: "Atlético-PR" must never
            # collapse into the bare-"atletico" (Atlético-MG) alias.
            base = BASE_ALIASES.get(base, base)
            return f"{base}-{suffix}"
        alias = ALIASES.get(base)
        if alias:
            return alias
        suffixes = self.base_to_suffixes.get(base, set())
        if len(suffixes) == 1:
            return f"{base}-{next(iter(suffixes))}"
        return base

    def display(self, raw: str) -> str:
        """Display form; keeps the state suffix only when the base is ambiguous."""
        suffix = _suffix_of(raw)
        base = fold(clean_display(raw))
        if suffix and len(self.base_to_suffixes.get(base, set())) > 1:
            return _WS.sub(" ", (raw or "").strip())
        return clean_display(raw)


def normalize_team(raw: str) -> str:
    """Stateless key (alias-aware, suffix-stripped). Prefer TeamNormalizer
    when the full dataset is available; this is a safe fallback."""
    if not raw:
        return ""
    return ALIASES.get(fold(clean_display(raw)), fold(clean_display(raw)))


def normalize_text(text: str) -> str:
    return fold(text)


def parse_date(value: str | None) -> date | None:
    """Parse ISO, ISO+time, DD/MM/YYYY and DD/MM/YYYY HH:MM. None on failure."""
    if not value:
        return None
    value = value.strip()
    for fmt in ("%Y-%m-%d %H:%M:%S", "%Y-%m-%d %H:%M", "%Y-%m-%d",
                "%d/%m/%Y %H:%M:%S", "%d/%m/%Y %H:%M", "%d/%m/%Y"):
        try:
            return datetime.strptime(value, fmt).date()
        except ValueError:
            continue
    return None


def to_int(value) -> int | None:
    """Parse '2', '2.0' or ' 2 ' into int; None for empty/non-numeric ('NA')."""
    if value is None or value == "":
        return None
    try:
        return int(float(str(value).strip()))
    except (ValueError, OverflowError):
        return None


def competition_family(competition: str) -> str:
    """Brasileirão/Serie A are one competition in different files; Série B/C differ."""
    c = fold(competition or "")
    if "serie a" in c or "brasileirao" in c or "brasileira" in c:
        return "brasileirao"
    if "serie b" in c:
        return "serie_b"
    if "serie c" in c:
        return "serie_c"
    if "copa do brasil" in c or "brazilian cup" in c:
        return "copa_do_brasil"
    if "libertadores" in c:
        return "libertadores"
    return c or "unknown"
