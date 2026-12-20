"""Team-name / date / text normalization.

Handles the variations described in TASK.md:
  * state suffixes:      "Palmeiras-SP", "Flamengo - RJ"
  * country suffixes:    "Nacional (URU)", "Barcelona-EQU"
  * full legal names:    "Sport Club Corinthians Paulista" -> "corinthians"
  * accents / cedilla:   "São Paulo", "Grêmio", "Avaí"
  * date formats:        ISO, ISO+time, and Brazilian DD/MM/YYYY
"""
from __future__ import annotations

import re
import unicodedata
from datetime import date, datetime

# Canonical key -> alias spellings (already accent-stripped, lowercased).
_ALIASES: dict[str, set[str]] = {
    "corinthians": {"sport club corinthians paulista", "corinthians paulista", "s.c. corinthians", "sc corinthians"},
    "palmeiras": {"sociedade esportiva palmeiras", "se palmeiras"},
    "sao paulo": {"sao paulo fc"},
    "flamengo": {"club de regatas do flamengo", "c.r. flamengo", "cr flamengo"},
    "fluminense": {"fluminense football club", "ffc"},
    "gremio": {"gremio fbpa", "gremio foot ball porto alegrense"},
    "internacional": {"sport club internacional", "sc internacional"},
    "atletico-mg": {"atletico mineiro", "atletico mg", "club atletico mineiro"},
    "atletico-pr": {"athletico paranaense", "club athletico paranaense", "atletico paranaense", "athletico pr", "atletico pr"},
    "america-mg": {"america mg", "america mineiro", "america futebol clube"},
    "vasco": {"club de regatas vasco da gama", "cr vasco da gama", "vasco da gama", "vasco da gama rj", "cr vasco"},
    "botafogo": {"botafogo de futebol e regatas", "botafogo fr"},
    "santos": {"santos fc", "santos futebol clube"},
    "sport": {"sport recife", "sport clube do recife"},
    "fortaleza": {"fortaleza esporte clube", "fortaleza ec"},
    "ceara": {"ceara sporting club"},
    "bahia": {"esporte clube bahia"},
    "cruzeiro": {"cruzeiro esporte clube"},
    "goias": {"goias esporte clube"},
    "ponte preta": {"associacao atletica ponte preta"},
    "sportivo": {"sportivo recife"},
}
# "atletico-mg" vs "atletico-pr" are ambiguous without suffix; keep only
# unambiguous aliases above that map safely; suffix handling below wins.
_ALIASES["atletico-mg"].discard("america mg")
_ALIASES["atletico-mg"].discard("america mineiro")

_STATE_SUFFIX = re.compile(r"\s*[-–]\s*[A-Za-z]{2}\s*$")
_STATES = {"AC", "AL", "AP", "AM", "BA", "CE", "DF", "ES", "GO", "MA", "MT",
           "MS", "MG", "PA", "PB", "PR", "PI", "RJ", "RN", "RS", "RO", "RR",
           "SC", "SP", "SE", "TO"}
_PAREN = re.compile(r"\s*\([^)]*\)\s*")
_LEAD = re.compile(r"^(?:sport club|sociedade esportiva|esporte clube|club|club de regatas|associacao atletica|ec|fc|sc)\s+", re.I)


def strip_accents(text: str) -> str:
    return "".join(c for c in unicodedata.normalize("NFKD", text) if not unicodedata.combining(c))


def fold(text: str) -> str:
    """Lowercase, accent-free, punctuation-collapsed form for comparison."""
    return re.sub(r"\s+", " ", re.sub(r"[^a-z0-9 ]", " ", strip_accents(text or "").lower())).strip()


