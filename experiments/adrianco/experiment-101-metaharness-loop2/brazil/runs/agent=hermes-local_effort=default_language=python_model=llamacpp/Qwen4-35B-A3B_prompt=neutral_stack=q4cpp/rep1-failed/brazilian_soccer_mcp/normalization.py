"""Normalization helpers for the Brazilian Soccer MCP server.

The provided Kaggle datasets use inconsistent team naming (state suffixes with
and without dashes, accented vs unaccented names, full club names, abbreviations
like "C.s.a."), several date formats, and missing-value markers ("NA", "-").
This module turns all of that into consistent canonical keys.

Central design decisions
------------------------
* Team names are folded (accents removed, lowercased, punctuation normalized)
  and then reduced to a canonical key such as ``palmeiras``, ``atletico-mg``
  or ``botafogo-pb``.
* Names that are ambiguous across clubs (e.g. "Atlético" alone could be
  Atlético-MG, Atlético-PR, Atlético-GO ...) keep an explicit state component.
  A small default table encodes which club a source *means* when it writes the
  bare name (e.g. bare "Flamengo" in the Libertadores file is Flamengo-RJ).
* An explicit alias table maps full/variant club names onto those keys so that
  distinct clubs are never merged and the same club always maps to one key.
"""

from __future__ import annotations

import re
import unicodedata
from dataclasses import dataclass, field
from datetime import date

# ---------------------------------------------------------------------------
# Accent folding / basic string helpers
# ---------------------------------------------------------------------------


def fold_accents(text: str) -> str:
    """Remove diacritics and lowercase: ``São Paulo`` -> ``sao paulo``."""
    decomposed = unicodedata.normalize("NFD", text)
    stripped = "".join(c for c in decomposed if not unicodedata.combining(c))
    return stripped.lower().strip()


# ---------------------------------------------------------------------------
# Brazilian state codes (used to recognize state suffixes)
# ---------------------------------------------------------------------------

STATE_CODES = {
    "ac", "al", "ap", "am", "ba", "ce", "df", "es", "go", "ma", "mt", "ms",
    "mg", "pa", "pb", "pr", "pe", "pi", "rj", "rn", "rs", "ro", "rr", "sc",
    "se", "sp", "to",
}

# Tokens that are pure "club type" noise around a club name.
LEADING_NOISE = {
    "ec", "fc", "sc", "ac", "aa", "ad", "cd", "sd", "afc", "cf", "cl",
    "clube", "club", "esporte", "esportivo", "sad", "sa", "se", "sociedade",
    "associacao", "assoc", "eca",
}

TRAILING_NOISE = {
    "fc", "sc", "ec", "ac", "aa", "cf", "afc", "cl", "clube", "club",
    "futebol", "esporte", "esportivo", "sporting", "sad", "sa", "se",
}

# ---------------------------------------------------------------------------
# Ambiguity handling
# ---------------------------------------------------------------------------

# Base names that refer to several distinct clubs depending on the state.
AMBIGUOUS_BASES = {
    "atletico", "america", "botafogo", "flamengo", "santos", "vitoria",
    "juventude", "internacional", "nautico", "bragantino", "operario",
}

# When a source writes one of these bases *without* a state, this is the club
# it means (the famous one).  ``None`` means genuinely ambiguous: the state
# must be present (or the name is kept as-is and flagged).
DEFAULT_STATE: dict[str, str | None] = {
    "botafogo": "rj",
    "flamengo": "rj",
    "santos": "sp",
    "vitoria": "ba",
    "juventude": "rs",
    "internacional": "rs",
    "nautico": "pe",
    "bragantino": "sp",
    "atletico": None,
    "america": None,
    "operario": None,
}