def _base_key(raw: str | None) -> str:
    s = str(raw or "").strip()
    s = _PAREN.sub(" ", s)
    m = _STATE_SUFFIX.search(s)
    suffix = m.group(0).strip("-– ").upper() if m else None
    s = _STATE_SUFFIX.sub("", s)
    s = re.sub(r"\s*[-–]\s*$", "", s)
    s = _LEAD.sub("", s)
    s = re.sub(r"\s+(?:fc|ec|sc|f.c\.?|e\.?c\.?|s\.?c\.?)$", "", s, flags=re.I).strip()
    key = fold(s)
    # State suffix disambiguates near-identical names: Atletico-PR / -MG.
    if suffix and key in ("atletico", "athletico", "america"):
        return f"atletico-{suffix.lower()}" if key == "athletico" else f"{key}-{suffix.lower()}"
    # Trailing bare state token: "Botafogo RJ", "Vasco da Gama RJ".
    if len(key.split()) > 1 and key.split()[-1].upper() in _STATES:
        key = " ".join(key.split()[:-1])
    if key.startswith("athletico"):
        key = "atletico" + key[len("athletico"):]
    return key


def normalize_team(raw: str | None) -> str:
    """Return a canonical team key, e.g. 'Palmeiras-SP' -> 'palmeiras'."""
    key = _base_key(raw)
    for canonical, aliases in _ALIASES.items():
        if key in aliases:
            return canonical
    # Special: bare "atletico" (no state) is ambiguous -> keep generic key.
    if key == "atletico":
        return "atletico"
    return key


_DISPLAY = {
    "atletico-pr": "Athletico Paranaense", "atletico-mg": "Atletico Mineiro",
    "america-mg": "America-MG", "vasco": "Vasco", "bahia": "Bahia",
    "botafogo": "Botafogo", "sport": "Sport", "nautico": "Nautico",
    "sao paulo": "Sao Paulo", "gremio": "Gremio", "ceara": "Ceara",
}


def display_team(raw: str) -> str:
    """Human display name: canonical for known teams, else cleaned raw."""
    key = normalize_team(raw)
    if key in _DISPLAY:
        return _DISPLAY[key]
    s = _PAREN.sub("", str(raw or "").strip()).strip()
    s = _STATE_SUFFIX.sub("", s).strip()
    s = _LEAD.sub("", s)
    s = re.sub(r"\s+(?:RJ|SP|MG|RS|PR|BA|PE|CE|GO|DF)$", "", s).strip()
    return s or str(raw)


def parse_date(value) -> date | None:
    if value is None:
        return None
    s = str(value).strip()
    if not s:
        return None
    for fmt in ("%Y-%m-%d %H:%M:%S", "%Y-%m-%d %H:%M", "%Y-%m-%d",
                "%d/%m/%Y %H:%M:%S", "%d/%m/%Y %H:%M", "%d/%m/%Y",
                "%d-%m-%Y", "%Y/%m/%d"):
        try:
            return datetime.strptime(s, fmt).date()
        except ValueError:
            continue
    return None


def parse_int(value) -> int | None:
    try:
        if value is None or str(value).strip() == "":
            return None
        return int(float(str(value).strip()))
    except (TypeError, ValueError):
        return None


def normalize_competition(value: str) -> str:
    f = fold(value or "")
    if "libertadores" in f:
        return "Libertadores"
    if "copa do brasil" in f or f == "copa brasil":
        return "Copa do Brasil"
    if "serie b" in f:
        return "Serie B"
    if "serie c" in f:
        return "Serie C"
    if "brasileirao" in f or "brasileiro" in f or f == "serie a":
        return "Brasileirao"
    return str(value or "Unknown").strip() or "Unknown"


# Traditional rival pairs, by canonical key.
DERBIES: tuple[tuple[str, str], ...] = (
    ("flamengo", "fluminense"), ("palmeiras", "sao paulo"), ("corinthians", "palmeiras"),
    ("corinthians", "sao paulo"), ("gremio", "internacional"), ("vasco", "flamengo"),
    ("santos", "palmeiras"), ("atletico-mg", "cruzeiro"),    ("sport", "nautico"),
    ("bahia", "vitoria"), ("flamengo", "vasco"),
)