# Explicit alias table: folded name (full folded string OR post-surgery base)
# -> canonical team key.  Keys produced here must match the keys the rule
# pipeline produces for the other variants of the same club.
ALIASES: dict[str, str] = {
    # Vasco
    "vasco da gama": "vasco",
    "vasco da gama rj": "vasco",
    # Corinthians / Palmeiras / São Paulo full names
    "sport club corinthians paulista": "corinthians",
    "sc corinthians paulista": "corinthians",
    "corinthians paulista": "corinthians",
    "sociedade esportiva palmeiras": "palmeiras",
    "se palmeiras": "palmeiras",
    "sao paulo fc": "sao paulo",
    # Atlético variants
    "atletico mineiro": "atletico-mg",
    "atletico paranaense": "atletico-pr",
    "atletico goianiense": "atletico-go",
    "atletico goiano": "atletico-go",
    "atletico acreano": "atletico-ac",
    "atletico alagoinhas": "atletico-alagoinhas",
    # América variants
    "america fc minas gerais": "america-mg",
    "america fc natal": "america-rn",
    "america de natal": "america-rn",
    # Botafogo / Flamengo / Santos full names
    "botafogo de futebol e regatas": "botafogo",
    "clube de regatas do flamengo": "flamengo",
    "cr flamengo": "flamengo",
    "flamengo do piaui": "flamengo-pi",
    "santos fc": "santos",
    "santos laguna": "santos-laguna",
    # Sport / Náutico / Ceará / Bahia
    "sport recife": "sport",
    "sport club do recife": "sport",
    "ceara sporting club": "ceara",
    "ec bahia": "bahia",
    # Bragantino / Red Bull
    "red bull bragantino": "bragantino",
    "rb bragantino": "bragantino",
    # Portuguesa
    "portuguesa desportos": "portuguesa",
    "aa portuguesa": "portuguesa",
    # Boavista (long historical name in the cup file)
    "boavista sport club antigo esporte clube barreira": "boavista",
    # Operário Ferroviário (PR) == "Operario PR"
    "operario ferroviario": "operario-pr",
    # Grêmio full name
    "gremio foot ball porto alegrense": "gremio",
    "gremio fbpa": "gremio",
    # Cruzeiro
    "cruzeiro esporte clube": "cruzeiro",
    # Vitória (ES) spelled with initials
    "vitoria fc": "vitoria-es",
    # Internacional (SC) — distinct from Internacional-RS
    "ec internacional sc": "internacional-sc",
    # Fluminense de Feira (distinct from Fluminense-RJ)
    "fluminense de feira": "fluminense-de-feira",
    # Bahia de Feira (distinct from Bahia-BA)
    "bahia de feira": "bahia-de-feira",
    # Santa Cruz (PE) vs other Santa Cruz clubs
    "santa cruz fc": "santa-cruz",
    # Vila Nova / Villa Nova are *different* clubs (GO vs MG): keep separate,
    # but unify spelling variants of each.
    "villa nova mg": "vila nova mg",
    # Macaé
    "macae esporte": "macae",
    # Juventude (RS) full name
    "ec juventude": "juventude",
}

# ---------------------------------------------------------------------------
# Result type
# ---------------------------------------------------------------------------


@dataclass
class NormalizedTeam:
    """Result of normalizing one raw team name."""

    key: str                  # canonical key, e.g. "palmeiras", "atletico-mg"
    base: str                 # folded base name after noise removal
    state: str | None         # state code when present/derived
    ambiguous: bool = False   # True when the name could not be disambiguated
    raw: str = ""             # original raw string


def _collapse_initials(tokens: list[str]) -> list[str]:
    """Join runs of single-letter tokens: ``[vitoria, f, c]`` -> ``[vitoria, fc]``."""

    def is_initial(tok: str) -> bool:
        return len(tok) == 1 and tok.isalpha()

    out: list[str] = []
    i = 0
    while i < len(tokens):
        if is_initial(tokens[i]):
            run = [tokens[i]]
            j = i + 1
            while j < len(tokens) and is_initial(tokens[j]):
                run.append(tokens[j])
                j += 1
            out.append("".join(run))
            i = j
        else:
            out.append(tokens[i])
            i += 1
    return out


def _tokenize(folded: str) -> list[str]:
    """Fold punctuation to spaces and split; ``athletico`` is folded to ``atletico``."""
    s = folded.replace("athletico", "atletico")
    s = re.sub(r"\(([^)]*)\)", r" \1 ", s)          # keep parenthetical words
    s = re.sub(r"[.,;:!?'\"`/\[\]]", " ", s)         # punctuation -> space
    s = re.sub(r"[\s\-–—_]+", " ", s)                # dashes/underscores -> space
    s = re.sub(r"\s+", " ", s).strip()
    return s.split() if s else []


def normalize_team(raw: str) -> NormalizedTeam:
    """Normalize a raw team name to a canonical key.

    Pipeline: fold accents -> tokenize -> strip leading noise -> extract state
    suffix -> collapse initials -> strip trailing noise -> alias table ->
    ambiguity/default-state rules.
    """
    raw = (raw or "").strip()
    folded = fold_accents(raw)
    tokens = _tokenize(folded)

    # 1. strip leading club-type noise ("EC Bahia" -> "bahia")
    while len(tokens) > 1 and tokens[0] in LEADING_NOISE:
        tokens = tokens[1:]

    # 2. extract a trailing state code ("Palmeiras-SP" -> base "palmeiras", state "sp")
    state: str | None = None
    if len(tokens) > 1 and tokens[-1] in STATE_CODES:
        state = tokens.pop()

    # 3. collapse initials ("vitoria f c" -> "vitoria fc") and 4. strip trailing noise
    tokens = _collapse_initials(tokens)
    while len(tokens) > 1 and tokens[-1] in TRAILING_NOISE:
        tokens = tokens[:-1]

    base = " ".join(tokens)
    if not base:
        base = folded or "unknown"

    # 5. alias table (checked on the full folded string and on the base)
    folded_flat = re.sub(r"\s+", " ", folded).strip()
    alias_key = ALIASES.get(folded_flat) or ALIASES.get(base)
    if alias_key:
        return NormalizedTeam(key=alias_key, base=base, state=state,
                              ambiguous=False, raw=raw)

    # 6. ambiguity rules
    if base in AMBIGUOUS_BASES:
        default = DEFAULT_STATE.get(base)
        if state is not None:
            if default is not None and state == default:
                return NormalizedTeam(key=base, base=base, state=state,
                                      ambiguous=False, raw=raw)
            return NormalizedTeam(key=f"{base}-{state}", base=base, state=state,
                                  ambiguous=False, raw=raw)
        if default is not None:
            # bare famous club: "Flamengo" -> flamengo (RJ)
            return NormalizedTeam(key=base, base=base, state=default,
                                  ambiguous=False, raw=raw)
        # genuinely ambiguous bare name ("Atletico" alone)
        return NormalizedTeam(key=base, base=base, state=None,
                              ambiguous=True, raw=raw)

    return NormalizedTeam(key=base, base=base, state=state, ambiguous=False, raw=raw)


def team_key(raw: str) -> str:
    """Convenience: raw team name -> canonical key string."""
    return normalize_team(raw).key


# ---------------------------------------------------------------------------
# Team resolution with suggestions (for ambiguous / unknown queries)
# ---------------------------------------------------------------------------


@dataclass
class TeamResolution:
    query: str
    key: str | None                 # canonical key if resolved
    ambiguous: bool = False         # True when query itself was ambiguous
    suggestions: list[str] = field(default_factory=list)
    message: str = ""


def resolve_team(query: str, known_keys: set[str],
                 display_names: dict[str, str] | None = None) -> TeamResolution:
    """Resolve a user query to a canonical team key.

    ``known_keys`` is the set of team keys present in the data.  ``display_names``
    maps key -> human readable name (used in messages/suggestions).
    """
    display_names = display_names or {}
    norm = normalize_team(query)

    if not norm.ambiguous and norm.key in known_keys:
        return TeamResolution(query=query, key=norm.key)

    # Candidate keys: exact base match plus any key starting with "base-"
    candidates = sorted(
        k for k in known_keys
        if k == norm.base or k.startswith(norm.base + "-") or norm.base in k
    )
    if not norm.ambiguous and norm.key in known_keys:
        return TeamResolution(query=query, key=norm.key)
    if norm.ambiguous or (norm.key not in known_keys and candidates):
        return TeamResolution(
            query=query,
            key=None,
            ambiguous=norm.ambiguous or norm.key not in known_keys,
            suggestions=candidates[:12],
            message=(f"'{query}' is ambiguous or unknown. Did you mean one of: "
                     + ", ".join(candidates[:12]) + "?"),
        )
    return TeamResolution(
        query=query,
        key=None,
        ambiguous=True,
        suggestions=[],
        message=f"No team matching '{query}' was found in the data.",
    )


# ---------------------------------------------------------------------------
# Date / number parsing
# ---------------------------------------------------------------------------

_MISSING = {"", "na", "n/a", "-", "--", "none", "null", "?"}


def parse_datetime(raw: str | None) -> tuple[date | None, str | None]:
    """Parse a match date/time cell.

    Handles ``2012-05-19 18:30:00``, ``2023-09-24``, ``29/03/2003`` (DD/MM/YYYY)
    and missing markers (``NA``, ``-``, ````).  Returns ``(date, time_str)``.
    """
    if raw is None:
        return None, None
    s = raw.strip()
    if s.lower() in _MISSING:
        return None, None

    # ISO with optional time: 2012-05-19 18:30:00 / 2012-05-19T18:30:00
    m = re.match(r"^(\d{4})-(\d{2})-(\d{2})(?:[ T](\d{2}:\d{2}(?::\d{2})?))?", s)
    if m:
        y, mo, d = int(m.group(1)), int(m.group(2)), int(m.group(3))
        t = m.group(4)
        try:
            return date(y, mo, d), t
        except ValueError:
            return None, t

    # Brazilian: 29/03/2003 (DD/MM/YYYY), optional time after space
    m = re.match(r"^(\d{2})/(\d{2})/(\d{4})(?:[ T](\d{2}:\d{2}(?::\d{2})?))?", s)
    if m:
        d, mo, y = int(m.group(1)), int(m.group(2)), int(m.group(3))
        t = m.group(4)
        try:
            return date(y, mo, d), t
        except ValueError:
            return None, t

    return None, None


def parse_date(raw: str | None) -> date | None:
    return parse_datetime(raw)[0]


def parse_int(raw: str | float | int | None) -> int | None:
    """Parse an integer cell tolerating ``NA``, ``-``, empty strings and floats."""
    if raw is None:
        return None
    if isinstance(raw, int):
        return raw
    if isinstance(raw, float):
        return int(raw) if raw == int(raw) else None
    s = str(raw).strip()
    if s.lower() in _MISSING:
        return None
    try:
        return int(float(s))
    except ValueError:
        return None


def parse_season(raw: str | None) -> int | None:
    """Parse a season/year cell (``2019``, ``NA`` -> None)."""
    return parse_int(raw)


def season_for_league_date(d: date | None) -> int | None:
    """Derive the Brasileirão/Serie season year for a match date.

    Brazilian league seasons run (roughly) April--December; the exceptional
    2020 season ran August 2020 -- March 2021.  Matches in January--March
    therefore belong to the *previous* season year.  Cup competitions are not
    affected (they run February--November of the season year).
    """
    if d is None:
        return None
    return d.year - 1 if d.month <= 3 else d.year